//! `md-mesh-client`: reads a mesh over HTTP (spec §4), as a program that
//! knows md-mesh does. It asks a node what it serves (§4.2), fetches a
//! mesh's index (§4.3) and each file it needs, sending back each ETag so an
//! unchanged file costs a `304` (§4.4, §4.5), and resolves links from the
//! index alone, with `md-mesh-core`'s Level 0 rules.
//!
//! A client starts from a node's address and a token, from a share link
//! (§4.10), or from a node's address alone, to read its public meshes
//! (§4.12). It asks only that node, so its token is never sent anywhere
//! else, and its errors never hold an address, since a share link's holds
//! its token.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use md_mesh_core::{Link, Resolved, Mesh};
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[cfg(feature = "ureq")]
mod http;
#[cfg(feature = "ureq")]
pub use http::Http;

/// The version of the spec this client follows, as discovery names it
/// (§4.2).
pub const SPEC_VERSION: &str = "draft 5";

/// How a client sends a request: [`Http`] over the network, or anything else
/// that answers one, such as a node in the same process.
pub trait Transport: Send + Sync {
    /// The answer to `GET url` with `headers`, whatever its status. `Err`
    /// only when no answer came, as when the node can't be reached.
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Answer, String>;
}

/// An answer to a request.
#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    /// A header's value, by its name in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// An address the client can't start from.
    Address(String),
    /// `401`: the token or share link isn't valid, or has ended (§4.6,
    /// §4.10).
    Unauthorized,
    /// `404`, or a path the index doesn't list: to this token, it isn't there
    /// (§4.6).
    NotFound(String),
    /// `429`: too many requests, and how many seconds to wait, if the node
    /// said (§4.6).
    TooManyRequests(Option<u64>),
    /// Any other status, for what was asked for.
    Status(u16, String),
    /// An answer that isn't what the spec says it is.
    Invalid(String),
    /// No answer came.
    Transport(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Address(why) => write!(f, "{why}"),
            Error::Unauthorized => write!(f, "the node refused the token or share link: it isn't valid, or has ended"),
            Error::NotFound(what) => write!(f, "{what}: not found"),
            Error::TooManyRequests(Some(seconds)) => write!(f, "too many requests: try again in {seconds} seconds"),
            Error::TooManyRequests(None) => write!(f, "too many requests"),
            Error::Status(status, what) => write!(f, "{what}: the node answered {status}"),
            Error::Invalid(why) => write!(f, "the node's answer isn't md-mesh's: {why}"),
            Error::Transport(why) => write!(f, "no answer from the node: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// What discovery says (§4.2): the node, and the meshes the token may read.
#[derive(Debug, Clone, Deserialize)]
pub struct Discovery {
    /// The version of the spec the node speaks.
    #[serde(rename = "md-mesh")]
    pub md_mesh: String,
    pub node: String,
    pub meshes: Vec<Served>,
}

/// Where a mesh is served, each address in full (§4.11).
#[derive(Debug, Clone, Deserialize)]
pub struct Served {
    pub name: String,
    pub base: String,
    pub index: String,
    pub view: String,
}

/// A file in a mesh's index (§4.3): its path, its full address, and the
/// headers a `GET` of it returns.
#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub path: String,
    pub url: String,
    #[serde(rename = "Content-Type")]
    pub content_type: String,
    #[serde(rename = "Content-Length")]
    pub content_length: u64,
    #[serde(rename = "Last-Modified")]
    pub last_modified: String,
    #[serde(rename = "ETag")]
    pub etag: String,
}

/// A mesh's index (§4.3).
#[derive(Deserialize)]
struct Index {
    files: Vec<Entry>,
}

/// A client of one node, with its token or share link, and every file it has
/// read, by address, with its ETag.
pub struct Client {
    transport: Box<dyn Transport>,
    /// Where every address the client asks for starts: a share link's, up to
    /// its token, or else the node's address.
    start: String,
    /// The token for the `Authorization` header. None with a share link,
    /// whose token is in its addresses.
    token: Option<String>,
    cache: Mutex<HashMap<String, Cached>>,
}

/// A file as the client last read it.
#[derive(Clone)]
struct Cached {
    etag: String,
    body: Arc<[u8]>,
}

impl fmt::Debug for Client {
    // Never the token, nor the start, which holds a share link's.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Client {
    /// A client of a node, over the network. `address` is the node's own,
    /// such as `https://mesh.example`, with `token`, or with none to read its
    /// public meshes (§4.12); or any address in a share link, such as its
    /// view, with no token (§4.10).
    #[cfg(feature = "ureq")]
    pub fn new(address: &str, token: Option<&str>) -> Result<Client, Error> {
        Client::with_transport(Http::new(), address, token)
    }

    /// As [`Client::new`], sending each request through `transport`.
    pub fn with_transport(
        transport: impl Transport + 'static,
        address: &str,
        token: Option<&str>,
    ) -> Result<Client, Error> {
        let start = start(address, token.is_some())?;
        Ok(Client { transport: Box::new(transport), start, token: token.map(str::to_string), cache: Mutex::default() })
    }

    /// What the node serves to this client (§4.2).
    pub fn discover(&self) -> Result<Discovery, Error> {
        let answer = self.fetch(&format!("{}/.well-known/md-mesh", self.start), None, "discovery")?;
        let discovery: Discovery = json(&answer.body, "discovery")?;
        // Another draft may give addresses this client can't follow, as draft
        // 1's were paths, not full addresses.
        let other = (discovery.md_mesh != SPEC_VERSION)
            .then(|| format!(" (the node speaks {}, and this client {SPEC_VERSION})", discovery.md_mesh));
        for served in &discovery.meshes {
            for address in [&served.base, &served.index, &served.view] {
                self.at_node(address, &format!("discovery, for {}", served.name)).map_err(|err| match err {
                    Error::Invalid(why) => Error::Invalid(format!("{why}{}", other.as_deref().unwrap_or(""))),
                    err => err,
                })?;
            }
        }
        Ok(discovery)
    }

    /// The mesh called `name`, with its index (§4.3).
    pub fn open(&self, name: &str) -> Result<RemoteMesh, Error> {
        let served = self.discover()?.meshes.into_iter().find(|served| served.name == name);
        let served = served.ok_or_else(|| Error::NotFound(format!("mesh {name}")))?;
        let root = Path::new("/").join(host(&served.base)).join(&served.name);
        let mut mesh = RemoteMesh {
            mesh: Mesh::from_files(root.clone(), Vec::new()),
            root,
            served,
            files: Vec::new(),
            by_path: HashMap::new(),
            etag: None,
        };
        self.refresh(&mut mesh)?;
        Ok(mesh)
    }

    /// Asks for the mesh's index again, and takes it in if it has changed,
    /// which costs one `304` if it hasn't (§4.5). Says whether it changed.
    pub fn refresh(&self, mesh: &mut RemoteMesh) -> Result<bool, Error> {
        let what = format!("the index of {}", mesh.name());
        let answer = self.fetch(&mesh.served.index, mesh.etag.as_deref(), &what)?;
        if answer.status == 304 {
            return Ok(false);
        }
        let index: Index = json(&answer.body, &what)?;
        for entry in &index.files {
            self.at_node(&entry.url, &format!("{what}, for {}", entry.path))?;
        }
        mesh.etag = answer.header("ETag").map(str::to_string);
        mesh.take(index.files);
        Ok(true)
    }

    /// The file at `path` in `mesh`, as stored (§4.4). A file read before is
    /// asked for with its ETag, and comes from the cache if unchanged.
    pub fn read(&self, mesh: &RemoteMesh, path: &str) -> Result<Arc<[u8]>, Error> {
        let entry = mesh.entry(path).ok_or_else(|| Error::NotFound(format!("{}/{path}", mesh.name())))?;
        let cached = self.cache.lock().unwrap_or_else(PoisonError::into_inner).get(&entry.url).cloned();
        let what = format!("{}/{path}", mesh.name());
        let answer = self.fetch(&entry.url, cached.as_ref().map(|cached| cached.etag.as_str()), &what)?;
        if let (304, Some(cached)) = (answer.status, cached) {
            return Ok(cached.body);
        }
        let etag = answer.header("ETag").map(str::to_string);
        let body: Arc<[u8]> = answer.body.into();
        if let Some(etag) = etag {
            let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            cache.insert(entry.url.clone(), Cached { etag, body: Arc::clone(&body) });
        }
        Ok(body)
    }

    /// As [`Client::read`], as text: a note, say.
    pub fn read_text(&self, mesh: &RemoteMesh, path: &str) -> Result<String, Error> {
        let body = self.read(mesh, path)?;
        String::from_utf8(body.to_vec()).map_err(|_| Error::Invalid(format!("{}/{path} isn't UTF-8", mesh.name())))
    }

    /// `GET url`, with the token if the client has one, and `If-None-Match`
    /// with `etag` if given. `what` names what's asked for, in errors.
    fn fetch(&self, url: &str, etag: Option<&str>, what: &str) -> Result<Answer, Error> {
        self.at_node(url, what)?;
        let bearer = self.token.as_ref().map(|token| format!("Bearer {token}"));
        let mut headers = Vec::new();
        if let Some(bearer) = &bearer {
            headers.push(("Authorization", bearer.as_str()));
        }
        if let Some(etag) = etag {
            headers.push(("If-None-Match", etag));
        }
        let answer = self.transport.get(url, &headers).map_err(|why| Error::Transport(redact(&why)))?;
        match answer.status {
            200 => Ok(answer),
            304 if etag.is_some() => Ok(answer),
            401 => Err(Error::Unauthorized),
            404 => Err(Error::NotFound(what.to_string())),
            429 => {
                Err(Error::TooManyRequests(answer.header("Retry-After").and_then(|after| after.trim().parse().ok())))
            }
            status => Err(Error::Status(status, what.to_string())),
        }
    }

    /// Fails unless `url` is at this client's node, and through its share
    /// link if it has one, so the token goes nowhere else.
    fn at_node(&self, url: &str, what: &str) -> Result<(), Error> {
        match url.strip_prefix(&self.start) {
            Some(rest) if rest.starts_with('/') => Ok(()),
            _ => Err(Error::Invalid(format!("{what}: an address that isn't at the node: {}", redact(url)))),
        }
    }
}

/// A mesh on a node, as its index lists it. Its links resolve from the index
/// alone, by `md-mesh-core`'s Level 0 rules, which never read a disk (§4.3).
#[derive(Debug)]
pub struct RemoteMesh {
    served: Served,
    /// Where `md-mesh-core` roots the mesh's paths: `/<host>/<mesh>`, a
    /// path no disk is asked about.
    root: PathBuf,
    files: Vec<Entry>,
    /// Each path's place in `files`.
    by_path: HashMap<String, usize>,
    mesh: Mesh,
    /// The index's ETag, to ask whether it has changed (§4.5).
    etag: Option<String>,
}

impl RemoteMesh {
    pub fn name(&self) -> &str {
        &self.served.name
    }

    /// Where the mesh is served.
    pub fn served(&self) -> &Served {
        &self.served
    }

    /// Every file in the index, in its order.
    pub fn files(&self) -> &[Entry] {
        &self.files
    }

    /// The index's entry for the file at `path`, mesh-relative.
    pub fn entry(&self, path: &str) -> Option<&Entry> {
        self.by_path.get(path).map(|&at| &self.files[at])
    }

    /// The mesh as `md-mesh-core` reads it, its paths under
    /// [`RemoteMesh::root`].
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A path from [`RemoteMesh::mesh`], mesh-relative and `/`-separated.
    pub fn relative(&self, path: &Path) -> Option<String> {
        let rel = path.strip_prefix(&self.root).ok()?;
        Some(rel.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
    }

    /// Where `link`, in the note at `from`, mesh-relative, goes, with the
    /// full address of each file it may mean.
    pub fn resolve(&self, link: &Link, from: &str) -> Target {
        let from = self.root.join(from);
        let found = |path: &Path| {
            let path = self.relative(path)?;
            let url = self.entry(&path)?.url.clone();
            Some(Found { path, url })
        };
        match self.mesh.resolve(link, &from) {
            Resolved::Note(path) => found(&path).map_or(Target::Unresolved, Target::Note),
            Resolved::File(path) => found(&path).map_or(Target::Unresolved, Target::File),
            Resolved::Ambiguous(candidates) => {
                Target::Ambiguous(candidates.iter().filter_map(|path| found(path)).collect())
            }
            Resolved::Unresolved => Target::Unresolved,
            // A path that leaves the mesh, or a `file:` URL, is dead over
            // HTTP (§4.8).
            Resolved::External if self.mesh.outside_path(link, &from).is_some() || is_file_url(&link.target) => {
                Target::Dead
            }
            Resolved::External => Target::External(link.target.clone()),
        }
    }

    /// Takes in the index's files.
    fn take(&mut self, files: Vec<Entry>) {
        self.by_path = files.iter().enumerate().map(|(at, entry)| (entry.path.clone(), at)).collect();
        self.mesh = Mesh::from_files(self.root.clone(), files.iter().map(|entry| entry.path.clone()));
        self.files = files;
    }
}

/// Where a link goes, over HTTP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Note(Found),
    /// An attachment.
    File(Found),
    /// More than one file has the name (§3.4): each of them, by lowercase
    /// path.
    Ambiguous(Vec<Found>),
    /// Nothing has the name.
    Unresolved,
    /// A path that leaves the mesh, or a `file:` URL: never opened over HTTP
    /// (§4.8). Shown as an unresolved link is.
    Dead,
    /// A URL, as written: the client's to open, if it holds a token for that
    /// node, or else the browser's (§4.7).
    External(String),
}

/// A file a link goes to: its path, mesh-relative, and its full address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: String,
    pub url: String,
}

