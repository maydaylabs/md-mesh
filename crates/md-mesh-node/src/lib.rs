//! A node of md-mesh Level 1 (`docs/spec.md` §4): it serves meshes over
//! HTTP, to clients holding a token or a share link, and its public meshes
//! to anyone. `tests/cases.rs` runs
//! every case in `fixtures/cases-level-1.json`.
//!
//! The node is a plain function from a request to a response,
//! [`Node::handle`], with the network kept outside it, so the cases run
//! in-process.
//!
//! A path to read is only ever looked up in the mesh's list of files,
//! never joined onto a folder on disk, so no way of writing a path reaches a
//! file outside the mesh. A path to write is checked part by part instead:
//! no dot-folder, no `..`, no symlinked folder, nothing but a plain file at
//! the end (§5.4).

use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use md_mesh_core::{Link, Resolved, Mesh};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The largest note the node takes in a `PUT`, in bytes (§5.4): a
/// mebibyte, as nginx takes by default.
pub const MAX_NOTE: usize = 1 << 20;

/// The version of the spec this node follows (§4.2).
pub const SPEC_VERSION: &str = "draft 5";

/// How long a share link lasts (§4.10).
pub const SHARE_LIFE: Duration = Duration::from_secs(24 * 60 * 60);

/// A request as it arrived, its path untouched.
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub method: String,
    /// The path and query as sent, percent-encoding and all.
    pub target: String,
    pub headers: Vec<(String, String)>,
    /// The client's address, as the server in front of the node gives it,
    /// for the request limit and the log.
    pub peer: Option<String>,
    /// The request's body: a note's new text, in a `PUT` (§5.4).
    pub body: Vec<u8>,
}

impl Request {
    /// A header's value, by its name in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// A header's value, by its name in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }

    fn ok(content_type: &str, body: Vec<u8>) -> Response {
        let headers =
            vec![("Content-Type".into(), content_type.into()), ("Content-Length".into(), body.len().to_string())];
        Response { status: 200, headers, body }
    }

    /// An error, with a line of text saying what it is.
    fn error(status: u16, text: &str) -> Response {
        Response { status, ..Response::ok("text/plain; charset=utf-8", format!("{text}\n").into_bytes()) }
    }

    /// `413`, with the headers every answer carries, for a program that
    /// stops reading a body larger than [`MAX_NOTE`].
    pub fn too_large() -> Response {
        secured(Response::error(413, "the note is too large"))
    }

    fn with(mut self, name: &str, value: impl Into<String>) -> Response {
        self.headers.push((name.into(), value.into()));
        self
    }
}

/// What a token may do (§4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Read,
    /// Write the mesh's notes, and read it too (§5.4).
    Write,
}

/// What a token is issued for.
#[derive(Debug, Clone)]
pub struct Grant {
    pub mesh: String,
    pub scope: Scope,
    /// For a share link (§4.10), when it was issued: it lasts a day.
    pub shared: Option<SystemTime>,
}

/// A token as issued: its id, for logs and revoking, and the token itself,
/// which is shown once. The node keeps only its hash.
#[derive(Debug, Clone)]
pub struct Issued {
    pub id: String,
    pub token: String,
}

/// The tokens a node has issued (§4.6). Only each token's hash is kept, so
/// nothing here can be used to read.
#[derive(Debug, Default)]
pub struct Tokens {
    held: Vec<Held>,
}

/// A token as the node keeps it: its hash, never the token.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held {
    /// The start of the hash: the token's name in logs, and for revoking.
    pub id: String,
    /// The token's SHA-256, as hex.
    pub hash: String,
    /// Called `vault` before draft 3, so a `tokens.json` written then still
    /// loads.
    #[serde(alias = "vault")]
    pub mesh: String,
    pub scope: Scope,
    /// For a share link (§4.10), when it was issued, in seconds since 1970.
    pub shared: Option<u64>,
    pub revoked: bool,
}

impl Tokens {
    /// Issues a token for `grant`: 32 random bytes, as hex.
    pub fn issue(&mut self, grant: Grant) -> Issued {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).expect("the system gives random bytes");
        let token = hex(&bytes);
        let hash = hash(&token);
        let id = hash[..12].to_string();
        let shared = grant.shared.map(|issued| issued.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs()));
        self.held.push(Held { id: id.clone(), hash, mesh: grant.mesh, scope: grant.scope, shared, revoked: false });
        Issued { id, token }
    }

    /// Revokes the token with this id, and says whether there was one.
    pub fn revoke(&mut self, id: &str) -> bool {
        let held = self.held.iter_mut().find(|held| held.id == id);
        held.map(|held| held.revoked = true).is_some()
    }

    /// Every token issued, in the order issued, revoked or not.
    pub fn iter(&self) -> impl Iterator<Item = &Held> {
        self.held.iter()
    }

    /// The tokens as `tokens.json` holds them.
    pub fn to_json(&self) -> String {
        #[derive(Serialize)]
        struct File<'a> {
            tokens: &'a [Held],
        }
        let mut json = serde_json::to_string_pretty(&File { tokens: &self.held }).expect("tokens are JSON");
        json.push('\n');
        json
    }

    /// The tokens in a `tokens.json`.
    pub fn from_json(json: &str) -> Result<Tokens, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            tokens: Vec<Held>,
        }
        let file: File = serde_json::from_str(json).map_err(|err| err.to_string())?;
        let sound = |held: &Held| {
            held.hash.len() == 64
                && held.hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                && held.id == held.hash[..12]
        };
        match file.tokens.iter().find(|held| !sound(held)) {
            Some(held) => {
                Err(format!("token {:?}: its hash must be a SHA-256 in hex, and its id the hash's start", held.id))
            }
            None => Ok(Tokens { held: file.tokens }),
        }
    }

    /// What the node keeps of `token`, if it issued it.
    fn find(&self, token: &str) -> Option<&Held> {
        let hash = hash(token);
        self.held.iter().find(|held| held.hash == hash)
    }
}

