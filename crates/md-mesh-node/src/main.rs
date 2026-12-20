//! `md-mesh-node`: serves meshes over HTTP (spec §4 and §5), behind a web server
//! that gives it HTTPS, and issues and revokes its tokens. Its settings are
//! in `node.toml`; `node.example.toml` explains them.

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::net::SocketAddr;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::{ConnectInfo, State};
use md_mesh_node::{Grant, Node, Request, Response, SHARE_LIFE, Scope, Tokens, http_date, index_path, view_path};
use serde::Deserialize;

const USAGE: &str = "md-mesh-node serves meshes over HTTP (md-mesh spec §4 and §5).

Usage:
  md-mesh-node serve           Run the node.
  md-mesh-node token <mesh>    Issue a token that reads <mesh>.
  md-mesh-node token <mesh> --write
                               Issue a token that reads and writes <mesh>.
  md-mesh-node share <mesh>    Issue a share link to <mesh>, lasting a day.
  md-mesh-node revoke <id>     Revoke a token or a share link.
  md-mesh-node tokens          List the tokens issued, without the tokens.

Each reads its settings from node.toml, or from the file after --config.";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("md-mesh-node: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: Vec<String>) -> Result<(), String> {
    let config = match args.iter().position(|arg| arg == "--config") {
        Some(at) if at + 1 < args.len() => {
            let config = args.remove(at + 1);
            args.remove(at);
            PathBuf::from(config)
        }
        Some(_) => return Err("--config needs a file".into()),
        None => PathBuf::from("node.toml"),
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["serve"] => serve(&Settings::load(&config)?),
        ["token", mesh] => issue(&Settings::load(&config)?, mesh, Scope::Read, false),
        ["token", mesh, "--write"] => issue(&Settings::load(&config)?, mesh, Scope::Write, false),
        ["share", mesh] => issue(&Settings::load(&config)?, mesh, Scope::Read, true),
        ["revoke", id] => revoke(&Settings::load(&config)?, id),
        ["tokens"] => list(&Settings::load(&config)?),
        [] | ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(format!("not a command: {}\n\n{USAGE}", args.join(" "))),
    }
}

/// The settings in `node.toml`. Relative paths are from its folder.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    /// Where the node listens: only on this machine, since it speaks plain
    /// HTTP, and the web server in front of it gives it HTTPS.
    listen: SocketAddr,
    /// The node's name, as discovery gives it.
    name: String,
    /// Where the node is reached from outside, such as
    /// `https://mesh.example`: every address it gives starts with it (spec
    /// §4.11), the links `share` prints too. Without it, where it listens.
    url: Option<String>,
    /// The tokens issued, kept as hashes.
    tokens: PathBuf,
    /// Each mesh's name and folder.
    meshes: BTreeMap<String, PathBuf>,
    /// The meshes anyone may read, with no token (spec §4.12).
    public: Vec<String>,
    limits: Limits,
}

/// Requests a minute: per token, and per address without a valid token.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Limits {
    per_token: u32,
    per_address: u32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            listen: SocketAddr::from(([127, 0, 0, 1], 8740)),
            name: "md-mesh-node".into(),
            url: None,
            tokens: "tokens.json".into(),
            meshes: BTreeMap::new(),
            public: Vec::new(),
            limits: Limits::default(),
        }
    }
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { per_token: 300, per_address: 60 }
    }
}

impl Settings {
    fn load(path: &Path) -> Result<Settings, String> {
        let text = fs::read_to_string(path).map_err(|err| format!("reading {}: {err}", path.display()))?;
        let mut settings: Settings = toml::from_str(&text).map_err(|err| format!("{}: {err}", path.display()))?;
        if !settings.listen.ip().is_loopback() {
            return Err(format!(
                "{}: listen on this machine only, such as 127.0.0.1:8740. The node speaks plain HTTP; the web \
                 server in front of it gives it HTTPS.",
                path.display()
            ));
        }
        if let Some(url) = &settings.url
            && !url.starts_with("https://")
            && !url.starts_with("http://")
        {
            return Err(format!(
                "{}: url is where clients reach the node, such as https://mesh.example: it starts with https:// \
                 or http://",
                path.display()
            ));
        }
        let folder = path.parent().unwrap_or(Path::new(""));
        settings.tokens = folder.join(&settings.tokens);
        for root in settings.meshes.values_mut() {
            *root = folder.join(&*root);
        }
        Ok(settings)
    }

    /// Where the node is reached, without a final `/`: as set, or else
    /// where it listens.
    fn url(&self, listening: SocketAddr) -> String {
        let url = self.url.clone().unwrap_or_else(|| format!("http://{listening}"));
        url.trim_end_matches('/').to_string()
    }
}

