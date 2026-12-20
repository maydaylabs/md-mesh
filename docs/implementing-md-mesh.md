# Implementing md-mesh

md-mesh is meant to be implemented many times, in many languages. What
holds the implementations together is the spec and its test cases: every
implementation passes every case, so all of them resolve the same link to
the same file. The rules for this are in
[the spec, §6](spec.md#6-conformance).

## Spec, then cases, then code

The spec decides. The cases are its test, and change with it: a rule
changes in the spec first, then in the cases, then in the code. Where an
implementation and the spec disagree, the implementation is wrong, the
reference implementation included, until the spec changes.

Each draft of the spec has a number, in its title, and each case file
names the draft its answers belong to. The number changes whenever an
expected answer does, so an implementation can say exactly which draft it
passes.

## The test meshes

The cases run against four small, made-up meshes in `fixtures/`:

| Mesh | What it is |
|---|---|
| `vault/` | Marked with `.obsidian/`, as an Obsidian vault is: names, paths, headings, embeds and clashes |
| `mesh/` | Marked with md-mesh's own `.mesh/` |
| `plain/` | No marker, as with a code repository's `docs/` folder; served openly in the Level 1 and 2 cases |
| `escape/` | Holds a symlink that points out of the mesh |

They're made up on purpose. Never copy a real note into them.

## The cases

`fixtures/cases.json` holds the expected answers to Level 0, 56 of them in
draft 5; `fixtures/cases-level-1.json` those to Level 1, 46 of them; and
`fixtures/cases-level-2.json` those to Level 2, 20 of them. Each file
begins with `about` lines that explain its fields. Each case names the
section of the spec it tests, and most say why. One Level 0 case:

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

That is: this link, written in this note, is ambiguous, and these are its
candidates. Over half the Level 0 cases are links like this, each going
to a note, an attachment, nothing or several files, or not md-mesh's to
follow. Others
find a note's mesh, list clashing names, say what isn't a link, find a
heading or an embed, or read front matter.

A Level 1 case is a request and its answer: what to ask a node serving the
test meshes, with which token or share link, and the status, headers and
body to expect.

A Level 2 case is a write: a `PUT` to a node serving a fresh copy of the
test meshes, the answer to expect, and what the files must hold after it.

## Running them

Read the case file in your own language, and run every case against your
code, with paths taken relative to `fixtures/`. Report every failing case, not
just the first, and check the file's `version` against the draft you
claim to pass.

The reference runners, in Rust, are `crates/md-mesh-core/tests/cases.rs`
for Level 0, `crates/md-mesh-node/tests/cases.rs` for Level 1 and
`crates/md-mesh-node/tests/cases_level_2.rs` for Level 2. In the
repository's root, `cargo test` runs them, with everything else.

## The reference code

Three Rust crates, under the same licence as the spec:

- **`md-mesh-core`**, Level 0: finds a note's mesh and indexes it, finds
  the links in a note and resolves them, and reads headings and front
  matter. It passes every Level 0 case. Interpolation isn't in it yet.
- **`md-mesh-node`**, a server for Levels 1 and 2, which passes every
  case of both ([Serving a mesh](serving-a-mesh.md)).
- **`md-mesh-client`**, which reads a mesh over HTTP and resolves its
  links from the index alone, with `md-mesh-core` ([Try it](try-it.md)).

With `md-mesh-core`, saying where each link in a note goes takes a few
lines:

```rust
use md_mesh_core::{Mesh, Resolved, frontmatter, links};
use std::path::Path;

fn main() -> std::io::Result<()> {
    let note = Path::new("/srv/notes/Home.md");
    let mesh = Mesh::open(note);
    let text = std::fs::read_to_string(note)?;
    let (_, body) = frontmatter::split(&text);
    for link in links::find(body) {
        match mesh.resolve(&link, note) {
            Resolved::Note(path) | Resolved::File(path) => println!("{} -> {}", link.label, path.display()),
            Resolved::Ambiguous(candidates) => println!("{} -> one of {candidates:?}", link.label),
            Resolved::Unresolved => println!("{} -> nothing yet", link.label),
            Resolved::External => println!("{} -> not the mesh's to follow", link.label),
        }
    }
    Ok(())
}
```

`Mesh::open` finds the note's mesh and indexes it. To resolve links from a
node's index rather than a disk, `Mesh::from_files` takes the index's list
of paths instead.

The crates aren't on crates.io yet. Use them from the repository, by path.

*Explains [spec §6](spec.md#6-conformance). Checked against draft 5 on
2026-12-20.*