#[derive(Debug, Default)]
pub struct Node {
    /// The node's name, as discovery gives it.
    name: String,
    /// The address clients reach the node at, without a final `/`: the
    /// start of every address it gives (§4.11).
    url: String,
    /// Each mesh's name and folder.
    meshes: Vec<(String, PathBuf)>,
    /// The meshes served openly, to anyone, with no token (§4.12).
    public: Vec<String>,
    tokens: Tokens,
    limit: Option<Limit>,
    /// Held while a note is written, so two writes never cross (§5.4).
    writing: Mutex<()>,
}

/// Who is asking: the token they hold, if any is good, and whether it came
/// in a share link.
#[derive(Clone, Copy)]
struct Reader<'a> {
    held: Option<&'a Held>,
    in_link: bool,
}

/// How many requests a minute the node answers (§4.6): so many per token,
/// and so many per address for requests without a valid token.
#[derive(Debug)]
struct Limit {
    per_token: u32,
    per_address: u32,
    /// The minute being counted, and the requests in it so far, by token id
    /// or address.
    counted: Mutex<(u64, HashMap<String, u32>)>,
}

impl Node {
    pub fn new() -> Node {
        Node { name: "md-mesh-node".into(), url: "http://localhost".into(), ..Node::default() }
    }

    /// Names the node, as discovery gives it.
    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    /// Sets the address clients reach the node at, such as
    /// `https://mesh.example`, which every address it gives starts with
    /// (§4.11). Behind a proxy it can't be told from the request.
    pub fn set_url(&mut self, url: &str) {
        self.url = url.trim_end_matches('/').to_string();
    }

    /// Answers only so many requests a minute per token, and per address for
    /// requests without a valid token, and `429` beyond that (§4.6).
    pub fn limit(&mut self, per_token: u32, per_address: u32) {
        self.limit = Some(Limit { per_token, per_address, counted: Mutex::default() });
    }

