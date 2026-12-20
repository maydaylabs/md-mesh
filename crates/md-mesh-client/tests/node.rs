//! The client against `md-mesh-node`: in this process, through a transport
//! that hands each request to `Node::handle`, and once over a real socket.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

use md_mesh_client::{Answer, Client, Error, Found, SPEC_VERSION, Target, Transport};
use md_mesh_node::{Grant, Node, Request, Scope};

/// Where the node in this process is reached.
const URL: &str = "https://node.example";

/// A request the transport passed on: where to, with which headers, and the
/// status it got.
#[derive(Debug, Clone)]
struct Sent {
    target: String,
    authorization: bool,
    if_none_match: bool,
    status: u16,
}

/// A node in this process, at [`URL`]. Each request goes straight to it, at
/// the same moment, so a minute never ends among them, and is written down.
struct InProcess {
    node: Arc<Node>,
    now: SystemTime,
    sent: Arc<Mutex<Vec<Sent>>>,
}

impl Transport for InProcess {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Answer, String> {
        let target = url.strip_prefix(URL).ok_or("an address at another node")?;
        let headers: Vec<(String, String)> = headers.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect();
        let has = |name: &str| headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
        let (authorization, if_none_match) = (has("Authorization"), has("If-None-Match"));
        let request = Request { method: "GET".into(), target: target.into(), headers, ..Request::default() };
        let response = self.node.handle(&request, self.now);
        let status = response.status;
        self.sent.lock().unwrap().push(Sent { target: target.into(), authorization, if_none_match, status });
        Ok(Answer { status, headers: response.headers, body: response.body })
    }
}

/// A node at [`URL`] serving each of `meshes`, by name and folder.
fn node(meshes: &[(&str, PathBuf)]) -> Node {
    let mut node = Node::new();
    node.set_url(URL);
    for (name, folder) in meshes {
        node.serve(name, folder).unwrap();
    }
    node
}

fn token(node: &mut Node, mesh: &str) -> String {
    node.issue(Grant { mesh: mesh.into(), scope: Scope::Read, shared: None }).token
}

fn share_link(node: &mut Node, mesh: &str, issued: SystemTime) -> String {
    node.issue(Grant { mesh: mesh.into(), scope: Scope::Read, shared: Some(issued) }).token
}

/// A client of `node`, from `address`, and what it sends.
fn connect(node: &Arc<Node>, address: &str, token: Option<&str>) -> (Client, Arc<Mutex<Vec<Sent>>>) {
    let sent = Arc::new(Mutex::default());
    let transport = InProcess { node: Arc::clone(node), now: SystemTime::now(), sent: Arc::clone(&sent) };
    (Client::with_transport(transport, address, token).unwrap(), sent)
}

fn last(sent: &Mutex<Vec<Sent>>) -> Sent {
    sent.lock().unwrap().last().cloned().expect("a request was sent")
}

fn fixtures(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(path).canonicalize().unwrap()
}

#[test]
fn reads_through_a_share_link() {
    let mut node = node(&[("vault", fixtures("vault"))]);
    let link = share_link(&mut node, "vault", SystemTime::now());
    let node = Arc::new(node);
    let (client, sent) = connect(&node, &format!("{URL}/s/{link}/view/vault/"), None);

    let found = client.discover().unwrap();
    assert_eq!(found.md_mesh, SPEC_VERSION);
    assert_eq!(found.meshes.len(), 1);
    assert_eq!(found.meshes[0].base, format!("{URL}/s/{link}/m/vault/"));
    let mesh = client.open("vault").unwrap();
    assert_eq!(*client.read(&mesh, "Ideas.md").unwrap(), *fs::read(fixtures("vault/Ideas.md")).unwrap());
    // The token is in each address, and never in a header.
    let sent = sent.lock().unwrap();
    assert!(sent.iter().all(|sent| !sent.authorization && sent.target.starts_with(&format!("/s/{link}/"))), "{sent:?}");
}

#[test]
fn reads_a_public_mesh_with_no_token() {
    let mut node = node(&[("vault", fixtures("vault")), ("plain", fixtures("plain"))]);
    node.set_public("plain").unwrap();
    let node = Arc::new(node);
    let (client, sent) = connect(&node, URL, None);

    let found = client.discover().unwrap();
    let names: Vec<&str> = found.meshes.iter().map(|served| served.name.as_str()).collect();
    assert_eq!(names, ["plain"], "only the public mesh, to a client with no token");
    let mesh = client.open("plain").unwrap();
    assert_eq!(*client.read(&mesh, "Other.md").unwrap(), *fs::read(fixtures("plain/Other.md")).unwrap());
    assert!(client.open("vault").is_err(), "a mesh that isn't public stays closed");
    assert!(sent.lock().unwrap().iter().all(|sent| !sent.authorization));
}

