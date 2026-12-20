//! Runs every case in `fixtures/cases.json` and reports every failure, not
//! just the first. A case that panics fails on its own; the rest still run.
//!
//! A field or a section the runner doesn't know fails too, so a typo in
//! `cases.json` can't pass by being ignored. So does a case that doesn't name
//! a numbered section of `docs/spec.md` in `"spec"`, and a `"version"` that
//! isn't the one in the spec's title: the spec and the cases change together.

use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use md_mesh_core::{Link, Resolved, Mesh, frontmatter, headings, links, mesh};
use serde_json::Value;

type Check = fn(&Value) -> Result<(), String>;

/// Each section of `cases.json`, the fields its cases may have, and its check.
const SECTIONS: &[(&str, &[&str], Check)] = &[
    ("mesh_roots", &["note", "root", "why"], mesh_root),
    ("duplicates", &["mesh", "notes", "attachments", "why"], duplicates),
    (
        "links",
        &[
            "from",
            "link",
            "in_table",
            "note",
            "heading",
            "label",
            "file",
            "width",
            "height",
            "unresolved",
            "ambiguous",
            "candidates",
            "external",
            "why",
        ],
        link,
    ),
    ("not_links", &["from", "text", "why"], not_link),
    ("headings", &["note", "fragment", "heading", "why"], heading),
    (
        "embeds",
        &[
            "from",
            "embed",
            "note",
            "heading",
            "starts_with",
            "contains",
            "excludes",
            "missing",
            "ambiguous",
            "candidates",
            "why",
        ],
        embed,
    ),
    ("front_matter", &["note", "front_matter", "body_starts_with", "why"], front_matter),
];

#[test]
fn cases() {
    let cases: Value = serde_json::from_str(&read(&fixtures().join("cases.json"))).expect("cases.json is JSON");
    let spec = read(&fixtures().join("../docs/spec.md"));
    let spec_sections = numbered_sections(&spec);
    let mut passed = 0;
    let mut failed = Vec::new();

    for key in cases.as_object().expect("cases.json is an object").keys() {
        if !matches!(key.as_str(), "about" | "version") && !SECTIONS.iter().any(|(name, _, _)| name == key) {
            failed.push(format!("{key}: a section the runner doesn't know"));
        }
    }
    let title = format!("# md-mesh: {}", cases["version"].as_str().unwrap_or("(no version)"));
    if spec.lines().next() != Some(title.as_str()) {
        failed.push(format!("version: the spec's title isn't {title:?}"));
    }

    // A case that panics is reported below; the default hook would also
    // print each panic as it happens.
    panic::set_hook(Box::new(|_| {}));
    for (name, fields, check) in SECTIONS {
        for case in cases[name].as_array().into_iter().flatten() {
            let outcome = well_formed(case, fields, &spec_sections).and_then(|()| {
                panic::catch_unwind(AssertUnwindSafe(|| check(case)))
                    .unwrap_or_else(|payload| Err(format!("panicked: {}", panic_message(&*payload))))
            });
            match outcome {
                Ok(()) => passed += 1,
                Err(why) => failed.push(format!("{name}: {case}\n    {why}")),
            }
        }
    }
    let _ = panic::take_hook();

    assert!(failed.is_empty(), "{passed} passed, {} failed:\n\n{}\n", failed.len(), failed.join("\n\n"));
}

fn mesh_root(case: &Value) -> Result<(), String> {
    let got = mesh::root_for(&path(&case["note"]));
    same("root", rel(&got), string(&case["root"]))
}

fn duplicates(case: &Value) -> Result<(), String> {
    let clashes = Mesh::index(path(&case["mesh"])).clashes();
    same("notes", groups(&clashes.notes), expected_groups(&case["notes"]))?;
    same("attachments", groups(&clashes.attachments), expected_groups(&case["attachments"]))
}