    /// Serves the mesh at `root` as `name`, which may hold only letters,
    /// digits, `-` and `_`, since it goes in the mesh's paths as written.
    pub fn serve(&mut self, name: &str, root: impl Into<PathBuf>) -> Result<(), String> {
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(format!("a mesh's name may hold only letters, digits, - and _: {name:?}"));
        }
        if self.meshes.iter().any(|(served, _)| served == name) {
            return Err(format!("two meshes called {name}"));
        }
        self.meshes.push((name.to_string(), root.into()));
        Ok(())
    }

    /// Serves the mesh called `name`, already served, openly: anyone may read
    /// it, with no token (§4.12).
    pub fn set_public(&mut self, name: &str) -> Result<(), String> {
        if !self.meshes.iter().any(|(served, _)| served == name) {
            return Err(format!("no mesh called {name} is served, to serve openly"));
        }
        if !self.public.iter().any(|public| public == name) {
            self.public.push(name.to_string());
        }
        Ok(())
    }

    /// Issues a token: 32 random bytes, as hex.
    pub fn issue(&mut self, grant: Grant) -> Issued {
        self.tokens.issue(grant)
    }

    /// Revokes the token with this id, and says whether there was one.
    pub fn revoke(&mut self, id: &str) -> bool {
        self.tokens.revoke(id)
    }

    /// Replaces the node's tokens, as when `tokens.json` changes.
    pub fn set_tokens(&mut self, tokens: Tokens) {
        self.tokens = tokens;
    }

    /// The node's answer to `request`, at `now`.
    pub fn handle(&self, request: &Request, now: SystemTime) -> Response {
        let mut response = secured(self.answer(request, now));
        if request.method == "HEAD" {
            response.body.clear();
        }
        response
    }

    fn answer(&self, request: &Request, now: SystemTime) -> Response {
        // The query is never read, so a token in it counts for nothing.
        let target = request.target.split('?').next().unwrap_or("");
        let (token, link, path) = match target.strip_prefix("/s/") {
            Some(rest) => {
                let (token, path) = rest.split_once('/').unwrap_or((rest, ""));
                (Some(token), Some(&target[..3 + token.len()]), path)
            }
            None => (bearer(request), None, target.strip_prefix('/').unwrap_or(target)),
        };
        let held = self.held(token, link.is_some(), now);
        if let Some(wait) = self.over_limit(held, request, now) {
            return Response::error(429, "too many requests").with("Retry-After", wait.to_string());
        }
        if !matches!(request.method.as_str(), "GET" | "HEAD" | "PUT") {
            return Response::error(405, "method not allowed").with("Allow", "GET, HEAD, PUT");
        }
        // A token that is sent must be good, even to read a public mesh; with
        // none, only a public mesh may be read (§4.12).
        if (token.is_some() && held.is_none()) || (held.is_none() && self.public.is_empty()) {
            return unauthorized();
        }
        let reader = Reader { held, in_link: link.is_some() };
        // What the request may not read is `404` to a token, as if it weren't
        // there (§4.6), and `401` with no token, as always (§4.12).
        let refused = || if held.is_some() { not_found() } else { unauthorized() };
        if request.method == "PUT" {
            return self.put(path, reader, request);
        }
        // Every address the node gives starts so (§4.11): with a share link,
        // its `/s/<token>` too, so following one keeps the token.
        let at = format!("{}{}", self.url, link.unwrap_or(""));

        if path == ".well-known/md-mesh" {
            return self.discovery(reader, &at);
        }
        let (name, rest, in_view) = if let Some(rest) = path.strip_prefix("m/") {
            match rest.split_once('/') {
                Some((name, rest)) => (name, rest, false),
                // The index sits beside the mesh's files, never among them.
                None => {
                    let found =
                        rest.strip_suffix(".index.json").and_then(|name| Some((name, self.mesh(name, reader)?)));
                    return found.map_or_else(refused, |(name, root)| index(name, root, request, &at));
                }
            }
        } else if let Some(rest) = path.strip_prefix("view/") {
            // The view's own address works without its final `/` too (§4.9).
            let (name, rest) = rest.split_once('/').unwrap_or((rest, ""));
            (name, rest, true)
        } else {
            return refused();
        };
        let Some(root) = self.mesh(name, reader) else { return refused() };
        let mesh = listed(root);
        if in_view {
            return view(name, &mesh, rest, request, &at);
        }
        match decode(rest).filter(|rel| files(&mesh).contains(rel)) {
            Some(rel) => file(root, &rel, request),
            None => not_found(),
        }
    }

    /// What the node keeps of `token`, if it may be used here and now. A
    /// share link's token works only in a link, for a day; any other only in
    /// the `Authorization` header.
    fn held(&self, token: Option<&str>, in_link: bool, now: SystemTime) -> Option<&Held> {
        let held = self.tokens.find(token?)?;
        let usable = match held.shared {
            Some(issued) => {
                let issued = UNIX_EPOCH + Duration::from_secs(issued);
                in_link && now.duration_since(issued).unwrap_or_default() < SHARE_LIFE
            }
            None => !in_link,
        };
        (usable && !held.revoked).then_some(held)
    }

    /// Counts the request against its token, or against its address without
    /// a valid one, and says how many seconds to wait if that's over the
    /// limit (§4.6).
    fn over_limit(&self, held: Option<&Held>, request: &Request, now: SystemTime) -> Option<u64> {
        let limit = self.limit.as_ref()?;
        let (key, most) = match held {
            Some(held) => (format!("token {}", held.id), limit.per_token),
            None => (format!("address {}", request.peer.as_deref().unwrap_or("unknown")), limit.per_address),
        };
        let seconds = now.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        let mut counted = limit.counted.lock().unwrap_or_else(PoisonError::into_inner);
        if counted.0 != seconds / 60 {
            // A new minute: the last one's counts go, so they never pile up.
            *counted = (seconds / 60, HashMap::new());
        }
        let count = counted.1.entry(key).or_insert(0);
        *count = count.saturating_add(1);
        (*count > most).then_some(60 - seconds % 60)
    }

    /// The folder of the mesh called `name`, if `reader` may read it: the
    /// mesh its token is for, or a public mesh, with a token for another or
    /// none. A share link reads its own mesh only (§4.10, §4.12). One it may
    /// not read is as if it weren't there (§4.6).
    fn mesh(&self, name: &str, reader: Reader) -> Option<&Path> {
        let may = match reader.held {
            Some(grant) if grant.mesh == name => true,
            Some(_) if reader.in_link => false,
            _ => self.public.iter().any(|public| public == name),
        };
        if !may {
            return None;
        }
        self.meshes.iter().find(|(served, _)| served == name).map(|(_, root)| root.as_path())
    }

    /// A `PUT` of the note at `path`, the request's path after the node's
    /// own address (§5.4).
    fn put(&self, path: &str, reader: Reader, request: &Request) -> Response {
        let Some((name, rest)) = path.strip_prefix("m/").and_then(|rest| rest.split_once('/')) else {
            return Response::error(405, "only a mesh's notes are written").with("Allow", "GET, HEAD");
        };
        let writes = |grant: &Held| !reader.in_link && grant.scope == Scope::Write && grant.mesh == name;
        let Some(root) = self.mesh(name, reader).filter(|_| reader.held.is_some_and(writes)) else {
            // Writing is never public. A token that may read the mesh but not
            // write it gets `403`; any other, `404`, as if the mesh weren't
            // there (§4.6).
            return match reader.held {
                None => unauthorized(),
                Some(_) if self.mesh(name, reader).is_some() => Response::error(403, "this token may not write here"),
                Some(_) => not_found(),
            };
        };
        let Some(rel) = decode(rest) else { return not_found() };
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        write(root, &rel, request)
    }

    /// The meshes `reader` may read, and where each is served, each address
    /// starting with `at` (§4.2, §4.11, §4.12).
    fn discovery(&self, reader: Reader, at: &str) -> Response {
        let meshes = self
            .meshes
            .iter()
            .filter(|(name, _)| self.mesh(name, reader).is_some())
            .map(|(name, _)| Served {
                name: name.clone(),
                base: format!("{at}{}", base_path(name)),
                index: format!("{at}{}", index_path(name)),
                view: format!("{at}{}", view_path(name)),
            })
            .collect();
        let discovery = Discovery { md_mesh: SPEC_VERSION, node: &self.name, meshes };
        Response::ok("application/json", serde_json::to_vec(&discovery).expect("discovery is JSON"))
    }
}

