# Serving a mesh

`md-mesh-node`, a small server in Rust, serves meshes for others to read and
write. [Try it](try-it.md) on your own machine first.

## Settings

They're in `node.toml`, or the file after `--config`. Relative paths start
from its folder:

```toml
# Its own machine only: a web server in front gives it HTTPS.
listen = "127.0.0.1:8740"
name = "demo"  # in discovery
# Where clients reach it, if not there: the start of every address it gives.
url = "https://mesh.example.com"
# Kept as hashes, readable by the node's own user only.
tokens = "tokens.json"
# Meshes anyone may read: only what you'd put on a website.
public = []

# Names hold only letters, digits, - and _.
[meshes]
demo = "/srv/md-mesh/demo"

# Requests a minute, with and without a valid token. Beyond that: 429, with
# the seconds to wait in Retry-After.
[limits]
per_token = 300
per_address = 60
```

## Commands

```text
md-mesh-node serve                  Run the node.
md-mesh-node token <mesh>           Issue a token that reads <mesh>.
md-mesh-node token <mesh> --write   Issue a token that writes it too.
md-mesh-node share <mesh>           Issue a share link to <mesh>.
md-mesh-node revoke <id>            Revoke a token or a share link.
md-mesh-node tokens                 List both, by id.
```

A token or a share link is shown once, when it's issued. Issuing and
revoking count from the node's next request.

## Behind a web server

Leave HTTPS, and slow or very many connections, to nginx, Caddy or the like.

- **Pass every request on,** its path untouched, with the client's address
  last in `X-Forwarded-For`, which the node believes only from its own
  machine.
- **Log no paths,** since a share link's holds its token. Turn the site's
  access log off, and keep the error log to critical errors: some web
  servers write the request there when the node is down.

The node's own log has a line for each request, with the token's id, and
shows a share link's path as `/s/…/`.

## Locking it down

The node needs almost no rights:

- its own user, which can't log in, reads only its meshes and tokens file,
  and writes only to meshes with write tokens;
- on Linux, systemd's sandboxing: the rest of the system read-only, home
  folders hidden, no privileges, system calls filtered, and no network but
  its own machine. `deploy/` has the service file md-mesh's own node uses.

It answers only `GET`, `HEAD` and, for a note, `PUT`. Anything else gets
`405`. Its headers stop a file in a mesh from running as a page on the
node's site: `X-Content-Type-Options: nosniff` and
`Content-Security-Policy: default-src 'none'; sandbox`.

## What to expect

Scanners, which watch the public logs of new HTTPS certificates. The demo's
node was found within a minute of getting its own, on 2026-12-17, and in
under two hours refused about 110 requests, for `/.env`, `/.aws/credentials`
and the like. Without a token a node gives nothing away beyond its public
meshes, not even whether a path exists.

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed) and
[§5](spec.md#5-level-2-writing-proposed). Checked against draft 5 on
2026-12-23.*