fn link(case: &Value) -> Result<(), String> {
    let from = path(&case["from"]);
    let mut text = string(&case["link"]);
    if case["in_table"] == true {
        text = format!("| Link |\n|---|\n| {} |\n", text.replace('|', "\\|"));
    }
    let link = only_link(&text)?;
    let resolved = Mesh::open(&from).resolve(&link, &from);

    if let Some(label) = case["label"].as_str() {
        same("label", link.label.as_str(), label)?;
    }
    if case.get("note").is_some() || case.get("file").is_some() {
        same("heading", link.heading.as_deref(), case["heading"].as_str())?;
        same("width", link.width, number(&case["width"]))?;
        same("height", link.height, number(&case["height"]))?;
    }
    same_target(case, &link, &resolved)
}

fn not_link(case: &Value) -> Result<(), String> {
    let found = links::find(&string(&case["text"]));
    if found.is_empty() { Ok(()) } else { Err(format!("found links: {found:?}")) }
}

fn heading(case: &Value) -> Result<(), String> {
    let text = read(&path(&case["note"]));
    let (_, body) = frontmatter::split(&text);
    let got = headings::section(body, &string(&case["fragment"])).map(|range| first_line(&body[range]));
    same("heading", got.as_deref(), case["heading"].as_str())
}

fn embed(case: &Value) -> Result<(), String> {
    let from = path(&case["from"]);
    let link = only_link(&string(&case["embed"]))?;
    if !link.embed {
        return Err(format!("not an embed: {link:?}"));
    }
    let resolved = Mesh::open(&from).resolve(&link, &from);

    if let Some(label) = case["missing"].as_str() {
        same("label", link.label.as_str(), label)?;
        return match &resolved {
            Resolved::Unresolved => Ok(()),
            Resolved::Note(note) => {
                let heading = link.heading.as_deref().ok_or("the note exists and no heading is named")?;
                let text = read(note);
                match headings::section(frontmatter::split(&text).1, heading) {
                    None => Ok(()),
                    Some(_) => Err(format!("found the section {heading:?} in {}", rel(note))),
                }
            }
            other => Err(format!("expected missing, got {}", show(other))),
        };
    }

    same_target(case, &link, &resolved)?;
    let (Resolved::Note(note), Some(heading)) = (&resolved, case["heading"].as_str()) else {
        return Ok(());
    };
    same("heading", link.heading.as_deref(), Some(heading))?;
    let text = read(note);
    let (_, body) = frontmatter::split(&text);
    let range = headings::section(body, heading).ok_or(format!("no section {heading:?}"))?;
    let section = &body[range];
    if let Some(start) = case["starts_with"].as_str()
        && !section.starts_with(start)
    {
        return Err(format!("section doesn't start with {start:?}: {section:?}"));
    }
    for part in strings(&case["contains"]) {
        if !section.contains(&part) {
            return Err(format!("section lacks {part:?}: {section:?}"));
        }
    }
    for part in strings(&case["excludes"]) {
        if section.contains(&part) {
            return Err(format!("section holds {part:?}: {section:?}"));
        }
    }
    Ok(())
}

fn front_matter(case: &Value) -> Result<(), String> {
    let text = read(&path(&case["note"]));
    let (got, body) = frontmatter::split(&text);
    same("front matter", got, case["front_matter"].as_str())?;
    let start = string(&case["body_starts_with"]);
    if body.starts_with(&start) { Ok(()) } else { Err(format!("body doesn't start with {start:?}: {body:?}")) }
}

/// Checks where a link went against whichever of `note`, `file`,
/// `unresolved`, `ambiguous` and `external` the case gives.
fn same_target(case: &Value, link: &Link, resolved: &Resolved) -> Result<(), String> {
    let expected = if let Some(note) = case["note"].as_str() {
        Resolved::Note(fixture(note))
    } else if let Some(file) = case["file"].as_str() {
        Resolved::File(fixture(file))
    } else if let Some(target) = case["unresolved"].as_str() {
        same("target", link.target.as_str(), target)?;
        Resolved::Unresolved
    } else if let Some(target) = case["ambiguous"].as_str() {
        same("target", link.target.as_str(), target)?;
        Resolved::Ambiguous(strings(&case["candidates"]).iter().map(|c| fixture(c)).collect())
    } else if let Some(target) = case["external"].as_str() {
        same("target", link.target.as_str(), target)?;
        Resolved::External
    } else {
        return Err("the case says nowhere for the link to go".into());
    };
    if *resolved == expected { Ok(()) } else { Err(format!("expected {}, got {}", show(&expected), show(resolved))) }
}

