//! Runs every case in `fixtures/cases-level-2.json`, each against a [`Node`]
//! serving a fresh copy of the fixtures, since writing changes them, and
//! reports every failure, not just the first. A case that panics fails on
//! its own; the rest still run.
//!
//! As in the Level 1 runner, a field the runner doesn't know fails, and so
//! does a case whose `"spec"` isn't a numbered section of the spec, or a
//! `"version"` that isn't the one in the spec's title.

use std::collections::HashMap;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use md_mesh_node::{Grant, Node, Request, Scope};
use serde_json::Value;

const FIELDS: &[&str] = &["spec", "request", "status", "has_headers", "file_is", "unchanged", "absent", "then_get", "why"];

const REQUEST_FIELDS: &[&str] = &["mesh", "put", "view", "body", "body_hex", "if_match", "if_none_match", "token", "share"];

/// The node under test, serving the copy of the fixtures at `root`, and the
/// tokens it issued.
struct Setup {
    node: Node,
    root: PathBuf,
    url: String,
    now: SystemTime,
    /// Each token and share link the cases name, by its name.
    tokens: HashMap<String, String>,
    /// A token for each mesh, for the runner's own requests.
    runner: HashMap<String, String>,
}

#[test]
fn cases() {
    let cases: Value = serde_json::from_str(&read(&fixtures().join("cases-level-2.json"))).expect("the cases are JSON");
    let spec = read(&fixtures().join("../docs/spec.md"));
    let spec_sections = numbered_sections(&spec);
    let mut passed = 0;
    let mut failed = Vec::new();

    for key in cases.as_object().expect("the cases are an object").keys() {
        if !matches!(key.as_str(), "about" | "version" | "node" | "writing") {
            failed.push(format!("{key}: a section the runner doesn't know"));
        }
    }
    let title = format!("# md-mesh: {}", cases["version"].as_str().unwrap_or("(no version)"));
    if spec.lines().next() != Some(title.as_str()) {
        failed.push(format!("version: the spec's title isn't {title:?}"));
    }

    panic::set_hook(Box::new(|_| {}));
    for case in cases["writing"].as_array().into_iter().flatten() {
        let outcome = well_formed(case, &spec_sections).and_then(|()| {
            let root = fresh_copy();
            let outcome = panic::catch_unwind(AssertUnwindSafe(|| check(&set_up(&cases["node"], &root), case)))
                .unwrap_or_else(|payload| Err(format!("panicked: {}", panic_message(&*payload))));
            let _ = fs::remove_dir_all(&root);
            outcome
        });
        match outcome {
            Ok(()) => passed += 1,
            Err(why) => failed.push(format!("writing: {case}\n    {why}")),
        }
    }
    let _ = panic::take_hook();

    assert!(failed.is_empty(), "{passed} passed, {} failed:\n\n{}\n", failed.len(), failed.join("\n\n"));
}

/// The node the `node` section describes, serving the copy at `root`.
fn set_up(node: &Value, root: &Path) -> Setup {
    known("node", node, &["url", "meshes", "public", "tokens", "share_links"]);
    let now = SystemTime::now();
    let url = string(&node["url"]).trim_end_matches('/').to_string();
    let mut setup =
        Setup { node: Node::new(), root: root.to_path_buf(), url, now, tokens: HashMap::new(), runner: HashMap::new() };
    setup.node.set_url(&setup.url);
    for (name, folder) in entries(&node["meshes"]) {
        setup.node.serve(name, root.join(string(folder))).expect("a mesh the node serves");
        let issued = setup.node.issue(Grant { mesh: name.clone(), scope: Scope::Read, shared: None });
        setup.runner.insert(name.clone(), issued.token);
    }
    for name in strings(&node["public"]) {
        setup.node.set_public(&name).expect("a public mesh the node serves");
    }
    for (name, token) in entries(&node["tokens"]) {
        known(name, token, &["mesh", "scope"]);
        let scope = match token["scope"].as_str() {
            Some("read") => Scope::Read,
            Some("write") => Scope::Write,
            other => panic!("{name}: a scope the runner doesn't know: {other:?}"),
        };
        let issued = setup.node.issue(Grant { mesh: string(&token["mesh"]), scope, shared: None });
        setup.tokens.insert(name.clone(), issued.token);
    }
    for (name, link) in entries(&node["share_links"]) {
        known(name, link, &["mesh", "age_hours"]);
        let age = Duration::from_secs(link["age_hours"].as_u64().expect("age_hours is a number") * 3600);
        let grant = Grant { mesh: string(&link["mesh"]), scope: Scope::Read, shared: Some(now - age) };
        setup.tokens.insert(name.clone(), setup.node.issue(grant).token);
    }
    setup
}

