# Implementing md-mesh

md-mesh is meant to be implemented many times, in many languages. Every
implementation passes every test case, so all resolve a link to the same
file.

## Spec, then cases, then code

A rule changes in [the spec](spec.md#6-conformance) first, then in the
cases, then in code. Where code and the spec disagree, the code is wrong,
the reference code included. The draft's number changes whenever an expected
answer does, so an implementation can say which draft it passes.

## The test meshes

The cases run against four small meshes in `fixtures/`: `vault/`, marked
with `.obsidian/`; `mesh/`, marked with `.mesh/`; `plain/`, unmarked, and
served openly for Levels 1 and 2; and `escape/`, holding a symlink that
points out of it. All are made up: never copy a real note into them.

## The cases

Beside them are `cases.json`, for Level 0, `cases-level-1.json` and
`cases-level-2.json`. Each file's `about` lines explain its fields, and each
case names the section of the spec it tests:

```json
{
  "spec": "3.6",
  "from": "vault/Home.md",
  "link": "[notes](Notes.md)",
  "ambiguous": "Notes.md",
  "candidates": ["vault/Archive/Notes.md", "vault/Archive/Old/Notes.md", "vault/Projects/Notes.md"],
  "why": "no such path from here or the root, and the name clashes"
}
```

Over half of Level 0's cases are links like this. The rest find a note's
mesh, clashing names, headings and embeds, say what isn't a link, or read
front matter. A Level 1 case is a request, and the status, headers and body
to expect. A Level 2 case is a `PUT` to a fresh copy of the meshes, its
answer, and what the files must hold afterwards.

## Running them

Run every case, with paths relative to `fixtures/`. Report every failure,
not just the first, and check that the file's `version` is the draft you
claim to pass. The reference runners, in the crates' `tests/` folders, run
with `cargo test`.

## The reference code

Three Rust crates, under the spec's licence. They aren't on crates.io yet:
use them by path, from
[the repository](https://github.com/maydaylabs/md-mesh).

- **`md-mesh-core`**, Level 0: finds a note's mesh, finds and resolves its
  links, and reads headings and front matter. It doesn't interpolate yet.
- **`md-mesh-node`**, Levels 1 and 2: [a server](serving-a-mesh.md).
- **`md-mesh-client`**: [reads a mesh over HTTP](try-it.md#read-it-in-rust),
  resolving links from the index.

This says where each link in a note goes:

```rust
use md_mesh_core::{Mesh, frontmatter, links};
use std::path::Path;

fn main() -> std::io::Result<()> {
    let note = Path::new("/srv/notes/Home.md");
    let mesh = Mesh::open(note);
    let text = std::fs::read_to_string(note)?;
    let (_, body) = frontmatter::split(&text);
    for link in links::find(body) {
        println!("{} -> {:?}", link.label, mesh.resolve(&link, note));
    }
    Ok(())
}
```

In place of `Mesh::open`, `Mesh::from_files` takes the paths in a node's
index.

*Explains [spec §6](spec.md#6-conformance). Checked against draft 5 on
2026-12-23.*