/// Where a client's addresses start, without a final `/`: a share link's, up
/// to its token, or else the node's address, which needs a token.
fn start(address: &str, token: bool) -> Result<String, Error> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"));
    let rest = rest.ok_or_else(|| Error::Address("a node's address starts with https:// or http://".into()))?;
    let host = rest.find('/').unwrap_or(rest.len());
    if host == 0 {
        return Err(Error::Address("a node's address names its host".into()));
    }
    let path_start = address.len() - rest.len() + host;
    match address[path_start..].find("/s/") {
        Some(_) if token => Err(Error::Address("a share link carries its own token: give it no other".into())),
        Some(at) => {
            let link = path_start + at + 3;
            let length = address[link..].find(['/', '?', '#']).unwrap_or(address.len() - link);
            if length == 0 {
                return Err(Error::Address("a share link holds a token after /s/".into()));
            }
            Ok(address[..link + length].to_string())
        }
        // A node's own address: with a token, or with none to read its public
        // meshes (§4.12).
        None => Ok(address.trim_end_matches('/').to_string()),
    }
}

/// The host of a full address, with its port.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// Whether a link's target is a `file:` URL, which is dead over HTTP (§4.8).
fn is_file_url(target: &str) -> bool {
    target.get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:"))
}

/// `text` with every share link's token cut out, as the node's log does.
fn redact(text: &str) -> String {
    let mut redacted = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("/s/") {
        redacted.push_str(&rest[..at + 3]);
        rest = &rest[at + 3..];
        let token = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        if token > 0 {
            redacted.push('…');
        }
        rest = &rest[token..];
    }
    redacted.push_str(rest);
    redacted
}