/// Where the node serves a mesh's files (§4.4).
pub fn base_path(mesh: &str) -> String {
    format!("/m/{mesh}/")
}

/// Where the node serves a mesh's index (§4.3).
pub fn index_path(mesh: &str) -> String {
    format!("/m/{mesh}.index.json")
}

/// Where the node serves a mesh's view (§4.9).
pub fn view_path(mesh: &str) -> String {
    format!("/view/{mesh}/")
}

/// A request as the node logs it (§4.6), with no token in it: its method;
/// its path, without the query, where a client might have put a token, and
/// with a share link's token cut out; the status; the id of the token sent;
/// and the client's address.
pub fn log_line(request: &Request, status: u16) -> String {
    let target = request.target.split('?').next().unwrap_or("");
    let (token, path) = match target.strip_prefix("/s/") {
        Some(rest) => {
            let (token, path) = rest.split_once('/').unwrap_or((rest, ""));
            (Some(token), format!("/s/…/{path}"))
        }
        None => (bearer(request), target.to_string()),
    };
    let id = token.map_or_else(|| "-".to_string(), |token| hash(token)[..12].to_string());
    let from = request.peer.as_deref().unwrap_or("-");
    let line = format!("{} {path} {status} token={id} from={from}", request.method);
    line.chars().map(|c| if c.is_control() { '?' } else { c }).collect()
}

/// What discovery says (§4.2).
#[derive(Serialize)]
struct Discovery<'a> {
    #[serde(rename = "md-mesh")]
    md_mesh: &'a str,
    node: &'a str,
    meshes: Vec<Served>,
}

/// Where a mesh is served.
#[derive(Serialize)]
struct Served {
    name: String,
    base: String,
    index: String,
    view: String,
}

/// A mesh's index (§4.3).
#[derive(Serialize)]
struct Index<'a> {
    mesh: &'a str,
    files: Vec<Entry>,
}

/// A file in the index: its path, its full address, and the headers a `GET`
/// of it returns.
#[derive(Serialize)]
struct Entry {
    path: String,
    url: String,
    #[serde(rename = "Content-Type")]
    content_type: &'static str,
    #[serde(rename = "Content-Length")]
    content_length: usize,
    #[serde(rename = "Last-Modified")]
    last_modified: String,
    #[serde(rename = "ETag")]
    etag: String,
}

/// The headers a `GET` of a file sends.
struct Headers {
    content_type: &'static str,
    content_length: usize,
    last_modified: String,
    etag: String,
}

/// The mesh at `root` as the node serves it: every note and attachment
/// (§3.2), but no symlinked file that points outside the mesh (§4.4). The
/// view resolves links from it, as a client would from the index.
fn listed(root: &Path) -> Mesh {
    let found = Mesh::index(root);
    let Ok(canonical_root) = root.canonicalize() else { return Mesh::from_files(root, Vec::new()) };
    let inside = found
        .notes()
        .chain(found.attachments())
        .filter(|path| path.canonicalize().is_ok_and(|target| target.starts_with(&canonical_root)));
    Mesh::from_files(root, paths(&found, inside))
}

/// Paths in `mesh`, mesh-relative and `/`-separated.
fn paths(mesh: &Mesh, files: impl Iterator<Item = PathBuf>) -> Vec<String> {
    files.filter_map(|path| Some(slashed(path.strip_prefix(mesh.root()).ok()?))).collect()
}

/// Every file the node serves from `mesh`.
fn files(mesh: &Mesh) -> Vec<String> {
    paths(mesh, mesh.notes().chain(mesh.attachments()))
}

/// A file from the mesh, and the headers a `GET` of it sends. The index
/// lists the same headers, so the two always agree (§4.3).
fn stored(root: &Path, rel: &str) -> Option<(Vec<u8>, Headers)> {
    let path = root.join(rel);
    let body = fs::read(&path).ok()?;
    let modified = fs::metadata(&path).and_then(|metadata| metadata.modified()).unwrap_or(UNIX_EPOCH);
    let headers = Headers {
        content_type: content_type(rel),
        content_length: body.len(),
        last_modified: http_date(modified),
        etag: etag(&body),
    };
    Some((body, headers))
}

/// A file from the mesh, as stored (§4.4).
fn file(root: &Path, rel: &str, request: &Request) -> Response {
    let Some((body, headers)) = stored(root, rel) else { return not_found() };
    tagged(request, headers.content_type, body, headers.etag).with("Last-Modified", headers.last_modified)
}

/// The index of the mesh `name`, at `root` (§4.3): every file it serves,
/// sorted by lowercase path, then as written, each with its full address,
/// starting with `at`. It is built afresh for each request, so it is never
/// stale; its ETag changes whenever an entry does.
fn index(name: &str, root: &Path, request: &Request, at: &str) -> Response {
    let entry = |rel: &String| {
        let (_, headers) = stored(root, rel)?;
        Some(Entry {
            path: rel.clone(),
            url: format!("{at}{}{}", base_path(name), encode_path(rel)),
            content_type: headers.content_type,
            content_length: headers.content_length,
            last_modified: headers.last_modified,
            etag: headers.etag,
        })
    };
    let mut files: Vec<Entry> = files(&listed(root)).iter().filter_map(entry).collect();
    files.sort_by_cached_key(|entry| index_order(&entry.path));
    let body = serde_json::to_vec(&Index { mesh: name, files }).expect("an index is JSON");
    let etag = etag(&body);
    tagged(request, "application/json", body, etag)
}

