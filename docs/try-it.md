# Try it

Walk the demo, serve it yourself and read it by hand, write to it, then
read it with md-mesh's client library, in Rust.

## The demo

The demo is a made-up allotment society's notebook: twelve notes and a
map, about plots, crops, people and rules, linked with wikilinks. It holds
a little of everything md-mesh covers: headings and embeds, front matter
with relations, a name two notes share, a link that leaves the mesh, and a
link to the web. Its facts are spread across notes, so answering a
question about it takes following links.

A public copy is served at
[md-mesh.maydaylabs.dev/view/demo/](https://md-mesh.maydaylabs.dev/view/demo/),
for you or an agent to walk. It's also the `demo/` folder in md-mesh's
repository, to serve yourself, as below.

Four questions make a good test, for you or for an agent:

1. Who keeps the plot where the runner beans grow, and on which days do
   they water?
2. When are tomatoes sown indoors, and what is the soil like where they
   grow?
3. Which page does the bare `[[Notes]]` on the home page mean?
4. What do the older meeting minutes say?

The answers are at the end of this page.

## Serve it yourself

You need md-mesh's repository and a recent stable Rust. In the
repository's root, build the node:

```bash
cargo build --release -p md-mesh-node
```

Give it a settings file, `node.toml`, naming each mesh it serves and the
mesh's folder. Relative paths are taken from the settings file's folder,
so in the repository's root this is enough:

```toml
[meshes]
demo = "demo"
```

Issue a share link, then run the node:

```bash
./target/release/md-mesh-node share demo
./target/release/md-mesh-node serve
```

`share` prints the link once, as two addresses, the view's and the
index's. The node keeps only a hash of it, in `tokens.json` beside the
settings, and notices new tokens while it runs, so `share` works at any
time. `serve` runs until it's stopped, listening on `127.0.0.1:8740`.
Every address it gives starts with `http://127.0.0.1:8740`, since the
settings don't say where else it's reached.
[Serving a mesh](serving-a-mesh.md) covers the rest of the settings.

## Read it by hand

Open the view's address, in a browser or with curl, and follow its links:

```bash
curl "http://127.0.0.1:8740/s/<token>/view/demo/"
```

To read the files, as a program would, issue a token and send it in a
header:

```bash
./target/release/md-mesh-node token demo
curl -H "Authorization: Bearer <token>" http://127.0.0.1:8740/.well-known/md-mesh
curl -H "Authorization: Bearer <token>" http://127.0.0.1:8740/m/demo.index.json
curl -H "Authorization: Bearer <token>" "http://127.0.0.1:8740/m/demo/Crops/Runner%20beans.md"
```

The first `curl` gets discovery, the second the index, and the third a
note, as stored, wikilinks and all. Add `-i` to see the headers. Send a
file's ETag back, and while the file is unchanged the node answers `304`,
with no body:

```bash
curl -i -H "Authorization: Bearer <token>" -H 'If-None-Match: "<etag>"' http://127.0.0.1:8740/m/demo/Home.md
```

Without a token, every address answers `401`, since these settings serve
nothing openly. To serve the demo to anyone, add `public = ["demo"]`
above `[meshes]` in `node.toml`.

## Write to it

A write changes the folder the node serves, so write to a copy. Copy the
demo, set `demo = "demo-copy"` in `node.toml`, and run `serve` again.
Then issue a token that reads and writes, and save a note, printing its
headers:

```bash
cp -r demo demo-copy
./target/release/md-mesh-node token demo --write
curl -D - -o Home.md -H "Authorization: Bearer <token>" http://127.0.0.1:8740/m/demo/Home.md
```

The headers include the note's ETag. Change `Home.md` in any editor, then
send it back with that ETag:

```bash
curl -i -X PUT -H "Authorization: Bearer <token>" -H 'If-Match: "<etag>"' --data-binary @Home.md http://127.0.0.1:8740/m/demo/Home.md
```

The node answers `204`, and `demo-copy/Home.md` holds your change, as
does the view. Send the same command again, and the node answers `412`:
the note has changed since that ETag.
[Writing over HTTP](writing-over-http.md) says more.

## Read it in Rust

`md-mesh-client` reads a mesh over HTTP and resolves its links from the
index alone. Its example, `walk`, reads one note through a share link and
says where each of its links goes:

```bash
cargo run -p md-mesh-client --example walk -- "http://127.0.0.1:8740/s/<token>/view/demo/"
```

```text
md-mesh-node speaks draft 5, serving demo
demo: 13 files in the index
demo/Home.md: 702 bytes
  plot-map.svg -> attachments/plot-map.svg
  Plot 7 -> Plots/Plot 7.md
  Ada -> People/Ada.md
  …
  Notes -> ambiguous: Meetings/Notes.md, Shed/Notes.md
  Wikipedia -> a URL
```

Give a note's path after the link to walk another note: with
`Meetings/Notes.md`, the link to the old drive comes out as `dead`. To use
a token rather than a share link, set `MD_MESH_TOKEN` to it and give the
node's address, `http://127.0.0.1:8740`. For a public mesh, the node's
address alone will do. The client builds AWS-LC, the cryptography behind
its HTTPS, which needs a C compiler.

## The answers

1. Bram, who keeps Plot 12, where the runner beans grow: on Tuesdays and
   Fridays.
2. In March; and Plot 7, where they grow, is heavy clay.
3. It can't be told. `Meetings/Notes` and `Shed/Notes` share the name, so
   the link is ambiguous, and the view names both. The home page says so
   itself.
4. It can't be known. The link to them leaves the mesh, so the node never
   serves them.

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed) and
[§5](spec.md#5-level-2-writing-proposed). Checked against draft 5 on
2026-12-20.*