/// Issues a token, or a share link, for `mesh`, and shows it once. A share
/// link only ever reads (spec §4.10).
fn issue(settings: &Settings, mesh: &str, scope: Scope, share: bool) -> Result<(), String> {
    if !settings.meshes.contains_key(mesh) {
        return Err(format!("the settings name no mesh {mesh}"));
    }
    let mut tokens = load_tokens(&settings.tokens)?;
    let now = SystemTime::now();
    let issued = tokens.issue(Grant { mesh: mesh.into(), scope, shared: share.then_some(now) });
    save_tokens(&settings.tokens, &tokens)?;
    if share {
        let link = format!("{}/s/{}", settings.url(settings.listen), issued.token);
        println!("Share link {} reads {mesh} until {}.", issued.id, http_date(now + SHARE_LIFE));
        println!("Anyone holding it can read the mesh. It is shown only now:");
        println!("  the view:  {link}{}", view_path(mesh));
        println!("  the index: {link}{}", index_path(mesh));
    } else {
        let does = if scope == Scope::Write { "reads and writes" } else { "reads" };
        println!(
            "Token {} {does} {mesh}. Send it as `Authorization: Bearer <token>`. It is shown only now:",
            issued.id
        );
        println!("{}", issued.token);
    }
    Ok(())
}

fn revoke(settings: &Settings, id: &str) -> Result<(), String> {
    let mut tokens = load_tokens(&settings.tokens)?;
    if !tokens.revoke(id) {
        return Err(format!("no token has the id {id}"));
    }
    save_tokens(&settings.tokens, &tokens)?;
    println!("Revoked {id}. The node refuses it from its next request.");
    Ok(())
}

/// Lists the tokens issued, by id: never the tokens themselves.
fn list(settings: &Settings) -> Result<(), String> {
    let tokens = load_tokens(&settings.tokens)?;
    let now = SystemTime::now();
    for held in tokens.iter() {
        let kind = match held.shared {
            Some(issued) => {
                let until = UNIX_EPOCH + Duration::from_secs(issued) + SHARE_LIFE;
                let ended = if until <= now { ", ended" } else { "" };
                format!("share link until {}{ended}", http_date(until))
            }
            None if held.scope == Scope::Write => "token, writes".into(),
            None => "token".into(),
        };
        let revoked = if held.revoked { ", revoked" } else { "" };
        println!("{}  {}  {kind}{revoked}", held.id, held.mesh);
    }
    if tokens.iter().next().is_none() {
        println!("No tokens issued yet.");
    }
    Ok(())
}

/// The tokens in `path`, or none if there's no such file yet.
fn load_tokens(path: &Path) -> Result<Tokens, String> {
    match fs::read_to_string(path) {
        Ok(json) => Tokens::from_json(&json).map_err(|err| format!("{}: {err}", path.display())),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(Tokens::default()),
        Err(err) => Err(format!("reading {}: {err}", path.display())),
    }
}

/// Saves the tokens to `path`, readable by its owner only. They're written
/// beside it and then moved over it, so the node never reads half a file.
fn save_tokens(path: &Path, tokens: &Tokens) -> Result<(), String> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".new");
    let new = path.with_file_name(name);
    let failed = |err: std::io::Error| format!("writing {}: {err}", path.display());
    let _ = fs::remove_file(&new);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new).map_err(failed)?;
    file.write_all(tokens.to_json().as_bytes()).and_then(|()| file.sync_all()).map_err(failed)?;
    fs::rename(&new, path).map_err(failed)
}

/// What every request shares: the node, and where its tokens are kept.
struct Shared {
    node: RwLock<Node>,
    tokens: PathBuf,
    /// `tokens.json` as last read, so it's taken in again only when it
    /// changes.
    read: Mutex<Option<Vec<u8>>>,
}

impl Shared {
    /// Takes in `tokens.json` again if it has changed, so a token issued or
    /// revoked by a command counts from the next request. A file that can't
    /// be read or understood leaves the tokens as they were.
    fn refresh(&self) {
        let bytes = match fs::read(&self.tokens) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == ErrorKind::NotFound => Vec::new(),
            Err(err) => {
                eprintln!("reading {}: {err}; the tokens stay as they were", self.tokens.display());
                return;
            }
        };
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        if read.as_deref() == Some(bytes.as_slice()) {
            return;
        }
        let tokens = match std::str::from_utf8(&bytes) {
            Ok("") => Ok(Tokens::default()),
            Ok(json) => Tokens::from_json(json),
            Err(err) => Err(err.to_string()),
        };
        match tokens {
            Ok(tokens) => self.node.write().unwrap_or_else(PoisonError::into_inner).set_tokens(tokens),
            Err(err) => eprintln!("{}: {err}; the tokens stay as they were", self.tokens.display()),
        }
        *read = Some(bytes);
    }
}