/// The index's order (§4.3): by lowercase path, then as written.
fn index_order(path: &str) -> (String, String) {
    (path.to_lowercase(), path.to_string())
}

/// The view of the mesh `name` (§4.9): for an empty `rest`, the list of its
/// notes; else a note with its links resolved, or an attachment as stored.
/// Each address in it starts with `at` (§4.11).
fn view(name: &str, mesh: &Mesh, rest: &str, request: &Request, at: &str) -> Response {
    let base = format!("{at}{}", view_path(name));
    let mut notes = paths(mesh, mesh.notes());
    let page = if rest.is_empty() {
        notes.sort_by_cached_key(|note| index_order(note));
        let lines: String = notes
            .iter()
            .map(|note| format!("- [{}]({})\n", escape(without_md(note)), address(&base, note, None)))
            .collect();
        format!("# {name}\n\n{lines}")
    } else {
        let Some(rel) = decode(rest) else { return not_found() };
        if !notes.contains(&rel) {
            let attached = paths(mesh, mesh.attachments()).contains(&rel);
            return if attached { file(mesh.root(), &rel, request) } else { not_found() };
        }
        let Ok(text) = fs::read(mesh.root().join(&rel)) else { return not_found() };
        resolved(mesh, &base, &rel, &String::from_utf8_lossy(&text))
    };
    let body = page.into_bytes();
    let etag = etag(&body);
    tagged(request, "text/markdown; charset=utf-8", body, etag)
}

/// The note at `rel`, with each link replaced where it stands by one to its
/// target in the view at `base` (§4.9). Front matter and code stay as
/// written.
fn resolved(mesh: &Mesh, base: &str, rel: &str, text: &str) -> String {
    let (_, body) = md_mesh_core::frontmatter::split(text);
    let offset = text.len() - body.len();
    let from = mesh.root().join(rel);
    let (mut page, mut done) = (String::with_capacity(text.len()), 0);
    for link in md_mesh_core::links::find(body) {
        let range = offset + link.range.start..offset + link.range.end;
        if range.start < done {
            continue;
        }
        page.push_str(&text[done..range.start]);
        page.push_str(&replaced(mesh, base, &from, &link).unwrap_or_else(|| text[range.clone()].to_string()));
        done = range.end;
    }
    page.push_str(&text[done..]);
    page
}

/// What `link`, in the note at `from`, becomes in the view at `base`, by
/// §4.9's table; `None` leaves it as written.
fn replaced(mesh: &Mesh, base: &str, from: &Path, link: &Link) -> Option<String> {
    let label = escape(&link.label);
    let heading = link.heading.as_deref();
    let to = |path: &Path| path.strip_prefix(mesh.root()).ok().map(slashed);
    Some(match mesh.resolve(link, from) {
        Resolved::Note(path) | Resolved::File(path) => match to(&path) {
            Some(target) => format!("[{label}]({})", address(base, &target, heading)),
            None => label,
        },
        Resolved::Ambiguous(candidates) => {
            let named: Vec<String> = candidates
                .iter()
                .filter_map(|path| to(path))
                .map(|target| format!("[{}]({})", escape(without_md(&target)), address(base, &target, heading)))
                .collect();
            format!("{label} (ambiguous: {})", named.join(", "))
        }
        Resolved::Unresolved => label,
        // A path that leaves the mesh, or a `file:` URL, is dead (§4.8).
        Resolved::External if mesh.outside_path(link, from).is_some() || is_file_url(&link.target) => label,
        Resolved::External => return None,
    })
}

/// The full address of `to`, mesh-relative, in the view at `base` (§4.11):
/// percent-encoded, with `heading` after `#`.
fn address(base: &str, to: &str, heading: Option<&str>) -> String {
    let mut address = format!("{base}{}", encode_path(to));
    if let Some(heading) = heading.filter(|heading| !heading.is_empty()) {
        address.push('#');
        address.push_str(&encode(heading));
    }
    address
}

/// A mesh-relative path, each of its parts percent-encoded.
fn encode_path(path: &str) -> String {
    path.split('/').map(encode).collect::<Vec<_>>().join("/")
}

/// A note's path without `.md`, as the view names it.
fn without_md(path: &str) -> &str {
    let cut = path.len().saturating_sub(3);
    match path.get(cut..) {
        Some(extension) if extension.eq_ignore_ascii_case(".md") => &path[..cut],
        _ => path,
    }
}

/// Whether a link's target is a `file:` URL, which is dead over HTTP (§4.8).
fn is_file_url(target: &str) -> bool {
    target.get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:"))
}

