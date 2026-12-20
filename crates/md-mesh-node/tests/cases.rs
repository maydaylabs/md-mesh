//! Runs every case in `fixtures/cases-level-1.json` against a [`Node`] set up
//! as its `node` section says, and reports every failure, not just the first.
//! A case that panics fails on its own; the rest still run.
//!
//! As in `md-mesh-core`'s runner, a field or a section the runner doesn't
//! know fails, and so does a case whose `"spec"` isn't a numbered section of
//! the spec, or a `"version"` that isn't the one in the spec's title.

use std::collections::HashMap;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use md_mesh_node::{Grant, Node, Request, Response, Scope};
use serde_json::Value;

const SECTIONS: &[&str] = &["discovery", "index", "reading", "tokens", "view", "share", "public"];

const FIELDS: &[&str] = &[
    "spec",
    "request",
    "status",
    "headers",
    "has_headers",
    "body_is",
    "body",
    "starts_with",
    "contains",
    "excludes",
    "then_304",
    "speaks",
    "meshes",
    "full_addresses",
    "index_files",
    "why",
];

const REQUEST_FIELDS: &[&str] =
    &["discovery", "mesh", "index", "file", "view", "raw", "drop_slash", "token", "share", "query_token"];

/// The name the cases give a token the node never issued.
const NOT_ISSUED: &str = "not-issued";

/// The node under test, and the tokens it issued.
struct Setup {
    node: Node,
    /// The address the node is reached at, without a final `/`: every
    /// address it gives starts with it (spec §4.11).
    url: String,
    now: SystemTime,
    /// Each token and share link the cases name, by its name.
    tokens: HashMap<String, String>,
    /// A token for each mesh, for the runner's own discovery requests.
    runner: HashMap<String, String>,
}

/// Where discovery says a mesh is served: the path of each address, after
/// the node's url.
struct Paths {
    base: String,
    index: String,
    view: String,
}