/// Runs the node until it's stopped.
fn serve(settings: &Settings) -> Result<(), String> {
    let mut node = Node::new();
    node.set_name(&settings.name);
    node.limit(settings.limits.per_token, settings.limits.per_address);
    for (name, root) in &settings.meshes {
        if !root.is_dir() {
            return Err(format!("mesh {name}: no folder at {}", root.display()));
        }
        node.serve(name, root)?;
    }
    for name in &settings.public {
        node.set_public(name).map_err(|_| format!("public names {name}, which isn't in [meshes]"))?;
    }
    let shared = Arc::new(Shared { node: RwLock::new(node), tokens: settings.tokens.clone(), read: Mutex::default() });
    let app = axum::Router::new().fallback(answer).with_state(Arc::clone(&shared));
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(|err| err.to_string())?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(settings.listen)
            .await
            .map_err(|err| format!("listening on {}: {err}", settings.listen))?;
        let address = listener.local_addr().map_err(|err| err.to_string())?;
        // Every address the node gives starts with where it's reached (spec
        // §4.11), set before it takes a request.
        let url = settings.url(address);
        shared.node.write().unwrap_or_else(PoisonError::into_inner).set_url(&url);
        let meshes: Vec<String> = settings
            .meshes
            .keys()
            .map(|name| if settings.public.contains(name) { format!("{name} (public)") } else { name.clone() })
            .collect();
        println!(
            "md-mesh-node {} listening on {address}, reached at {url}, serving {}",
            env!("CARGO_PKG_VERSION"),
            meshes.join(", ")
        );
        let service = app.into_make_service_with_connect_info::<SocketAddr>();
        axum::serve(listener, service).await.map_err(|err| err.to_string())
    })
}

/// Hands a request to the node as it arrived, its path untouched, and logs
/// it. A body larger than a note may be is refused before it's all read.
async fn answer(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    request: axum::extract::Request,
) -> axum::response::Response {
    let (parts, body) = request.into_parts();
    let headers: Vec<(String, String)> = parts
        .headers
        .iter()
        .filter_map(|(name, value)| Some((name.as_str().to_string(), value.to_str().ok()?.to_string())))
        .collect();
    let mut request = Request {
        method: parts.method.as_str().to_string(),
        target: parts.uri.path_and_query().map_or("/", |target| target.as_str()).to_string(),
        peer: Some(client(from, &headers)),
        headers,
        body: Vec::new(),
    };
    match axum::body::to_bytes(body, md_mesh_node::MAX_NOTE).await {
        Ok(body) => request.body = body.to_vec(),
        Err(_) => {
            println!("{}", md_mesh_node::log_line(&request, 413));
            return into_http(Response::too_large());
        }
    }
    let handled = tokio::task::spawn_blocking(move || {
        shared.refresh();
        let response = shared.node.read().unwrap_or_else(PoisonError::into_inner).handle(&request, SystemTime::now());
        println!("{}", md_mesh_node::log_line(&request, response.status));
        response
    });
    into_http(handled.await.unwrap_or_else(|_| Response { status: 500, ..Response::default() }))
}

/// The client's address. Behind the web server, every connection comes from
/// this machine, and the web server adds the client's address last to
/// `X-Forwarded-For`; anything before it, the client wrote itself.
fn client(from: SocketAddr, headers: &[(String, String)]) -> String {
    let forwarded = headers.iter().rev().find(|(name, _)| name.eq_ignore_ascii_case("x-forwarded-for"));
    match forwarded.and_then(|(_, value)| value.rsplit(',').next()).map(str::trim) {
        Some(address) if from.ip().is_loopback() && !address.is_empty() => address.to_string(),
        _ => from.ip().to_string(),
    }
}

fn into_http(response: Response) -> axum::response::Response {
    let mut http = axum::response::Response::new(axum::body::Body::from(response.body));
    *http.status_mut() =
        axum::http::StatusCode::from_u16(response.status).unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
    for (name, value) in response.headers {
        if let (Ok(name), Ok(value)) =
            (axum::http::HeaderName::try_from(name), axum::http::HeaderValue::try_from(value))
        {
            http.headers_mut().append(name, value);
        }
    }
    http
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_settings_are_sound() {
        let settings: Settings = toml::from_str(include_str!("../node.example.toml")).unwrap();
        assert_eq!(settings.meshes.len(), 1);
        assert!(settings.public.is_empty(), "the example serves nothing openly");
        assert!(settings.listen.ip().is_loopback());
    }

    #[test]
    fn the_client_is_the_last_forwarded_address_only_behind_a_local_proxy() {
        let headers = [("X-Forwarded-For".to_string(), "198.51.100.1, 192.0.2.7".to_string())];
        assert_eq!(client(SocketAddr::from(([127, 0, 0, 1], 5000)), &headers), "192.0.2.7");
        assert_eq!(client(SocketAddr::from(([203, 0, 113, 9], 5000)), &headers), "203.0.113.9");
        assert_eq!(client(SocketAddr::from(([127, 0, 0, 1], 5000)), &[]), "127.0.0.1");
    }
}