/// A label with `\`, `[` and `]` escaped, so it can neither end a link early
/// nor start one.
fn escape(label: &str) -> String {
    let mut escaped = String::with_capacity(label.len());
    for c in label.chars() {
        if matches!(c, '\\' | '[' | ']') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// Percent-encodes all but unreserved characters (RFC 3986).
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// `body` with its ETag, or `304` if the client already has this version
/// (RFC 9110).
fn tagged(request: &Request, content_type: &str, body: Vec<u8>, etag: String) -> Response {
    let response = if unchanged(request.header("If-None-Match"), &etag) {
        Response { status: 304, ..Response::default() }
    } else {
        Response::ok(content_type, body)
    };
    response.with("ETag", etag)
}

/// A version tag from a file's content, so it survives a restart.
fn etag(body: &[u8]) -> String {
    format!("\"{}\"", &hex(&Sha256::digest(body))[..32])
}

/// Writes `request`'s body as the note at `rel` in the mesh at `root`, if
/// the request's condition holds (§5.1, §5.4).
fn write(root: &Path, rel: &str, request: &Request) -> Response {
    let parts: Vec<&str> = rel.split('/').collect();
    // Never a dot-file or a dot-folder, and never `.` or `..`: nothing the
    // mesh leaves out, and nothing outside it (§3.2).
    if parts.iter().any(|part| part.is_empty() || part.starts_with('.') || part.contains(['\\', '\0'])) {
        return not_found();
    }
    if !rel.to_lowercase().ends_with(".md") {
        return Response::error(405, "only notes are written, for now").with("Allow", "GET, HEAD");
    }
    if request.body.len() > MAX_NOTE {
        return Response::error(413, "the note is too large");
    }
    if std::str::from_utf8(&request.body).is_err() {
        return Response::error(400, "a note is UTF-8 text");
    }
    let create = match (request.header("If-Match"), request.header("If-None-Match")) {
        (Some(_), _) => false,
        (None, Some(value)) if value.trim() == "*" => true,
        _ => return Response::error(428, "a write names the version it replaces with If-Match, or creates with If-None-Match: *"),
    };
    // Each folder on the way is a folder of the mesh, never a symlink.
    let mut folder = root.to_path_buf();
    for part in &parts[..parts.len() - 1] {
        folder.push(part);
        match fs::symlink_metadata(&folder) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return not_found(),
            Err(err) if err.kind() == ErrorKind::NotFound => break,
            Err(_) => return not_written(),
        }
    }
    let target = root.join(rel);
    let current = match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.is_file() => match fs::read(&target) {
            Ok(body) => Some(body),
            Err(_) => return not_written(),
        },
        Ok(_) => return Response::error(409, "something other than a note is at that path"),
        Err(err) if err.kind() == ErrorKind::NotFound => None,
        Err(_) => return not_written(),
    };
    match (&current, create) {
        (Some(_), true) => return Response::error(412, "a note is already there"),
        (None, false) => return Response::error(412, "no note is there to replace"),
        (Some(body), false) if !matching(request.header("If-Match").unwrap_or(""), &etag(body)) => {
            return Response::error(412, "the note has changed since it was read");
        }
        _ => {}
    }
    if create && clashes(root, rel) {
        return Response::error(409, "a note with that name is already in the mesh");
    }
    match put_in_place(&target, &request.body, create) {
        Ok(()) => Response { status: if create { 201 } else { 204 }, ..Response::default() }.with("ETag", etag(&request.body)),
        Err(err) if err.kind() == ErrorKind::AlreadyExists => Response::error(412, "a note is already there"),
        Err(_) => not_written(),
    }
}

/// Whether `If-Match` names this version, compared strongly, as RFC 9110
/// has it, or is `*`, for any.
fn matching(if_match: &str, etag: &str) -> bool {
    if_match.trim() == "*" || if_match.split(',').any(|tag| tag.trim() == etag)
}

/// Whether a new note at `rel` would clash with a note already in the mesh
/// at `root`: the same name, ignoring case (§3.4).
fn clashes(root: &Path, rel: &str) -> bool {
    let name = |path: &str| path.to_lowercase().rsplit('/').next().and_then(|last| last.strip_suffix(".md").map(str::to_string));
    let new = name(rel);
    files(&listed(root)).iter().any(|other| name(other).is_some_and(|other| Some(other) == new))
}