#[test]
fn reads_every_file_with_a_token() {
    let mut node = node(&[("vault", fixtures("vault"))]);
    let token = token(&mut node, "vault");
    let node = Arc::new(node);
    let (client, sent) = connect(&node, &format!("{URL}/"), Some(&token));

    let mesh = client.open("vault").unwrap();
    let paths: Vec<&str> = mesh.files().iter().map(|entry| entry.path.as_str()).collect();
    assert!(paths.contains(&"Home.md") && paths.contains(&"attachments/pixel.png"), "{paths:?}");
    for entry in mesh.files() {
        let body = client.read(&mesh, &entry.path).unwrap();
        assert_eq!(*body, *fs::read(fixtures("vault").join(&entry.path)).unwrap(), "{}", entry.path);
        assert_eq!(body.len() as u64, entry.content_length, "{}", entry.path);
    }
    assert!(sent.lock().unwrap().iter().all(|sent| sent.authorization));
}

#[test]
fn an_unchanged_file_costs_a_304() {
    let mut node = node(&[("vault", fixtures("vault"))]);
    let token = token(&mut node, "vault");
    let node = Arc::new(node);
    let (client, sent) = connect(&node, URL, Some(&token));

    let mut mesh = client.open("vault").unwrap();
    let first = client.read(&mesh, "Ideas.md").unwrap();
    assert!(!last(&sent).if_none_match);
    let again = client.read(&mesh, "Ideas.md").unwrap();
    assert_eq!(first, again);
    assert!(last(&sent).if_none_match && last(&sent).status == 304, "{:?}", last(&sent));
    // The index too: nothing has changed.
    assert!(!client.refresh(&mut mesh).unwrap());
    assert_eq!(last(&sent).status, 304);
}

#[test]
fn a_change_shows_in_the_index() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("md-mesh-client-change");
    let _ = fs::remove_dir_all(&folder);
    copy(&fixtures("vault"), &folder);
    let mut node = node(&[("vault", folder.clone())]);
    let token = token(&mut node, "vault");
    let node = Arc::new(node);
    let (client, _) = connect(&node, URL, Some(&token));

    let mut mesh = client.open("vault").unwrap();
    let before = mesh.entry("Ideas.md").unwrap().etag.clone();
    assert_ne!(client.read_text(&mesh, "Ideas.md").unwrap(), "Changed.\n");
    fs::write(folder.join("Ideas.md"), "Changed.\n").unwrap();
    fs::write(folder.join("New.md"), "[[Ideas]]\n").unwrap();
    assert!(client.refresh(&mut mesh).unwrap());
    assert_ne!(mesh.entry("Ideas.md").unwrap().etag, before);
    assert_eq!(client.read_text(&mesh, "Ideas.md").unwrap(), "Changed.\n");
    // A link to the new note resolves at once.
    let link = &md_mesh_core::links::find("[[New]]")[0];
    let url = format!("{URL}/m/vault/New.md");
    assert_eq!(mesh.resolve(link, "Home.md"), Target::Note(Found { path: "New.md".into(), url }));
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn errors() {
    let mut node = node(&[("vault", fixtures("vault")), ("mesh", fixtures("mesh"))]);
    let token = token(&mut node, "vault");
    let ended = share_link(&mut node, "vault", SystemTime::now() - Duration::from_secs(25 * 60 * 60));
    node.limit(6, 6);
    let node = Arc::new(node);

    let (client, _) = connect(&node, URL, Some(&"0".repeat(64)));
    assert_eq!(client.discover().unwrap_err(), Error::Unauthorized);
    let (client, _) = connect(&node, &format!("{URL}/s/{ended}/view/vault/"), None);
    assert_eq!(client.open("vault").unwrap_err(), Error::Unauthorized);

    let (client, sent) = connect(&node, URL, Some(&token));
    // Another mesh isn't there, to this token, and nor is a file the index
    // doesn't list, which isn't asked for.
    assert_eq!(client.open("mesh").unwrap_err(), Error::NotFound("mesh mesh".into()));
    let mesh = client.open("vault").unwrap();
    let asked = sent.lock().unwrap().len();
    assert_eq!(client.read(&mesh, "Nowhere.md").unwrap_err(), Error::NotFound("vault/Nowhere.md".into()));
    assert_eq!(sent.lock().unwrap().len(), asked);
    // Three requests so far; the seventh is one too many.
    for _ in 0..3 {
        client.discover().unwrap();
    }
    assert!(matches!(client.discover().unwrap_err(), Error::TooManyRequests(Some(_))));
}

/// The client resolves every link in every note from the index, as the node's
/// view resolves it on the node's own disk (spec §4.3, §4.9).
#[test]
fn resolves_as_the_view_does() {
    let names = ["vault", "mesh", "escape"];
    let mut node = node(&names.map(|name| (name, fixtures(name))));
    let tokens = names.map(|name| token(&mut node, name));
    let node = Arc::new(node);
    let mut kinds = Vec::new();

    for (name, token) in names.iter().zip(&tokens) {
        let (client, _) = connect(&node, URL, Some(token));
        let mesh = client.open(name).unwrap();
        let notes: Vec<String> = mesh.mesh().notes().filter_map(|note| mesh.relative(&note)).collect();
        for note in notes {
            let text = client.read_text(&mesh, &note).unwrap();
            let target = format!("{}{}", mesh.served().view.strip_prefix(URL).unwrap(), encode_path(&note));
            let headers = vec![("Authorization".to_string(), format!("Bearer {token}"))];
            let view = node.handle(&Request { method: "GET".into(), target, headers, ..Request::default() }, SystemTime::now());
            assert_eq!(view.status, 200, "{name}/{note}");
            let page = rewritten(&mesh, &note, &text, &mut kinds);
            assert_eq!(page, String::from_utf8(view.body).unwrap(), "{name}/{note}");
        }
    }
    // Every kind of target came up.
    for kind in ["note", "file", "ambiguous", "unresolved", "dead", "external"] {
        assert!(kinds.contains(&kind), "no {kind} link in the fixtures: {kinds:?}");
    }
}