fn check(setup: &Setup, case: &Value) -> Result<(), String> {
    let described = &case["request"];
    let mesh = string(&described["mesh"]);
    let (base, view) = paths(setup, &mesh)?;
    let (path, at) = match (described["put"].as_str(), described["view"].as_str()) {
        (Some(path), None) => (path, base.clone()),
        (None, Some(path)) => (path, view),
        _ => return Err("the request puts to neither a path under the base nor one under the view".into()),
    };
    let mut headers = Vec::new();
    if let Some(name) = described["token"].as_str() {
        headers.push(("Authorization".to_string(), format!("Bearer {}", token(setup, name))));
    }
    let mut target = format!("{at}{path}");
    if let Some(name) = described["share"].as_str() {
        target = format!("/s/{}{target}", token(setup, name));
    }
    match described["if_match"].as_str() {
        Some("current") => headers.push(("If-Match".into(), current(setup, &mesh, &format!("{base}{path}"))?)),
        Some(value) => headers.push(("If-Match".into(), value.into())),
        None => {}
    }
    if let Some(value) = described["if_none_match"].as_str() {
        headers.push(("If-None-Match".into(), value.into()));
    }
    let body = match described["body_hex"].as_str() {
        Some(hex) => (0..hex.len()).step_by(2).map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("body_hex is hex")).collect(),
        None => described["body"].as_str().unwrap_or("").as_bytes().to_vec(),
    };
    let put = Request { method: "PUT".into(), target, headers: headers.clone(), body: body.clone(), ..Request::default() };
    let response = setup.node.handle(&put, setup.now);

    let status = case["status"].as_u64().ok_or("the case gives no status")?;
    same("status", u64::from(response.status), status)?;
    for name in strings(&case["has_headers"]) {
        response.header(&name).ok_or(format!("no header {name}"))?;
    }
    if let Some(file) = case.get("file_is") {
        let rel = string(&file["path"]);
        let held = fs::read_to_string(setup.root.join(&rel)).map_err(|err| format!("reading {rel}: {err}"))?;
        same(&rel, held.as_str(), file["body"].as_str().unwrap_or(""))?;
    }
    if let Some(rel) = case["unchanged"].as_str() {
        let before = fs::read(fixtures().join(rel)).map_err(|err| format!("reading the fixture {rel}: {err}"))?;
        if fs::read(setup.root.join(rel)).ok() != Some(before) {
            return Err(format!("{rel} changed"));
        }
    }
    if let Some(rel) = case["absent"].as_str()
        && fs::symlink_metadata(setup.root.join(rel)).is_ok()
    {
        return Err(format!("something is at {rel}"));
    }
    if case["then_get"] == true {
        let written = response.header("ETag").ok_or("no ETag from the write")?;
        let auth = headers.into_iter().filter(|(name, _)| name == "Authorization").collect();
        let get = Request { method: "GET".into(), target: format!("{base}{path}"), headers: auth, ..Request::default() };
        let read = setup.node.handle(&get, setup.now);
        same("the status reading it back", read.status, 200)?;
        same("the body read back", String::from_utf8_lossy(&read.body), String::from_utf8_lossy(&body))?;
        same("the ETag read back", read.header("ETag"), Some(written))?;
    }
    Ok(())
}

/// The ETag of the file at `target` as it is now, read with the runner's
/// token for `mesh`.
fn current(setup: &Setup, mesh: &str, target: &str) -> Result<String, String> {
    let token = setup.runner.get(mesh).ok_or(format!("the node section serves no mesh {mesh:?}"))?;
    let headers = vec![("Authorization".to_string(), format!("Bearer {token}"))];
    let response = setup.node.handle(
        &Request { method: "GET".into(), target: target.into(), headers, ..Request::default() },
        setup.now,
    );
    response.header("ETag").map(str::to_string).ok_or(format!("{target} has no ETag to match: status {}", response.status))
}

/// Where discovery says `mesh`'s files and view are served, after the
/// node's url, asked with the runner's token for it.
fn paths(setup: &Setup, mesh: &str) -> Result<(String, String), String> {
    let token = setup.runner.get(mesh).ok_or(format!("the node section serves no mesh {mesh:?}"))?;
    let headers = vec![("Authorization".to_string(), format!("Bearer {token}"))];
    let response = setup.node.handle(
        &Request { method: "GET".into(), target: "/.well-known/md-mesh".into(), headers, ..Request::default() },
        setup.now,
    );
    let found: Value = serde_json::from_slice(&response.body).map_err(|err| format!("discovery isn't JSON: {err}"))?;
    let entry = found["meshes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["name"] == mesh)
        .ok_or(format!("discovery doesn't list {mesh}"))?;
    let path = |key: &str| {
        let address = entry[key].as_str().ok_or(format!("discovery gives {mesh} no {key}"))?;
        address.strip_prefix(&setup.url).map(str::to_string).ok_or(format!("{key} isn't at the node's url: {address}"))
    };
    Ok((path("base")?, path("view")?))
}

fn token(setup: &Setup, name: &str) -> String {
    setup.tokens.get(name).cloned().unwrap_or_else(|| panic!("the node section issues no token {name:?}"))
}

/// A fresh copy of the fixtures, symlinks and all, in the system's
/// temporary folder.
fn fresh_copy() -> PathBuf {
    static COPIES: AtomicUsize = AtomicUsize::new(0);
    let copy = std::env::temp_dir()
        .join(format!("md-mesh-cases-level-2-{}-{}", std::process::id(), COPIES.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&copy);
    copy_tree(&fixtures(), &copy);
    copy
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("making a copy of the fixtures");
    for entry in fs::read_dir(from).expect("reading the fixtures") {
        let entry = entry.expect("reading the fixtures");
        let (source, copy) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().expect("a file's type");
        if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(&source).expect("a symlink"), &copy).expect("copying a symlink");
        } else if kind.is_dir() {
            copy_tree(&source, &copy);
        } else {
            fs::copy(&source, &copy).expect("copying a file");
        }
    }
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

/// The numbers of the spec's numbered headings: `5.4` from
/// `### 5.4 Writing over HTTP`.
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

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().map(string).collect()
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_else(|| panic!("expected a string, got {value}")).to_string()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|err| panic!("reading {}: {err}", path.display()))
}
