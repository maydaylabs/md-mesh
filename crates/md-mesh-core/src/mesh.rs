//! A mesh: its root, what is in it, and the names in it (spec §3.1 to §3.4,
//! §3.6). Begun as Amber's `amber-core` had it at `5a2c5df`.
//!
//! - The mesh is the nearest folder above the note that holds `.mesh/` or
//!   `.obsidian/`; without one, it's the note's own folder (so a repo's README
//!   works too).
//! - `[[name]]` matches `name.md` anywhere in the mesh, ignoring case.
//! - A path in the link (`[[folder/name]]`) is from the mesh root, or else
//!   the end of a note's path.
//! - A Markdown link is a path first: from the note's folder, then from the
//!   mesh root. Then it is a name. A path that leaves the mesh is external.
//! - Names are unique. When a target fits more than one file, the link is
//!   ambiguous, from anywhere: unlike Obsidian, nothing is picked.
//!
//! Links resolve from the index alone, never by reading the disk, so they
//! resolve the same way over HTTP, from a node's index (spec §4.3).

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::links::{self, Kind, Link, Resolved};

/// How far indexing goes. The spec sets no limits (§3.2), so the default has
/// none; a client may set its own.
#[derive(Debug, Clone, Default)]
pub struct Limits {
    /// Folder names never indexed, besides every dot-folder (`.obsidian`,
    /// `.git`, `.trash`), which never are. Amber skips `node_modules` and
    /// `target`.
    pub skip: Vec<String>,
    /// Indexing stops after this many files, and the mesh says it was
    /// truncated. Amber stops at 50,000, for a note opened in a huge folder
    /// (a README in `~`, say).
    pub max_files: Option<usize>,
}

/// Names that more than one file has, which a mesh may not hold (spec §3.4).
/// Each group lists its files by lowercase path, and the groups are in the
/// order of their first files.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Clashes {
    pub notes: Vec<Vec<PathBuf>>,
    pub attachments: Vec<Vec<PathBuf>>,
}

/// The folders that mark a mesh's root: md-mesh's own, and Obsidian's.
pub const MARKERS: [&str; 2] = [".mesh", ".obsidian"];

/// The root of the mesh holding `note` (spec §3.1).
pub fn root_for(note: &Path) -> PathBuf {
    let dir = note.parent().unwrap_or(Path::new(""));
    let marked = |ancestor: &Path| MARKERS.iter().any(|marker| ancestor.join(marker).is_dir());
    dir.ancestors().find(|ancestor| marked(ancestor)).unwrap_or(dir).to_path_buf()
}

/// The notes and attachments under a mesh's root, indexed by name and path.
#[derive(Debug, Default)]
pub struct Mesh {
    root: PathBuf,
    /// Mesh-relative, `/`-separated, as on disk.
    notes: Vec<String>,
    /// Lowercase relative path without `.md` → notes. More than one only
    /// where paths differ just in case, which a case-sensitive disk allows.
    note_by_path: HashMap<String, Vec<usize>>,
    /// Lowercase file stem → notes.
    notes_by_name: HashMap<String, Vec<usize>>,
    /// Everything that isn't a note: attachments.
    files: Vec<String>,
    file_by_path: HashMap<String, Vec<usize>>,
    files_by_name: HashMap<String, Vec<usize>>,
    truncated: bool,
}

impl Mesh {
    /// The mesh a note belongs to, indexed. `note` should be absolute.
    pub fn open(note: &Path) -> Mesh {
        Mesh::open_with(note, &Limits::default())
    }

    /// As [`Mesh::open`], within `limits`.
    pub fn open_with(note: &Path, limits: &Limits) -> Mesh {
        Mesh::index_with(root_for(note), limits)
    }

    /// The mesh at `root`, indexed.
    pub fn index(root: impl Into<PathBuf>) -> Mesh {
        Mesh::index_with(root, &Limits::default())
    }