/// The note `text`, at `path`, with each link replaced as the view replaces
/// it (§4.9), from where the client resolves it to.
fn rewritten(mesh: &md_mesh_client::RemoteMesh, path: &str, text: &str, kinds: &mut Vec<&str>) -> String {
    let served = mesh.served();
    let view = |found: &Found, heading: Option<&str>| {
        let fragment = heading.filter(|heading| !heading.is_empty()).map(|heading| format!("#{}", encode(heading)));
        format!("{}{}", found.url.replacen(&served.base, &served.view, 1), fragment.unwrap_or_default())
    };
    let (_, body) = md_mesh_core::frontmatter::split(text);
    let offset = text.len() - body.len();
    let (mut page, mut done) = (String::new(), 0);
    for link in md_mesh_core::links::find(body) {
        let range = offset + link.range.start..offset + link.range.end;
        if range.start < done {
            continue;
        }
        page.push_str(&text[done..range.start]);
        let label = escape(&link.label);
        let heading = link.heading.as_deref();
        let (kind, replaced) = match mesh.resolve(&link, path) {
            Target::Note(found) => ("note", format!("[{label}]({})", view(&found, heading))),
            Target::File(found) => ("file", format!("[{label}]({})", view(&found, heading))),
            Target::Ambiguous(founds) => {
                let named: Vec<String> = founds
                    .iter()
                    .map(|found| {
                        format!(
                            "[{}]({})",
                            escape(found.path.strip_suffix(".md").unwrap_or(&found.path)),
                            view(found, heading)
                        )
                    })
                    .collect();
                ("ambiguous", format!("{label} (ambiguous: {})", named.join(", ")))
            }
            Target::Unresolved => ("unresolved", label),
            Target::Dead => ("dead", label),
            Target::External(_) => ("external", text[range.clone()].to_string()),
        };
        kinds.push(kind);
        page.push_str(&replaced);
        done = range.end;
    }
    page.push_str(&text[done..]);
    page
}

/// The client over HTTP, with ureq, against a node behind a small server on
/// this machine.
#[cfg(feature = "ureq")]
#[test]
fn over_a_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let mut node = Node::new();
    node.set_url(&url);
    node.serve("vault", fixtures("vault")).unwrap();
    let token = token(&mut node, "vault");
    let node = Arc::new(node);
    let served = Arc::clone(&node);
    thread::spawn(move || serve(&served, &listener));

    let client = Client::new(&url, Some(&token)).unwrap();
    let mesh = client.open("vault").unwrap();
    assert_eq!(mesh.entry("Ideas.md").unwrap().url, format!("{url}/m/vault/Ideas.md"));
    let ideas = fs::read(fixtures("vault/Ideas.md")).unwrap();
    assert_eq!(*client.read(&mesh, "Ideas.md").unwrap(), *ideas);
    // Again, from the cache, after a 304.
    assert_eq!(*client.read(&mesh, "Ideas.md").unwrap(), *ideas);
    let refused = Client::new(&url, Some(&"0".repeat(64))).unwrap();
    assert_eq!(refused.discover().unwrap_err(), Error::Unauthorized);
}

/// Answers each connection with one response from `node`, and closes it.
fn serve(node: &Node, listener: &TcpListener) {
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let mut parts = line.split_whitespace();
        let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
        let mut headers = Vec::new();
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).unwrap();
            match header.trim_end().split_once(':') {
                Some((name, value)) => headers.push((name.trim().to_string(), value.trim().to_string())),
                None => break,
            }
        }
        let response = node.handle(&Request { method, target, headers, ..Request::default() }, SystemTime::now());
        let mut head = format!("HTTP/1.1 {} Answer\r\nConnection: close\r\n", response.status);
        for (name, value) in response.headers.iter().filter(|(name, _)| !name.eq_ignore_ascii_case("content-length")) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if response.status != 304 {
            head.push_str(&format!("Content-Length: {}\r\n", response.body.len()));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(&response.body).unwrap();
    }
}

/// Copies the folder `from` to `to`, with everything in it.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy(&path, &to.join(entry.file_name()));
        } else {
            fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

/// A label with `\`, `[` and `]` escaped, as the view writes it.
fn escape(label: &str) -> String {
    label.chars().flat_map(|c| if matches!(c, '\\' | '[' | ']') { vec!['\\', c] } else { vec![c] }).collect()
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

fn encode_path(path: &str) -> String {
    path.split('/').map(encode).collect::<Vec<_>>().join("/")
}