#[test]
fn cases() {
    let cases: Value = serde_json::from_str(&read(&fixtures().join("cases-level-1.json"))).expect("the cases are JSON");
    let spec = read(&fixtures().join("../docs/spec.md"));
    let spec_sections = numbered_sections(&spec);
    let mut passed = 0;
    let mut failed = Vec::new();

    for key in cases.as_object().expect("the cases are an object").keys() {
        if !matches!(key.as_str(), "about" | "version" | "node") && !SECTIONS.contains(&key.as_str()) {
            failed.push(format!("{key}: a section the runner doesn't know"));
        }
    }
    let title = format!("# md-mesh: {}", cases["version"].as_str().unwrap_or("(no version)"));
    if spec.lines().next() != Some(title.as_str()) {
        failed.push(format!("version: the spec's title isn't {title:?}"));
    }

    let setup = set_up(&cases["node"]);
    // A case that panics is reported below; the default hook would also
    // print each panic as it happens.
    panic::set_hook(Box::new(|_| {}));
    for name in SECTIONS {
        for case in cases[name].as_array().into_iter().flatten() {
            let outcome = well_formed(case, &spec_sections).and_then(|()| {
                panic::catch_unwind(AssertUnwindSafe(|| check(&setup, case)))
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

/// The node the `node` section describes: its address, its meshes, those it
/// serves openly, and the tokens and share links it has issued, each so many
/// hours ago.
fn set_up(node: &Value) -> Setup {
    known("node", node, &["url", "meshes", "public", "tokens", "share_links"]);
    let now = SystemTime::now();
    let url = string(&node["url"]).trim_end_matches('/').to_string();
    let mut setup = Setup { node: Node::new(), url, now, tokens: HashMap::new(), runner: HashMap::new() };
    setup.node.set_url(&setup.url);
    for (name, folder) in entries(&node["meshes"]) {
        setup.node.serve(name, fixtures().join(string(folder))).expect("a mesh the node serves");
        let issued = setup.node.issue(Grant { mesh: name.clone(), scope: Scope::Read, shared: None });
        setup.runner.insert(name.clone(), issued.token);
    }
    for name in strings(&node["public"]) {
        setup.node.set_public(&name).expect("a public mesh the node serves");
    }
    for (name, token) in entries(&node["tokens"]) {
        known(name, token, &["mesh", "scope"]);
        assert_eq!(token["scope"], "read", "{name}: only read tokens so far");
        let issued = setup.node.issue(Grant { mesh: string(&token["mesh"]), scope: Scope::Read, shared: None });
        setup.tokens.insert(name.clone(), issued.token);
    }
    for (name, link) in entries(&node["share_links"]) {
        known(name, link, &["mesh", "age_hours", "revoked"]);
        let age = Duration::from_secs(link["age_hours"].as_u64().expect("age_hours is a number") * 3600);
        let grant = Grant { mesh: string(&link["mesh"]), scope: Scope::Read, shared: Some(now - age) };
        let issued = setup.node.issue(grant);
        if link["revoked"] == true {
            assert!(setup.node.revoke(&issued.id), "{name}: revoking a share link just issued");
        }
        setup.tokens.insert(name.clone(), issued.token);
    }
    setup
}

fn check(setup: &Setup, case: &Value) -> Result<(), String> {
    let request = request(setup, &case["request"])?;
    let response = setup.node.handle(&request, setup.now);

    let status = case["status"].as_u64().ok_or("the case gives no status")?;
    same("status", u64::from(response.status), status)?;
    for (name, value) in entries(&case["headers"]) {
        same(&format!("header {name}"), response.header(name), value.as_str())?;
    }
    for name in strings(&case["has_headers"]) {
        response.header(&name).ok_or(format!("no header {name}"))?;
    }
    if let Some(file) = case["body_is"].as_str()
        && response.body != fs::read(fixtures().join(file)).expect("the file the case names")
    {
        return Err(format!("the body isn't {file}"));
    }
    let text = String::from_utf8_lossy(&response.body);
    // In what the body should hold, `{share}` stands for the share token.
    let share = case["request"]["share"].as_str().map(|name| token(setup, name));
    let expected = |part: &str| share.as_ref().map_or_else(|| part.to_string(), |token| part.replace("{share}", token));
    if let Some(body) = case["body"].as_str().map(expected) {
        same("body", text.as_ref(), body.as_str())?;
    }
    if let Some(start) = case["starts_with"].as_str().map(expected)
        && !text.starts_with(&start)
    {
        return Err(format!("the body doesn't start with {start:?}: {text:?}"));
    }
    for part in strings(&case["contains"]).iter().map(|part| expected(part)) {
        if !text.contains(&part) {
            return Err(format!("the body lacks {part:?}: {text:?}"));
        }
    }
    for part in strings(&case["excludes"]).iter().map(|part| expected(part)) {
        if text.contains(&part) {
            return Err(format!("the body holds {part:?}: {text:?}"));
        }
    }
    if case["then_304"] == true {
        let etag = response.header("ETag").ok_or("no ETag to send back")?;
        let mut again = request.clone();
        again.headers.push(("If-None-Match".into(), etag.to_string()));
        same("status with If-None-Match", setup.node.handle(&again, setup.now).status, 304)?;
    }
    if let Some(version) = case["speaks"].as_str() {
        same("md-mesh", json(&response)?["md-mesh"].as_str(), Some(version))?;
    }
    if case.get("meshes").is_some() {
        let found = json(&response)?;
        let names: Vec<String> = found["meshes"].as_array().into_iter().flatten().map(|v| string(&v["name"])).collect();
        same("meshes", names, strings(&case["meshes"]))?;
    }
    if case["full_addresses"] == true {
        let start = match &share {
            Some(token) => format!("{}/s/{token}/", setup.url),
            None => format!("{}/", setup.url),
        };
        let found = json(&response)?;
        for mesh in found["meshes"].as_array().into_iter().flatten() {
            for key in ["base", "index", "view"] {
                let address = mesh[key].as_str().unwrap_or("");
                if !address.starts_with(&start) {
                    return Err(format!("{key}: {address:?} doesn't start with {start:?}"));
                }
            }
        }
    }
    if case.get("index_files").is_some() {
        check_index(setup, case, &response)?;
    }
    Ok(())
}

/// The index lists the files the case names, in its order; each entry's url
/// is its path at the mesh's base, as discovery gives it to the same
/// request; and each entry's headers are those a `GET` of the file returns
/// (spec §4.3, §4.11).
fn check_index(setup: &Setup, case: &Value, response: &Response) -> Result<(), String> {
    let index = json(response)?;
    let files = index["files"].as_array().ok_or("the index lists no files")?;
    let paths: Vec<String> = files.iter().map(|file| string(&file["path"])).collect();
    same("files", paths, strings(&case["index_files"]))?;
    let base = discovered_base(setup, &case["request"])?;
    for entry in files {
        let path = string(&entry["path"]);
        let url = format!("{base}{}", encode(&path));
        same(&format!("{path}: url"), entry["url"].as_str(), Some(url.as_str()))?;
        let mut get = case["request"].clone();
        get.as_object_mut().expect("the request is an object").remove("index");
        get["file"] = Value::String(path.clone());
        let got = setup.node.handle(&request(setup, &get)?, setup.now);
        for header in ["Content-Type", "Content-Length", "Last-Modified", "ETag"] {
            let listed = match &entry[header] {
                Value::String(value) => Some(value.clone()),
                Value::Number(value) => Some(value.to_string()),
                _ => None,
            };
            same(&format!("{path}: {header}"), got.header(header).map(str::to_string), listed)?;
        }
    }
    Ok(())
}

/// The mesh's base as discovery gives it to the request `described`: with
/// its token, sent the same way.
fn discovered_base(setup: &Setup, described: &Value) -> Result<String, String> {
    let mut discovery = serde_json::json!({ "discovery": true });
    for key in ["token", "share", "query_token"] {
        if let Some(value) = described.get(key) {
            discovery[key] = value.clone();
        }
    }
    let found = json(&setup.node.handle(&request(setup, &discovery)?, setup.now))?;
    let mesh = string(&described["mesh"]);
    found["meshes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["name"] == mesh)
        .and_then(|entry| entry["base"].as_str())
        .map(str::to_string)
        .ok_or(format!("discovery, asked as the request asks, gives no base for {mesh}"))
}

/// The request a case describes, at the addresses discovery gives.
fn request(setup: &Setup, described: &Value) -> Result<Request, String> {
    let mut target = if described["discovery"] == true {
        "/.well-known/md-mesh".to_string()
    } else {
        let paths = paths(setup, &string(&described["mesh"]))?;
        if described["index"] == true {
            paths.index
        } else if let Some(file) = described["file"].as_str() {
            format!("{}{}", paths.base, encode(file))
        } else if let Some(view) = described["view"].as_str() {
            format!("{}{}", paths.view, encode(view))
        } else if let Some(raw) = described["raw"].as_str() {
            format!("{}{raw}", paths.base)
        } else {
            return Err("the request names nothing to get".into());
        }
    };
    if described["drop_slash"] == true {
        target = target.strip_suffix('/').ok_or("drop_slash: the address has no final slash")?.to_string();
    }
    let mut headers = Vec::new();
    if let Some(name) = described["token"].as_str() {
        headers.push(("Authorization".to_string(), format!("Bearer {}", token(setup, name))));
    }
    if let Some(name) = described["share"].as_str() {
        target = format!("/s/{}{target}", token(setup, name));
    }
    if let Some(name) = described["query_token"].as_str() {
        target = format!("{target}?token={}", token(setup, name));
    }
    Ok(Request { method: "GET".into(), target, headers, ..Request::default() })
}

/// Where a mesh is served, as discovery says, asked with a token for it.
/// Each address must be at the node's url (spec §4.11).
fn paths(setup: &Setup, mesh: &str) -> Result<Paths, String> {
    let token = setup.runner.get(mesh).ok_or(format!("the node section serves no mesh {mesh:?}"))?;
    let headers = vec![("Authorization".to_string(), format!("Bearer {token}"))];
    let response = setup.node.handle(
        &Request { method: "GET".into(), target: "/.well-known/md-mesh".into(), headers, ..Request::default() },
        setup.now,
    );
    if response.status != 200 {
        return Err(format!("discovery, for {mesh}: status {}", response.status));
    }
    let found = json(&response)?;
    let entry = found["meshes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["name"] == mesh)
        .ok_or(format!("discovery doesn't list {mesh}"))?;
    let path = |key: &str| {
        let address = entry[key].as_str().ok_or(format!("discovery gives {mesh} no {key}"))?;
        let path = address.strip_prefix(&setup.url).filter(|path| path.starts_with('/'));
        path.map(str::to_string).ok_or(format!("discovery's {key} for {mesh} isn't at the node's url: {address}"))
    };
    Ok(Paths { base: path("base")?, index: path("index")?, view: path("view")? })
}

fn token(setup: &Setup, name: &str) -> String {
    if name == NOT_ISSUED {
        return "0".repeat(64);
    }
    setup.tokens.get(name).cloned().unwrap_or_else(|| panic!("the node section issues no token {name:?}"))
}

fn well_formed(case: &Value, spec_sections: &[String]) -> Result<(), String> {
    let object = case.as_object().ok_or("a case that isn't an object")?;
    match case["spec"].as_str() {
        None => return Err("no \"spec\": the case doesn't say which section of the spec it tests".into()),
        Some(section) if !spec_sections.iter().any(|s| s == section) => {
            return Err(format!("\"spec\": the spec has no section {section}"));
        }
        Some(_) => {}
    }
    if let Some(key) = object.keys().find(|key| !FIELDS.contains(&key.as_str())) {
        return Err(format!("a field the runner doesn't know: {key:?}"));
    }
    let request = case["request"].as_object().ok_or("no request")?;
    match request.keys().find(|key| !REQUEST_FIELDS.contains(&key.as_str())) {
        Some(key) => Err(format!("a request field the runner doesn't know: {key:?}")),
        None => Ok(()),
    }
}

/// The numbers of the spec's numbered headings, as `md-mesh-core`'s runner
/// reads them: `4.9` from `### 4.9 The view`.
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

/// Fails setting up if `value` has a field `fields` doesn't list.
fn known(what: &str, value: &Value, fields: &[&str]) {
    if let Some(key) = entries(value).map(|(key, _)| key).find(|key| !fields.contains(&key.as_str())) {
        panic!("{what}: a field the runner doesn't know: {key:?}");
    }
}

/// Percent-encodes a path, all but unreserved characters and `/`.
fn encode(path: &str) -> String {
    path.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn json(response: &Response) -> Result<Value, String> {
    serde_json::from_slice(&response.body).map_err(|err| format!("the body isn't JSON: {err}"))
}

fn same<T: PartialEq + std::fmt::Debug>(what: &str, got: T, expected: T) -> Result<(), String> {
    if got == expected { Ok(()) } else { Err(format!("{what}: expected {expected:?}, got {got:?}")) }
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

fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_else(|| panic!("expected a string, got {value}")).to_string()
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().map(string).collect()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|err| panic!("reading {}: {err}", path.display()))
}