    /// As [`Mesh::index`], within `limits`.
    pub fn index_with(root: impl Into<PathBuf>, limits: &Limits) -> Mesh {
        let mut mesh = Mesh { root: root.into(), ..Mesh::default() };
        let mut dirs = vec![String::new()];
        while let Some(rel_dir) = dirs.pop() {
            let Ok(entries) = fs::read_dir(mesh.root.join(&rel_dir)) else { continue };
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(name) = name.to_str() else { continue };
                if name.starts_with('.') {
                    continue;
                }
                let rel = if rel_dir.is_empty() { name.to_string() } else { format!("{rel_dir}/{name}") };
                let Ok(kind) = entry.file_type() else { continue };
                if kind.is_dir() {
                    if !limits.skip.iter().any(|skipped| skipped == name) {
                        dirs.push(rel);
                    }
                } else if kind.is_file() || entry.path().is_file() {
                    if limits.max_files.is_some_and(|max| mesh.notes.len() + mesh.files.len() >= max) {
                        mesh.truncated = true;
                        return mesh;
                    }
                    mesh.add(rel);
                }
            }
        }
        mesh
    }

    /// The mesh at `root` holding exactly `files`, mesh-relative and
    /// `/`-separated, as a node's index lists them (spec §4.3). The disk isn't
    /// read: links resolve from the list alone (§3.6).
    pub fn from_files(root: impl Into<PathBuf>, files: impl IntoIterator<Item = String>) -> Mesh {
        let mut mesh = Mesh { root: root.into(), ..Mesh::default() };
        for rel in files {
            mesh.add(rel);
        }
        mesh
    }

    fn add(&mut self, rel: String) {
        let lower = rel.to_lowercase();
        let name = |key: &str| key.rsplit('/').next().unwrap_or(key).to_string();
        if let Some(key) = lower.strip_suffix(".md") {
            let ix = self.notes.len();
            self.notes_by_name.entry(name(key)).or_default().push(ix);
            self.note_by_path.entry(key.to_string()).or_default().push(ix);
            self.notes.push(rel);
        } else {
            let ix = self.files.len();
            self.files_by_name.entry(name(&lower)).or_default().push(ix);
            self.file_by_path.entry(lower).or_default().push(ix);
            self.files.push(rel);
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether indexing stopped at [`Limits::max_files`].
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    pub fn notes(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.notes.iter().map(|rel| self.root.join(rel))
    }

    /// Every file in the mesh that isn't a note.
    pub fn attachments(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.files.iter().map(|rel| self.root.join(rel))
    }

    /// The names in this mesh that clash.
    pub fn clashes(&self) -> Clashes {
        Clashes {
            notes: self.groups(&self.notes_by_name, &self.notes),
            attachments: self.groups(&self.files_by_name, &self.files),
        }
    }

    /// Where `link`, written in the note at `from`, goes (spec §3.3 to §3.6).
    /// The link's heading doesn't matter here: an empty target, as in
    /// `[[#heading]]`, is the note itself.
    ///
    /// `from` should be in this mesh, and spelled as its root is (both
    /// canonical, say), since a Markdown link's path is followed from it.
    pub fn resolve(&self, link: &Link, from: &Path) -> Resolved {
        if link.target.trim().is_empty() {
            return Resolved::Note(from.to_path_buf());
        }
        match link.kind {
            Kind::Wiki => self.resolve_name(&link.target),
            Kind::Markdown if links::is_external(&link.target) => Resolved::External,
            Kind::Markdown => self.resolve_path(&link.target, from).unwrap_or(Resolved::External),
        }
    }

    /// Where a Markdown link whose path leaves the mesh points on this disk,
    /// for a client that opens such links itself (spec §3.6). The mesh never
    /// reads it, and doesn't check that it exists. `None` for any other link.
    pub fn outside_path(&self, link: &Link, from: &Path) -> Option<PathBuf> {
        if link.kind != Kind::Markdown || link.target.trim().is_empty() || links::is_external(&link.target) {
            return None;
        }
        self.resolve_path(&link.target, from).err()
    }

    /// A Markdown link's path, found in the index: from the note's folder,
    /// then from the root, then by name. An absolute path is the file at that
    /// path if it's in the mesh, else is tried from the root (as GitHub reads
    /// a leading `/`). Each path is tried with `.md` added first. A path that
    /// leaves the mesh is `Err`, with the path it names.
    fn resolve_path(&self, target: &str, from: &Path) -> Result<Resolved, PathBuf> {
        let path = target.trim().replace('\\', "/");
        if is_absolute(&path) {
            let absolute = lexical(Path::new(&path));
            if let Ok(rel) = absolute.strip_prefix(&self.root) {
                return Ok(self.at_path(&slashed(rel)).unwrap_or(Resolved::Unresolved));
            }
            return within("", &path).and_then(|rel| self.at_path(&rel)).ok_or(absolute);
        }
        let dir = from.parent().unwrap_or(Path::new(""));
        let rel_dir = dir.strip_prefix(&self.root).map(slashed).unwrap_or_default();
        let Some(rel) = within(&rel_dir, &path) else { return Err(lexical(&dir.join(&path))) };
        Ok(self
            .at_path(&rel)
            .or_else(|| within("", &path).and_then(|rel| self.at_path(&rel)))
            .unwrap_or_else(|| self.resolve_name(&path)))
    }

    /// The file at a mesh-relative path, ignoring case: the note with `.md`
    /// added, else the file as written.
    fn at_path(&self, rel: &str) -> Option<Resolved> {
        let key = rel.to_lowercase();
        if let Some(ixs) = self.note_by_path.get(&key) {
            return Some(self.found(ixs.clone(), &self.notes, Resolved::Note));
        }
        if let Some(ixs) = key.strip_suffix(".md").and_then(|stem| self.note_by_path.get(stem)) {
            return Some(self.found(ixs.clone(), &self.notes, Resolved::Note));
        }
        let ixs = self.file_by_path.get(&key)?;
        Some(self.found(ixs.clone(), &self.files, Resolved::File))
    }

    /// A note named by a link target (`name`, `folder/name`, `name.md`), or
    /// else an attachment.
    fn resolve_name(&self, target: &str) -> Resolved {
        let key = normalize(target);
        let note_key = key.strip_suffix(".md").unwrap_or(&key);
        let notes = candidates(note_key, &self.note_by_path, &self.notes_by_name);
        if !notes.is_empty() {
            return self.found(notes, &self.notes, Resolved::Note);
        }
        let files = candidates(&key, &self.file_by_path, &self.files_by_name);
        if !files.is_empty() {
            return self.found(files, &self.files, Resolved::File);
        }
        Resolved::Unresolved
    }

    /// One candidate is the target; more than one is a clash (spec §3.4).
    fn found(&self, candidates: Vec<usize>, paths: &[String], one: fn(PathBuf) -> Resolved) -> Resolved {
        match candidates.as_slice() {
            [ix] => one(self.root.join(&paths[*ix])),
            _ => Resolved::Ambiguous(self.sorted(candidates, paths)),
        }
    }

    /// Each name that more than one file has, with its files.
    fn groups(&self, by_name: &HashMap<String, Vec<usize>>, paths: &[String]) -> Vec<Vec<PathBuf>> {
        let mut groups: Vec<_> =
            by_name.values().filter(|ixs| ixs.len() > 1).map(|ixs| self.sorted(ixs.clone(), paths)).collect();
        groups.sort_by_cached_key(|group| order(&group[0]));
        groups
    }

    /// Files by lowercase path, then as written, so the order never depends
    /// on the order the disk lists folders in.
    fn sorted(&self, mut ixs: Vec<usize>, paths: &[String]) -> Vec<PathBuf> {
        ixs.sort_by_cached_key(|&ix| order(Path::new(&paths[ix])));
        ixs.into_iter().map(|ix| self.root.join(&paths[ix])).collect()
    }
}

/// The candidates for an index key: the files at that path from the root,
/// else those whose path ends with it, or, for a bare name, those with that
/// name.
fn candidates(key: &str, by_path: &HashMap<String, Vec<usize>>, by_name: &HashMap<String, Vec<usize>>) -> Vec<usize> {
    if key.is_empty() {
        return Vec::new();
    }
    if !key.contains('/') {
        return by_name.get(key).cloned().unwrap_or_default();
    }
    if let Some(ixs) = by_path.get(key) {
        return ixs.clone();
    }
    let suffix = format!("/{key}");
    by_path.iter().filter(|(path, _)| path.ends_with(&suffix)).flat_map(|(_, ixs)| ixs.iter().copied()).collect()
}

/// `path`, `/`-separated, followed from the mesh folder `dir` (`""` for the
/// root), with `.` and `..` worked out: `None` if it climbs out of the mesh.
fn within(dir: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// An absolute path with `.` and `..` worked out, without reading the disk.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            component => out.push(component),
        }
    }
    out
}