/// Puts `body` at `target`, by way of a temporary dot-file beside it, which
/// the mesh never lists, so nothing ever reads half a note (§5.4). A new
/// note is linked into place, which fails if something got there first; a
/// note replaced keeps its permissions.
fn put_in_place(target: &Path, body: &[u8], create: bool) -> std::io::Result<()> {
    let folder = target.parent().expect("a note's path has a folder");
    fs::create_dir_all(folder)?;
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).expect("the system gives random bytes");
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let temporary = folder.join(format!(".{name}.{}.md-mesh", hex(&random)));
    let written = (|| {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
        file.write_all(body)?;
        file.sync_all()?;
        if create {
            fs::hard_link(&temporary, target)?;
            fs::remove_file(&temporary)
        } else {
            if let Ok(metadata) = fs::metadata(target) {
                fs::set_permissions(&temporary, metadata.permissions())?;
            }
            fs::rename(&temporary, target)
        }
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// `response` with the headers every answer carries: never pass a share link
/// on to another site, and never let a file in a mesh run as a page of the
/// node's.
fn secured(mut response: Response) -> Response {
    response.headers.push(("Referrer-Policy".into(), "no-referrer".into()));
    response.headers.push(("X-Content-Type-Options".into(), "nosniff".into()));
    response.headers.push(("Content-Security-Policy".into(), "default-src 'none'; sandbox".into()));
    response
}

fn not_written() -> Response {
    Response::error(500, "the note couldn't be written")
}

fn not_found() -> Response {
    Response::error(404, "not found")
}

fn unauthorized() -> Response {
    Response::error(401, "a token is needed").with("WWW-Authenticate", "Bearer")
}

/// The token in an `Authorization: Bearer` header.
fn bearer(request: &Request) -> Option<&str> {
    let (scheme, token) = request.header("Authorization")?.trim().split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// Whether an `If-None-Match` header names this version (RFC 9110).
fn unchanged(if_none_match: Option<&str>, etag: &str) -> bool {
    if_none_match.is_some_and(|tags| {
        tags.split(',').map(str::trim).any(|tag| tag == "*" || tag.trim_start_matches("W/") == etag)
    })
}

/// A file's media type, from its extension.
fn content_type(rel: &str) -> &'static str {
    let extension = rel.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).unwrap_or_default();
    match extension.as_str() {
        "md" => "text/markdown; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "json" | "canvas" => "application/json",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

/// A time as an HTTP date: `Sat, 12 Dec 2026 06:18:00 GMT` (RFC 9110).
pub fn http_date(time: SystemTime) -> String {
    const WEEKDAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let seconds = time.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // The civil date of a day count from 1970-01-01, which was a Thursday
    // (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let (era, day_of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{}, {day:02} {} {year} {:02}:{:02}:{:02} GMT",
        WEEKDAYS[(days % 7) as usize],
        MONTHS[(month - 1) as usize],
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// Decodes `%XX` sequences. `None` if the result isn't UTF-8.
fn decode(text: &str) -> Option<String> {
    let hex_digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex_digit(bytes[i + 1]), hex_digit(bytes[i + 2]))
        {
            out.push(high << 4 | low);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// A relative path, `/`-separated.
fn slashed(path: &Path) -> String {
    path.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

/// A token's SHA-256, as hex: all the node keeps of it.
fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_dates() {
        assert_eq!(http_date(UNIX_EPOCH), "Thu, 01 Jan 1970 00:00:00 GMT");
        let at = |seconds| http_date(UNIX_EPOCH + Duration::from_secs(seconds));
        assert_eq!(at(1_797_056_280), "Sat, 12 Dec 2026 06:18:00 GMT");
        assert_eq!(at(1_709_164_800), "Thu, 29 Feb 2024 00:00:00 GMT");
        assert_eq!(at(1_709_251_199), "Thu, 29 Feb 2024 23:59:59 GMT");
    }

    #[test]
    fn if_none_match() {
        assert!(unchanged(Some("\"a\""), "\"a\""));
        assert!(unchanged(Some("\"x\", W/\"a\""), "\"a\""));
        assert!(unchanged(Some("*"), "\"a\""));
        assert!(!unchanged(Some("\"b\""), "\"a\""));
        assert!(!unchanged(None, "\"a\""));
    }

    #[test]
    fn decoding_paths() {
        assert_eq!(decode("My%20Note.md").as_deref(), Some("My Note.md"));
        assert_eq!(decode("..%2Fx").as_deref(), Some("../x"));
        assert_eq!(decode("100%").as_deref(), Some("100%"));
        assert_eq!(decode("%FF"), None);
    }

    #[test]
    fn head_and_other_methods() {
        let mut node = Node::new();
        let mesh = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault");
        node.serve("vault", &mesh).unwrap();
        let issued = node.issue(Grant { mesh: "vault".into(), scope: Scope::Read, shared: None });
        let send = |method: &str| {
            let headers = vec![("Authorization".into(), format!("Bearer {}", issued.token))];
            node.handle(
                &Request { method: method.into(), target: "/m/vault/Ideas.md".into(), headers, ..Request::default() },
                SystemTime::now(),
            )
        };
        let head = send("HEAD");
        assert_eq!(head.status, 200);
        assert!(head.body.is_empty());
        let size = fs::metadata(mesh.join("Ideas.md")).unwrap().len().to_string();
        assert_eq!(head.header("Content-Length"), Some(size.as_str()));
        assert_eq!(head.header("ETag"), send("GET").header("ETag"));
        let post = send("POST");
        assert_eq!(post.status, 405);
        assert_eq!(post.header("Allow"), Some("GET, HEAD, PUT"));
        assert_eq!(post.header("Referrer-Policy"), Some("no-referrer"));
        assert_eq!(send("PUT").status, 403, "a read token may not write");
    }

    #[test]
    fn view_addresses() {
        let base = "https://node.example/view/example/";
        // The spec's example (§4.9).
        let example = address(base, "Ideas.md", Some("Some idea"));
        assert_eq!(example, "https://node.example/view/example/Ideas.md#Some%20idea");
        assert_eq!(address(base, "My Notes/A (1).md", None), format!("{base}My%20Notes/A%20%281%29.md"));
        assert_eq!(address(base, "a/x/y.md", Some("A#Intro")), format!("{base}a/x/y.md#A%23Intro"));
        assert_eq!(address(base, "Home.md", Some("")), format!("{base}Home.md"));
    }

    #[test]
    fn addresses_are_full() {
        let mut node = Node::new();
        node.set_url("https://node.example/");
        node.serve("vault", Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault")).unwrap();
        let link = node.issue(Grant { mesh: "vault".into(), scope: Scope::Read, shared: Some(SystemTime::now()) });
        let target = format!("/s/{}/.well-known/md-mesh", link.token);
        let found = node.handle(&Request { method: "GET".into(), target, ..Request::default() }, SystemTime::now());
        let found: serde_json::Value = serde_json::from_slice(&found.body).unwrap();
        // The final `/` set comes off, and a share link's prefix goes in.
        assert_eq!(found["meshes"][0]["base"], format!("https://node.example/s/{}/m/vault/", link.token));
    }

    #[test]
    fn view_names_and_labels() {
        assert_eq!(escape(r"a [b] \c"), r"a \[b\] \\c");
        assert_eq!(without_md("Projects/Plan.md"), "Projects/Plan");
        assert_eq!(without_md("Notes.MD"), "Notes");
        assert_eq!(without_md("attachments/pixel.png"), "attachments/pixel.png");
        assert!(is_file_url("FILE:///etc/hostname"));
        assert!(!is_file_url("https://example.com"));
    }

    #[test]
    fn tokens_keep_only_hashes() {
        let mut tokens = Tokens::default();
        let reader = tokens.issue(Grant { mesh: "vault".into(), scope: Scope::Read, shared: None });
        let at = UNIX_EPOCH + Duration::from_secs(1_797_056_280);
        let link = tokens.issue(Grant { mesh: "vault".into(), scope: Scope::Read, shared: Some(at) });
        assert!(tokens.revoke(&link.id));
        assert!(!tokens.revoke("not-an-id"));
        let json = tokens.to_json();
        assert!(!json.contains(&reader.token) && !json.contains(&link.token));
        let again = Tokens::from_json(&json).unwrap();
        let kept: Vec<_> = again.iter().map(|held| (held.id.as_str(), held.shared, held.revoked)).collect();
        assert_eq!(kept, [(reader.id.as_str(), None, false), (link.id.as_str(), Some(1_797_056_280), true)]);
        assert!(again.find(&reader.token).is_some());
        // An id that isn't its hash's start.
        assert!(Tokens::from_json(&json.replacen(&reader.id, "000000000000", 1)).is_err());
    }

    #[test]
    fn tokens_written_before_draft_3_still_load() {
        let mut tokens = Tokens::default();
        let reader = tokens.issue(Grant { mesh: "demo".into(), scope: Scope::Read, shared: None });
        let json = tokens.to_json();
        assert!(json.contains("\"mesh\": \"demo\"") || json.contains("\"mesh\":\"demo\""), "{json}");
        let old = json.replace("\"mesh\"", "\"vault\"");
        let again = Tokens::from_json(&old).unwrap();
        assert_eq!(again.find(&reader.token).map(|held| held.mesh.as_str()), Some("demo"));
    }

    #[test]
    fn the_request_limit() {
        let mut node = Node::new();
        node.serve("vault", Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault")).unwrap();
        node.limit(2, 1);
        let token = node.issue(Grant { mesh: "vault".into(), scope: Scope::Read, shared: None }).token;
        // 06:18:00, the start of a minute.
        let minute = UNIX_EPOCH + Duration::from_secs(1_797_056_280);
        let send = |token: Option<&str>, at: SystemTime| {
            let headers = token.map(|token| ("Authorization".to_string(), format!("Bearer {token}"))).into_iter();
            let request = Request {
                method: "GET".into(),
                target: "/.well-known/md-mesh".into(),
                headers: headers.collect(),
                peer: Some("192.0.2.7".into()),
                ..Request::default()
            };
            node.handle(&request, at)
        };
        assert_eq!(send(Some(&token), minute).status, 200);
        assert_eq!(send(Some(&token), minute).status, 200);
        let over = send(Some(&token), minute + Duration::from_secs(15));
        assert_eq!((over.status, over.header("Retry-After")), (429, Some("45")));
        // Without a valid token, the address counts.
        assert_eq!(send(None, minute).status, 401);
        assert_eq!(send(Some("not-issued"), minute).status, 429);
        // The next minute starts afresh.
        assert_eq!(send(Some(&token), minute + Duration::from_secs(60)).status, 200);
    }

    #[test]
    fn log_lines_hold_no_token() {
        let token = "a".repeat(64);
        let id = &hash(&token)[..12];
        let request = |target: &str, headers: Vec<(String, String)>| Request {
            method: "GET".into(),
            target: target.into(),
            headers,
            peer: Some("192.0.2.7".into()),
            ..Request::default()
        };
        let shared = request(&format!("/s/{token}/view/vault/Home.md?token={token}"), vec![]);
        assert_eq!(log_line(&shared, 200), format!("GET /s/…/view/vault/Home.md 200 token={id} from=192.0.2.7"));
        let sent = request("/m/vault/Ideas.md", vec![("Authorization".into(), format!("Bearer {token}"))]);
        assert_eq!(log_line(&sent, 404), format!("GET /m/vault/Ideas.md 404 token={id} from=192.0.2.7"));
        assert_eq!(log_line(&request("/x\nforged", vec![]), 404), "GET /x?forged 404 token=- from=192.0.2.7");
    }

    #[test]
    fn bearer_tokens() {
        let with =
            |value: &str| Request { headers: vec![("authorization".into(), value.into())], ..Request::default() };
        assert_eq!(bearer(&with("Bearer abc")), Some("abc"));
        assert_eq!(bearer(&with("bearer  abc ")), Some("abc"));
        assert_eq!(bearer(&with("Basic abc")), None);
        assert_eq!(bearer(&Request::default()), None);
    }
}
