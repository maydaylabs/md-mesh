//! The real program over a real socket: its settings, the token commands,
//! the server and its log.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

const PROGRAM: &str = env!("CARGO_BIN_EXE_md-mesh-node");

/// The running node, stopped when the test ends, however it ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A response as it came over the socket.
struct Got {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Got {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Runs one of the program's commands, and returns what it printed.
fn command(config: &Path, args: &[&str]) -> String {
    let output = Command::new(PROGRAM).args(args).arg("--config").arg(config).output().expect("the program runs");
    assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).expect("the program prints UTF-8")
}

/// Sends one request over a new connection, its path exactly as written.
fn send(address: &str, method: &str, target: &str, headers: &[(&str, &str)]) -> Got {
    send_body(address, method, target, headers, &[])
}

/// As [`send`], with a body.
fn send_body(address: &str, method: &str, target: &str, headers: &[(&str, &str)], body: &[u8]) -> Got {
    let mut stream = TcpStream::connect(address).expect("the node takes connections");
    let mut request = format!("{method} {target} HTTP/1.1\r\nHost: mesh.example\r\nConnection: close\r\n");
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    if !body.is_empty() {
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let end = raw.windows(4).position(|window| window == b"\r\n\r\n").expect("a whole response");
    let head = String::from_utf8_lossy(&raw[..end]).into_owned();
    let mut lines = head.split("\r\n");
    let status = lines.next().and_then(|line| line.split(' ').nth(1)).and_then(|code| code.parse().ok());
    let headers = lines.filter_map(|line| line.split_once(": ")).map(|(n, v)| (n.to_string(), v.to_string()));
    Got { status: status.expect("a status line"), headers: headers.collect(), body: raw[end + 4..].to_vec() }
}

#[test]
fn serves_over_a_socket() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("md-mesh-node-server");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").canonicalize().unwrap();
    // A mesh of its own to write to, so the fixtures never change.
    let notes = folder.join("notes");
    fs::create_dir_all(&notes).unwrap();
    fs::write(notes.join("Ideas.md"), "# Ideas\n").unwrap();
    let config = folder.join("node.toml");
    let settings = format!(
        "listen = \"127.0.0.1:0\"\nname = \"test\"\nurl = \"https://mesh.example/\"\n\n[meshes]\nvault = \"{}\"\n\
         notes = \"notes\"\n\n[limits]\nper_token = 100\nper_address = 3\n",
        fixtures.join("vault").display()
    );
    fs::write(&config, settings).unwrap();

    // Each token is shown once; tokens.json keeps only hashes, and only its
    // owner can read it.
    let printed = command(&config, &["token", "vault"]);
    let id = printed.split_whitespace().nth(1).unwrap().to_string();
    let token = printed.lines().last().unwrap().to_string();
    let printed = command(&config, &["share", "vault"]);
    let share_id = printed.split_whitespace().nth(2).unwrap().to_string();
    let view = printed.lines().find_map(|line| line.trim().strip_prefix("the view:")).unwrap().trim();
    let view = view.strip_prefix("https://mesh.example").unwrap().to_string();
    let share_token = view.split('/').nth(2).unwrap().to_string();
    let printed = command(&config, &["token", "notes", "--write"]);
    let write_id = printed.split_whitespace().nth(1).unwrap().to_string();
    let write_token = printed.lines().last().unwrap().to_string();
    let stored = fs::read_to_string(folder.join("tokens.json")).unwrap();
    assert!(!stored.contains(&token) && !stored.contains(&share_token), "tokens.json holds a token");
    assert_eq!(fs::metadata(folder.join("tokens.json")).unwrap().permissions().mode() & 0o777, 0o600);

    let mut child =
        Command::new(PROGRAM).arg("serve").arg("--config").arg(&config).stdout(Stdio::piped()).spawn().unwrap();
    let mut log = BufReader::new(child.stdout.take().unwrap());
    let running = Running(child);
    let mut started = String::new();
    log.read_line(&mut started).unwrap();
    let address = started.split_whitespace().find(|word| word.starts_with("127.0.0.1:")).expect(&started);
    let address = address.trim_end_matches(',').to_string();

    let bearer = format!("Bearer {token}");
    let found = send(&address, "GET", "/.well-known/md-mesh", &[("Authorization", &bearer)]);
    assert_eq!(found.status, 200);
    assert!(found.text().contains("\"node\":\"test\""), "{}", found.text());
    // Every address starts with the url set, not with the Host header.
    assert!(found.text().contains("\"base\":\"https://mesh.example/m/vault/\""), "{}", found.text());
    assert_eq!(send(&address, "GET", "/m/vault/Ideas.md", &[]).status, 401);

    let ideas = fs::read(fixtures.join("vault/Ideas.md")).unwrap();
    let got = send(&address, "GET", "/m/vault/Ideas.md", &[("Authorization", &bearer)]);
    assert_eq!((got.status, &got.body), (200, &ideas));
    let head = send(&address, "HEAD", "/m/vault/Ideas.md", &[("Authorization", &bearer)]);
    assert_eq!((head.status, head.body.len()), (200, 0));
    assert_eq!(head.header("Content-Length"), Some(ideas.len().to_string().as_str()));
    assert_eq!(head.header("ETag"), got.header("ETag"));
    // Paths reach the node as sent: `..` is refused, and `%2F` decoded.
    assert_eq!(send(&address, "GET", "/m/vault/../../plain/README.md", &[("Authorization", &bearer)]).status, 404);
    assert_eq!(send(&address, "GET", "/m/vault/Projects%2FPlan.md", &[("Authorization", &bearer)]).status, 200);

    let shared = send(&address, "GET", &view, &[]);
    assert_eq!(shared.status, 200);
    let home = format!("- [Home](https://mesh.example/s/{share_token}/view/vault/Home.md)");
    assert!(shared.text().contains(&home), "{}", shared.text());
    assert_eq!(shared.header("Referrer-Policy"), Some("no-referrer"));
    // The same list without the final slash.
    assert_eq!(send(&address, "GET", view.trim_end_matches('/'), &[]).body, shared.body);

    // A write token writes a note it has read, unchanged since (spec §5.4),
    // and a note larger than the node takes is refused unread.
    let writer = format!("Bearer {write_token}");
    let read = send(&address, "GET", "/m/notes/Ideas.md", &[("Authorization", &writer)]);
    let current = read.header("ETag").expect("an ETag").to_string();
    let put = [("Authorization", writer.as_str()), ("If-Match", current.as_str())];
    let written = send_body(&address, "PUT", "/m/notes/Ideas.md", &put, b"# Ideas\n\nWritten.\n");
    assert_eq!(written.status, 204, "{}", written.text());
    assert_eq!(fs::read_to_string(notes.join("Ideas.md")).unwrap(), "# Ideas\n\nWritten.\n");
    let now = written.header("ETag").expect("the new ETag").to_string();
    let put = [("Authorization", writer.as_str()), ("If-Match", now.as_str())];
    let large = vec![b'x'; md_mesh_node::MAX_NOTE + 1];
    assert_eq!(send_body(&address, "PUT", "/m/notes/Ideas.md", &put, &large).status, 413);
    assert_eq!(fs::read_to_string(notes.join("Ideas.md")).unwrap(), "# Ideas\n\nWritten.\n");

    // A token revoked while the node runs is refused from the next request.
    command(&config, &["revoke", &id]);
    assert_eq!(send(&address, "GET", "/m/vault/Ideas.md", &[("Authorization", &bearer)]).status, 401);

    // So many requests a minute from an address without a valid token: the
    // address is the last one the web server in front added. Eight tries,
    // in case a minute ends among them.
    let forwarded = [("X-Forwarded-For", "198.51.100.1, 192.0.2.7")];
    let statuses: Vec<u16> = (0..8).map(|_| send(&address, "GET", "/", &forwarded).status).collect();
    assert!(statuses.contains(&429), "{statuses:?}");

    // The log names each token by its id, and holds no token.
    drop(running);
    let mut logged = String::new();
    log.read_to_string(&mut logged).unwrap();
    assert!(!logged.contains(&token) && !logged.contains(&share_token), "the log holds a token:\n{logged}");
    assert!(logged.contains(&format!("GET /m/vault/Ideas.md 200 token={id} from=127.0.0.1\n")), "{logged}");
    assert!(logged.contains(&format!("GET /s/…/view/vault/ 200 token={share_id} from=127.0.0.1\n")), "{logged}");
    assert!(logged.contains("GET / 429 token=- from=192.0.2.7\n"), "{logged}");
    assert!(logged.contains(&format!("PUT /m/notes/Ideas.md 204 token={write_id} from=127.0.0.1\n")), "{logged}");
    assert!(!logged.contains(&write_token), "the log holds the write token:\n{logged}");
    let _ = fs::remove_dir_all(&folder);
}
