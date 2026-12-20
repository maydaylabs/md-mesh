# md-mesh

md-mesh is a small, open standard for linked Markdown notes. It says which
file each link in a folder of notes means, so every program that reads the
folder agrees, and how a machine serves the folder over plain HTTP, so a
person or an AI agent can read it from a single link, and write to it with
a token of its own.

It is a spec, test cases that every implementation must pass, and
reference code in Rust. Start with the docs:
[What is md-mesh?](docs/README.md). They're a mesh too, served with the
demo by md-mesh's own node, at
[md-mesh.maydaylabs.dev](https://md-mesh.maydaylabs.dev/view/docs/README.md).

**Status:** draft 5 (2026-12-20).

| Level | What | Status |
|---|---|---|
| 0 | A mesh on disk: which file each link means | Agreed, except parts of interpolation. `md-mesh-core` passes every case |
| 1 | Reading a mesh over HTTP | Proposed, parts agreed. `md-mesh-node` passes every case |
| 2 | Writing over HTTP | Proposed, parts agreed. `md-mesh-node` passes every case |

## Layout

- `docs/`: what md-mesh is, how it works and how to use it, written as a
  mesh of its own. The spec is in it, as `docs/spec.md`.
- `fixtures/`: made-up test meshes, and the expected answers:
  `cases.json` for Level 0, `cases-level-1.json` for Level 1 and
  `cases-level-2.json` for Level 2.
- `crates/md-mesh-core/`: the reference implementation of Level 0.
- `crates/md-mesh-node/`: a server for Levels 1 and 2. `node.example.toml` explains
  its settings, and `md-mesh-node --help` its commands.
- `crates/md-mesh-client/`: a library that reads a mesh over HTTP and
  resolves its links from the index alone.
- `demo/`: a made-up mesh, a small allotment society's notebook, to try
  things on.
- `deploy/`: how md-mesh's own node, serving the docs and the demo, is
  installed, as a locked-down service behind nginx.

## Testing an implementation

Each case in `fixtures/cases.json` says, for example, "this link, written in
this note, goes to that note". Read the file and run every case against your
own code, with paths taken relative to `fixtures/`. The `about` lines at its
top explain the fields. Its `version` is the version of the spec you pass.

`md-mesh-core`'s runner is `crates/md-mesh-core/tests/cases.rs`, and
`md-mesh-node`'s are `crates/md-mesh-node/tests/cases.rs`, for Level 1, and
`cases_level_2.rs` beside it, for Level 2. Run them from the repository's
root with `cargo test`. Each reports every
failing case, not just the first. More is in
[Implementing md-mesh](docs/implementing-md-mesh.md).

## Licence

Copyright 2026 Alexander Pett. All of md-mesh, the spec, the cases, the code
and the docs, is under the Apache License, Version 2.0: see `LICENSE` and
`NOTICE`.
