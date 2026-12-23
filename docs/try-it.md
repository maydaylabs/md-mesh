# Try it

Walk the demo, then serve it yourself, read it and write to it.

## The demo

The demo is a made-up allotment society's notebook: twelve notes and a map,
with a little of everything md-mesh covers. Walk
[the public copy](https://md-mesh.maydaylabs.dev/view/demo/), or give it to
an agent, with four questions whose answers are spread across its notes:

1. Who keeps the plot where the runner beans grow, and on which days do they
   water?
2. When are tomatoes sown indoors, and what is the soil like where they
   grow?
3. Which page does the bare `[[Notes]]` on the home page mean?
4. What do the older meeting minutes say?

The answers are at the end.

## Serve it yourself

You need [md-mesh's repository](https://github.com/maydaylabs/md-mesh),
which holds the demo, and a recent stable Rust. In its root, make a settings
file, `node.toml`:

```toml
[meshes]
demo = "demo"
```

Build the node, issue a share link, and run it:

```bash
cargo build --release -p md-mesh-node
./target/release/md-mesh-node share demo
./target/release/md-mesh-node serve
```

Open the first address `share` prints, the view's, in a browser, and follow
its links.

## Read it by hand

To read the files, as a program would, issue a token in another terminal:

```bash
./target/release/md-mesh-node token demo
AUTH="Authorization: Bearer <token>"
curl -H "$AUTH" http://127.0.0.1:8740/.well-known/md-mesh
curl -H "$AUTH" http://127.0.0.1:8740/m/demo.index.json
curl -i -H "$AUTH" http://127.0.0.1:8740/m/demo/Home.md
```

That's discovery, the index and a note, after its headers. Send its ETag
back, and while it's unchanged the answer is `304`, with no body:

```bash
curl -i -H "$AUTH" -H 'If-None-Match: "<etag>"' http://127.0.0.1:8740/m/demo/Home.md
```

Without a token, it's `401`. To serve the demo to anyone, add
`public = ["demo"]` above `[meshes]`.

## Write to it

A write changes the folder itself, so serve a copy: run
`cp -r demo demo-copy`, set `demo = "demo-copy"`, and start `serve` again.
Then issue a token that writes, and save a note, printing its headers:

```bash
./target/release/md-mesh-node token demo --write
AUTH="Authorization: Bearer <token>"
curl -D - -o Home.md -H "$AUTH" http://127.0.0.1:8740/m/demo/Home.md
```

Change `Home.md` in any editor, and send it back with its ETag:

```bash
curl -i -X PUT -H "$AUTH" -H 'If-Match: "<etag>"' --data-binary @Home.md http://127.0.0.1:8740/m/demo/Home.md
```

The answer is `204`, and `demo-copy/Home.md` holds your change. Send it
again, and it's `412`: the note has changed since that ETag.

## Read it in Rust

`walk`, an example in `md-mesh-client`, says where each link on the home
page goes, such as `Plot 7 -> Plots/Plot 7.md`:

```bash
cargo run -p md-mesh-client --example walk -- "http://127.0.0.1:8740/s/<token>/view/demo/"
```

Add a note's path to walk another. To use a token, put it in `MD_MESH_TOKEN`
and give the node's address, which is all a public mesh needs. The client's
HTTPS, built on AWS-LC, needs a C compiler.

## The answers

1. Bram, who keeps Plot 12: on Tuesdays and Fridays.
2. In March, and it's heavy clay, on Plot 7.
3. It can't be told, as the page itself says: `Meetings/Notes` and
   `Shed/Notes` share the name.
4. It can't be known: the link to them leaves the mesh.

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed) and
[§5](spec.md#5-level-2-writing-proposed). Checked against draft 5 on
2026-12-23.*