/// `/` or `\`, or a Windows drive (`C:/`), at the start: `\` already made `/`.
fn is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with('/') || (bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/')
}

/// A relative path, `/`-separated.
fn slashed(path: &Path) -> String {
    path.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

fn order(path: &Path) -> (String, PathBuf) {
    (path.to_string_lossy().to_lowercase(), path.to_path_buf())
}

/// A link target as an index key: trimmed, `/`-separated, lowercase, with no
/// leading `./` or `/`.
fn normalize(target: &str) -> String {
    let mut target = target.trim().replace('\\', "/");
    while let Some(rest) = target.strip_prefix("./") {
        target = rest.to_string();
    }
    target.trim_start_matches('/').to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(rels: &[&str]) -> Mesh {
        Mesh::from_files("/m", rels.iter().map(|rel| rel.to_string()))
    }

    fn link(kind: Kind, target: &str) -> Link {
        Link {
            kind,
            embed: false,
            target: target.into(),
            heading: None,
            alias: None,
            label: target.into(),
            width: None,
            height: None,
            range: 0..0,
        }
    }

    /// Where `[[target]]`, written in `/m/Home.md`, goes.
    fn wiki(v: &Mesh, target: &str) -> Resolved {
        v.resolve(&link(Kind::Wiki, target), Path::new("/m/Home.md"))
    }

    fn note(path: &str) -> Resolved {
        Resolved::Note(path.into())
    }

    fn ambiguous(paths: &[&str]) -> Resolved {
        Resolved::Ambiguous(paths.iter().map(PathBuf::from).collect())
    }

    #[test]
    fn names_resolve_anywhere_ignoring_case() {
        let v = mesh(&["Projects/Plan.md", "Ideas.md"]);
        assert_eq!(wiki(&v, "plan"), note("/m/Projects/Plan.md"));
        assert_eq!(wiki(&v, "IDEAS.md"), note("/m/Ideas.md"));
        assert_eq!(wiki(&v, "Projects/Plan"), note("/m/Projects/Plan.md"));
        assert_eq!(wiki(&v, "nowhere"), Resolved::Unresolved);
    }

    #[test]
    fn an_empty_target_is_the_note_itself() {
        let v = mesh(&["Home.md"]);
        assert_eq!(wiki(&v, ""), note("/m/Home.md"));
    }

    #[test]
    fn clashing_names_are_ambiguous_from_anywhere() {
        let v = mesh(&["Projects/Notes.md", "Archive/Notes.md", "Archive/Old/Notes.md"]);
        let expected = ambiguous(&["/m/Archive/Notes.md", "/m/Archive/Old/Notes.md", "/m/Projects/Notes.md"]);
        for from in ["/m/Projects/Plan.md", "/m/Archive/Old/x.md", "/m/Home.md"] {
            assert_eq!(v.resolve(&link(Kind::Wiki, "notes"), Path::new(from)), expected, "from {from}");
        }
    }

    #[test]
    fn a_path_still_names_one_note() {
        let v = mesh(&["Notes/A.md", "x/Notes/A.md", "Archive/Old/Notes.md", "Projects/Notes.md"]);
        // From the root, though another path ends the same way.
        assert_eq!(wiki(&v, "Notes/A"), note("/m/Notes/A.md"));
        // The end of a path that only one note's path ends with.
        assert_eq!(wiki(&v, "Old/Notes"), note("/m/Archive/Old/Notes.md"));
        assert_eq!(wiki(&v, "A"), ambiguous(&["/m/Notes/A.md", "/m/x/Notes/A.md"]));
    }

    #[test]
    fn the_end_of_a_path_can_clash_too() {
        let v = mesh(&["a/Projects/Plan.md", "b/Projects/Plan.md"]);
        assert_eq!(wiki(&v, "Projects/Plan"), ambiguous(&["/m/a/Projects/Plan.md", "/m/b/Projects/Plan.md"]));
    }

    #[test]
    fn partial_paths_match_the_end_of_a_path() {
        let v = mesh(&["deep/down/Projects/Plan.md"]);
        assert_eq!(wiki(&v, "Projects/Plan"), note("/m/deep/down/Projects/Plan.md"));
    }

    #[test]
    fn paths_that_differ_only_in_case_clash() {
        // A case-sensitive disk allows both.
        let v = mesh(&["P/Notes.md", "P/notes.md"]);
        let both = ambiguous(&["/m/P/Notes.md", "/m/P/notes.md"]);
        assert_eq!(wiki(&v, "P/Notes"), both);
        assert_eq!(wiki(&v, "Notes"), both);
    }

    #[test]
    fn attachments_resolve_by_file_name() {
        let v = mesh(&["attachments/Pic One.PNG", "Note.with.dots.md"]);
        assert_eq!(wiki(&v, "pic one.png"), Resolved::File("/m/attachments/Pic One.PNG".into()));
        assert_eq!(wiki(&v, "Note.with.dots"), note("/m/Note.with.dots.md"));
    }

    #[test]
    fn a_note_and_an_attachment_never_clash() {
        let v = mesh(&["Plan.md", "files/Plan.pdf"]);
        assert_eq!(v.clashes(), Clashes::default());
        assert_eq!(wiki(&v, "Plan"), note("/m/Plan.md"));
        assert_eq!(wiki(&v, "Plan.pdf"), Resolved::File("/m/files/Plan.pdf".into()));
    }

    #[test]
    fn clashes_are_listed_in_a_stable_order() {
        let v = mesh(&["z/b.md", "y/B.md", "a/pic.png", "b/Pic.PNG", "x/b.md", "Notes.md", "q/notes.md", "lone.md"]);
        let paths = |ps: &[&str]| ps.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(
            v.clashes(),
            Clashes {
                notes: vec![paths(&["/m/Notes.md", "/m/q/notes.md"]), paths(&["/m/x/b.md", "/m/y/B.md", "/m/z/b.md"])],
                attachments: vec![paths(&["/m/a/pic.png", "/m/b/Pic.PNG"])],
            }
        );
    }

    fn fixture_vault() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault").canonicalize().unwrap()
    }

    #[test]
    fn markdown_links_are_paths_first() {
        let root = fixture_vault();
        let v = Mesh::index(&root);
        let md = |from: &str, target: &str| v.resolve(&link(Kind::Markdown, target), &root.join(from));
        // The file is there, but outside the mesh.
        assert_eq!(md("Home.md", "../plain/Other.md"), Resolved::External);
        assert_eq!(md("Projects/Plan.md", "Notes.md"), Resolved::Note(root.join("Projects/Notes.md")));
        assert_eq!(md("Home.md", "Projects/Plan"), Resolved::Note(root.join("Projects/Plan.md")));
        assert_eq!(md("Projects/Plan.md", "/Ideas.md"), Resolved::Note(root.join("Ideas.md")));
        assert_eq!(md("Home.md", "attachments/pixel.png"), Resolved::File(root.join("attachments/pixel.png")));
        // No such path: then a name.
        assert_eq!(md("Projects/Plan.md", "pixel.png"), Resolved::File(root.join("attachments/pixel.png")));
        assert!(matches!(md("Home.md", "Notes.md"), Resolved::Ambiguous(c) if c.len() == 3));
        assert_eq!(md("Home.md", "Gone.md"), Resolved::Unresolved);
        assert_eq!(md("Home.md", ""), Resolved::Note(root.join("Home.md")));
    }

    #[test]
    fn external_destinations_are_left_alone() {
        let v = mesh(&["https.md"]);
        let md = |target: &str| v.resolve(&link(Kind::Markdown, target), Path::new("/m/Home.md"));
        assert_eq!(md("https://example.com"), Resolved::External);
        assert_eq!(md("mailto:"), Resolved::External);
        assert_eq!(md("//example.com/x"), Resolved::External);
        assert_eq!(md("file:///m/https.md"), Resolved::External);
        // A Windows drive isn't a scheme, but this path leaves the mesh.
        assert_eq!(md("C:/nowhere/x.md"), Resolved::External);
        assert_eq!(md("C:\\nowhere\\x.md"), Resolved::External);
    }

    /// Where `[x](target)`, written in `/m/<from>`, goes, and the path outside
    /// the mesh it names, if it leaves it.
    fn md(v: &Mesh, from: &str, target: &str) -> (Resolved, Option<PathBuf>) {
        let (link, from) = (link(Kind::Markdown, target), Path::new("/m").join(from));
        (v.resolve(&link, &from), v.outside_path(&link, &from))
    }

    #[test]
    fn markdown_paths_resolve_from_the_index() {
        // Nothing here is on disk: only the index is read.
        let v = mesh(&["Home.md", "Ideas.md", "Projects/Plan.md", "Projects/Notes.md", "attachments/pic.png"]);
        let inside = |from, target| md(&v, from, target).0;
        assert_eq!(inside("Projects/Plan.md", "Notes.md"), note("/m/Projects/Notes.md"));
        assert_eq!(inside("Projects/Plan.md", "../Ideas.md"), note("/m/Ideas.md"));
        assert_eq!(inside("Projects/Plan.md", "./Notes"), note("/m/Projects/Notes.md"));
        assert_eq!(inside("Home.md", "Projects/../Ideas.md"), note("/m/Ideas.md"));
        assert_eq!(inside("Home.md", "PROJECTS/plan.MD"), note("/m/Projects/Plan.md"));
        // From the root, when not from the note's folder.
        assert_eq!(inside("Projects/Plan.md", "attachments/pic.png"), Resolved::File("/m/attachments/pic.png".into()));
        // An absolute path in the mesh, and one from the root.
        assert_eq!(inside("Home.md", "/m/Projects/Plan.md"), note("/m/Projects/Plan.md"));
        assert_eq!(inside("Projects/Plan.md", "/Ideas.md"), note("/m/Ideas.md"));
        assert_eq!(inside("Home.md", "/m/Gone.md"), Resolved::Unresolved);
        // Not in the index, though it may be on disk: dot-folders aren't in a mesh.
        assert_eq!(inside("Home.md", ".obsidian/app.json"), Resolved::Unresolved);
    }

    #[test]
    fn paths_that_leave_the_mesh_are_external() {
        let v = mesh(&["Home.md", "Ideas.md", "a/b/Deep.md"]);
        let outside = |path: &str| (Resolved::External, Some(PathBuf::from(path)));
        assert_eq!(md(&v, "Home.md", "../elsewhere.md"), outside("/elsewhere.md"));
        assert_eq!(md(&v, "a/b/Deep.md", "../../Ideas.md"), (note("/m/Ideas.md"), None));
        assert_eq!(md(&v, "a/b/Deep.md", "../../../x/y.pdf"), outside("/x/y.pdf"));
        assert_eq!(md(&v, "Home.md", "/etc/hosts"), outside("/etc/hosts"));
        assert_eq!(md(&v, "Home.md", "/m/../w/Note.md"), outside("/w/Note.md"));
        // A leading `/` that names nothing from the root is a path on disk.
        assert_eq!(md(&v, "Home.md", "/Gone.md"), outside("/Gone.md"));
        // Links that don't leave the mesh have no outside path.
        assert_eq!(md(&v, "Home.md", "Gone.md"), (Resolved::Unresolved, None));
        assert_eq!(md(&v, "Home.md", "https://example.com"), (Resolved::External, None));
        let wikilink = link(Kind::Wiki, "../elsewhere");
        assert_eq!(v.outside_path(&wikilink, Path::new("/m/Home.md")), None);
    }

    #[test]
    fn no_limits_by_default() {
        let v = Mesh::index(fixture_vault());
        assert!(!v.is_truncated());
        assert!(v.notes().any(|note| note.ends_with("Embeds/Deep5.md")));
    }

    #[test]
    fn limits_skip_folders_and_stop_early() {
        let skipping = Limits { skip: vec!["Embeds".into()], max_files: None };
        let v = Mesh::index_with(fixture_vault(), &skipping);
        assert!(!v.notes().any(|note| note.to_string_lossy().contains("Embeds")));
        assert!(v.notes().any(|note| note.ends_with("Home.md")));

        let stopping = Limits { skip: vec![], max_files: Some(3) };
        let v = Mesh::index_with(fixture_vault(), &stopping);
        assert!(v.is_truncated());
        assert_eq!(v.notes.len() + v.files.len(), 3);
    }
}