fn only_link(text: &str) -> Result<Link, String> {
    let mut found = links::find(text);
    match found.len() {
        1 => Ok(found.remove(0)),
        n => Err(format!("expected one link, found {n}: {found:?}")),
    }
}

/// A case is an object with only the fields its section knows, and names
/// the part of the spec it tests.
fn well_formed(case: &Value, fields: &[&str], spec_sections: &[String]) -> Result<(), String> {
    let object = case.as_object().ok_or("a case that isn't an object")?;
    match case["spec"].as_str() {
        None => return Err("no \"spec\": the case doesn't say which section of the spec it tests".into()),
        Some(section) if !spec_sections.iter().any(|s| s == section) => {
            return Err(format!("\"spec\": the spec has no section {section}"));
        }
        Some(_) => {}
    }
    match object.keys().find(|key| *key != "spec" && !fields.contains(&key.as_str())) {
        Some(key) => Err(format!("a field the runner doesn't know: {key:?}")),
        None => Ok(()),
    }
}

/// The numbers of the spec's numbered headings: `3.7` from `### 3.7 Headings`,
/// `3` from `## 3. Level 0`.
fn numbered_sections(spec: &str) -> Vec<String> {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    spec.lines()
        .filter(|line| line.starts_with('#'))
        .filter_map(|line| line.trim_start_matches('#').split_whitespace().next())
        .map(|number| number.trim_end_matches('.'))
        .filter(|number| number.split('.').all(digits))
        .map(str::to_string)
        .collect()
}

fn same<T: PartialEq + std::fmt::Debug>(what: &str, got: T, expected: T) -> Result<(), String> {
    if got == expected { Ok(()) } else { Err(format!("{what}: expected {expected:?}, got {got:?}")) }
}

fn show(resolved: &Resolved) -> String {
    match resolved {
        Resolved::Note(path) => format!("note {}", rel(path)),
        Resolved::File(path) => format!("file {}", rel(path)),
        Resolved::Unresolved => "unresolved".into(),
        Resolved::Ambiguous(candidates) => {
            format!("ambiguous {:?}", candidates.iter().map(|c| rel(c)).collect::<Vec<_>>())
        }
        Resolved::External => "external".into(),
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(no message)".into())
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").canonicalize().expect("fixtures/ exists")
}

/// A path as `cases.json` writes it, relative to `fixtures/`, made absolute.
fn fixture(rel: &str) -> PathBuf {
    fixtures().join(rel)
}

fn path(value: &Value) -> PathBuf {
    fixture(&string(value))
}

/// A path as `cases.json` writes it: relative to `fixtures/`, with `/`.
fn rel(path: &Path) -> String {
    match path.strip_prefix(fixtures()) {
        Ok(rel) => rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"),
        Err(_) => path.display().to_string(),
    }
}

fn groups(groups: &[Vec<PathBuf>]) -> Vec<Vec<String>> {
    groups.iter().map(|group| group.iter().map(|p| rel(p)).collect()).collect()
}

fn expected_groups(value: &Value) -> Vec<Vec<String>> {
    value.as_array().into_iter().flatten().map(strings).collect()
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_else(|| panic!("expected a string, got {value}")).to_string()
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().map(string).collect()
}

fn number(value: &Value) -> Option<u32> {
    value.as_u64().map(|n| u32::try_from(n).expect("a size that fits u32"))
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").to_string()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|err| panic!("reading {}: {err}", path.display()))
}