fn json<T: DeserializeOwned>(body: &[u8], what: &str) -> Result<T, Error> {
    serde_json::from_slice(body).map_err(|err| Error::Invalid(format!("{what}: {}", redact(&err.to_string()))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts() {
        let token = "ab12".repeat(16);
        let share = |rest: &str| start(&format!("https://mesh.example/s/{token}{rest}"), false);
        let expected = format!("https://mesh.example/s/{token}");
        assert_eq!(share("/view/demo/").as_deref(), Ok(expected.as_str()));
        assert_eq!(share("/m/demo.index.json").as_deref(), Ok(expected.as_str()));
        assert_eq!(share("").as_deref(), Ok(expected.as_str()));
        assert_eq!(share("?x#y").as_deref(), Ok(expected.as_str()));
        assert_eq!(start("https://mesh.example/", true).as_deref(), Ok("https://mesh.example"));
        assert_eq!(start("http://127.0.0.1:8740", true).as_deref(), Ok("http://127.0.0.1:8740"));
        // A node with no token, for its public meshes.
        assert_eq!(start("https://mesh.example/", false).as_deref(), Ok("https://mesh.example"));
        // A share link with a token besides, and no address at all.
        assert!(matches!(start(&expected, true), Err(Error::Address(_))));
        assert!(matches!(start("https://mesh.example/s/", false), Err(Error::Address(_))));
        assert!(matches!(start("mesh.example", true), Err(Error::Address(_))));
        assert!(matches!(start("https:///x", true), Err(Error::Address(_))));
    }

    #[test]
    fn errors_hold_no_token() {
        let token = "ab12".repeat(16);
        assert_eq!(
            redact(&format!("at https://m.example/s/{token}/m/x.md: refused")),
            "at https://m.example/s/…/m/x.md: refused"
        );
        assert_eq!(redact("/s/ and /s/abc and /s/"), "/s/ and /s/… and /s/");
        let client = Client::with_transport(Refuses, &format!("https://m.example/s/{token}/view/x/"), None).unwrap();
        let err = client.discover().unwrap_err().to_string();
        assert!(!err.contains(&token), "{err}");
        // An address elsewhere is never asked for, so the token can't go
        // there.
        assert!(matches!(client.fetch("https://m.example.evil/s/x/", None, "x"), Err(Error::Invalid(_))));
        assert!(matches!(client.fetch("https://m.example/m/x/", None, "x"), Err(Error::Invalid(_))));
    }

    #[test]
    fn hosts() {
        assert_eq!(host("https://mesh.example/s/abc/m/demo/"), "mesh.example");
        assert_eq!(host("http://127.0.0.1:8740/m/demo/"), "127.0.0.1:8740");
    }

    #[test]
    fn the_spec_is_this_version() {
        let spec = include_str!("../../../docs/spec.md");
        assert_eq!(spec.lines().next(), Some(format!("# md-mesh: {SPEC_VERSION}").as_str()));
    }

    /// A transport with no node behind it, whose errors hold the address.
    struct Refuses;

    impl Transport for Refuses {
        fn get(&self, url: &str, _: &[(&str, &str)]) -> Result<Answer, String> {
            Err(format!("connecting to {url}: refused"))
        }
    }
}
