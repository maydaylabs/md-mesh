# Serving a mesh

`md-mesh-node` is md-mesh's first node: a small server, in Rust, that
serves meshes as Levels 1 and 2 say, and passes every test case for
both. This page is about running it for others to read from, and write
to. To try it on your own
machine first, see [Try it](try-it.md).

## Settings

The node reads its settings from `node.toml`, or from the file named after
`--config`. Relative paths are taken from the settings file's folder.
`crates/md-mesh-node/node.example.toml` explains each setting:

```toml
listen = "127.0.0.1:8740"
name = "demo"
url = "https://mesh.example.com"
tokens = "tokens.json"
public = []

[meshes]
demo = "/srv/md-mesh/demo"

[limits]
per_token = 300
per_address = 60
```

- **`listen`:** where the node listens. It must be on the same machine,
  since the node speaks plain HTTP and a web server in front of it gives
  it HTTPS. The node refuses any other address.
- **`name`:** the node's name, as discovery gives it.
- **`url`:** where clients reach the node. Every address it gives starts
  with this, the links `share` prints too. Without it, the node uses the
  address it listens on, which suits only a node for your own machine.
- **`tokens`:** the file the tokens are kept in, as hashes, readable by
  the node's own user only.
- **`public`:** the meshes anyone may read, with no token, such as a
  project's docs. Like the settings above it, it goes before `[meshes]`.
- **`[meshes]`:** each mesh's name and folder. A name may hold only
  letters, digits, `-` and `_`, since it goes in the mesh's addresses as
  it's written.
- **`[limits]`:** how many requests a minute the node answers for each
  token, and for each address without a valid token. Beyond that it
  answers `429`, with a `Retry-After` header saying how many seconds to
  wait.

## Commands

```text
md-mesh-node serve           Run the node.
md-mesh-node token <mesh>    Issue a token that reads <mesh>.
md-mesh-node token <mesh> --write
                             Issue a token that reads and writes <mesh>.
md-mesh-node share <mesh>    Issue a share link to <mesh>, lasting a day.
md-mesh-node revoke <id>     Revoke a token or a share link.
md-mesh-node tokens          List the tokens issued, without the tokens.
```

A token or a share link is shown once, when it's issued. After that the
node knows it only by its hash and a short id, and `tokens` lists it by
the id:

```text
0b7d4b3ac2e4  demo  share link until Sun, 20 Dec 2026 15:10:04 GMT, revoked
84890819ed34  demo  token
```

The node reads its tokens file again whenever it changes, so a token
issued or revoked while it runs counts from the next request. Each token
is for one whole mesh. A token that writes lets a program or an agent
write the mesh's notes, guarded, and read them too
([Writing over HTTP](writing-over-http.md)). Give each writer its own.

## Behind a web server

The node leaves the hard parts of facing the internet to a web server in
front of it, such as nginx or Caddy: HTTPS and its certificates, and slow
or very many connections.

- **Pass every request on to the node,** with its path untouched, and the
  client's address added to `X-Forwarded-For`. The node takes the last
  address in that header as the client's, and believes it only on a
  connection from its own machine.
- **Set `url`** to the address clients use, such as
  `https://mesh.example.com`.
- **Log no paths.** A share link's token is in its path, so the web
  server's access log would keep every share link it saw. Turn the access
  log off for the node's site, and keep the error log to critical errors,
  since some web servers write the request there when the node is down.

The node's own log leaves tokens out. It prints one line for each request,
with the token's id, never the token, and with a share link's path shown
as `/s/…/`.

## Locking it down

The node can run with almost no rights:

- as its own user, which can't log in, and can read only its meshes and
  its tokens file, and write only to the meshes it has write tokens for;
- on Linux, under systemd's sandboxing: the system read-only but for those
  meshes, home folders hidden, no privileges, a filter on system calls, and no network but its
  own machine. The service file in `deploy/`, for md-mesh's own node,
  does all this.

Every answer also carries headers that stop a file in a mesh from running
as a page on the node's site: `X-Content-Type-Options: nosniff` and
`Content-Security-Policy: default-src 'none'; sandbox`. The node answers
only `GET`, `HEAD` and, for a note, `PUT`; anything else gets `405`.

## What to expect

A new HTTPS certificate is public within minutes, through the logs that
certificate authorities publish every certificate to, and scanners watch
those logs. The demo's node was found within a minute of getting its
certificate, on 2026-12-17, and was sent about 110 requests in under two
hours, for `/.env`, `/.git/config`, `/.aws/credentials` and the like.
Every one was refused: `401` without a token, or `405` for anything but a
read. Without a token the node gives nothing away beyond its public meshes,
not even whether a path exists.

## Serving openly

A mesh named in `public` is served openly: anyone may read its files, its
index and its view, with no token, at addresses that never expire. Every
other mesh on the node keeps its tokens, and a request without one for
anything else still gets `401`. Requests without a token count against
`per_address`. Writing is never public: a public mesh is written only with
a token that writes. Serve openly only what you'd put on a website.

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed) and
[§5](spec.md#5-level-2-writing-proposed). Checked against draft 5 on
2026-12-20.*
