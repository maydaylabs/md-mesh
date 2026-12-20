# What is md-mesh?

md-mesh is a small, open standard for linked Markdown notes. Take a folder
of notes that link to each other, the way people write them in Obsidian or
in a project's docs. md-mesh says two things about it:

- **which file each link means,** so every program that reads the folder
  agrees; and
- **how a machine serves the folder over plain HTTP,** so a person or an AI
  agent can read it from a single link, with nothing to install, and
  write to it with a token of its own.

In md-mesh's words, such a folder is a **mesh**. A mesh can link to meshes
on other machines with plain URLs, as one website links to another.
md-mesh itself is a spec, test cases that every implementation must pass,
and reference code in Rust. These docs are a mesh too: you can read them
on GitHub, in any Markdown editor, or by walking them over HTTP.

## In one example

Here is a note from the demo, a made-up allotment society's notebook. It's
`Crops/Tomatoes.md`, shortened:

```markdown
# Tomatoes

Grown on [[Plot 7]], in [its clay](../Plots/Plot%207.md#Soil).
```

The first link names a note; the second gives a path and a heading. md-mesh
says exactly which file each one means ([Meshes and links](meshes-and-links.md)).

A **node** serving the mesh lists every file in an **index**, with what a
program needs to keep its copy up to date. Here is Tomatoes' entry, laid
out for reading:

```json
{
  "path": "Crops/Tomatoes.md",
  "url": "https://node.example/m/demo/Crops/Tomatoes.md",
  "Content-Type": "text/markdown; charset=utf-8",
  "Content-Length": 289,
  "Last-Modified": "Thu, 17 Dec 2026 10:37:02 GMT",
  "ETag": "\"280d7132a0abc2051d768b10adf0bd1c\""
}
```

The node also serves a **view** of each note, in which every link has
already been turned into a full address:

```markdown
# Tomatoes

Grown on [Plot 7](https://node.example/view/demo/Plots/Plot%207.md), in [its clay](https://node.example/view/demo/Plots/Plot%207.md#Soil).
```

An agent given the view's address can follow every link from there, and
needs to know nothing about md-mesh to do it. (`node.example` stands for
the node's own address.)

## The three levels

| Level | What it covers | Status in draft 5 |
|---|---|---|
| 0 | A mesh on disk: which file each link means | Agreed, except parts of interpolation |
| 1 | Reading a mesh over HTTP | Proposed, parts agreed |
| 2 | Writing over HTTP, guarded, so agents can add to a mesh too | Proposed, parts agreed |

## What exists, as of 2026-12-20

- The spec, draft 5, with 56 test cases for Level 0, 46 for Level 1 and
  20 for Level 2.
- `md-mesh-core`, a Rust library that passes every Level 0 case.
- `md-mesh-node`, a server that passes every Level 1 and Level 2 case.
- `md-mesh-client`, a Rust library that reads a mesh over HTTP.
- The demo and these docs, served openly by md-mesh's own node:
  [the demo](https://md-mesh.maydaylabs.dev/view/demo/) and
  [these docs](https://md-mesh.maydaylabs.dev/view/docs/README.md), as an
  agent reads them.
- A first test with an agent. On 2026-12-18, Claude, in an ordinary chat,
  was given one link to the demo and four questions about it. It made nine
  requests in 19 seconds, for the list of notes, the home page and the
  seven notes it needed, and answered all four
  ([Giving a mesh to an agent](giving-a-mesh-to-an-agent.md)).

## Read on

The idea:

- [Why md-mesh](why-md-mesh.md): the problem, and the bet md-mesh makes.
- [Meshes and links](meshes-and-links.md): Level 0, which file each link
  means.
- [Reading over HTTP](reading-over-http.md): Level 1, how a node serves a
  mesh.
- [The view](the-view.md): a mesh as plain links, for agents and browsers.
- [Writing over HTTP](writing-over-http.md): Level 2, how programs and
  agents write to a mesh.

Using it:

- [Try it](try-it.md): walk the demo, then read a mesh by hand or in Rust.
- [Serving a mesh](serving-a-mesh.md): running `md-mesh-node`.
- [Giving a mesh to an agent](giving-a-mesh-to-an-agent.md): which link to
  give, and what agents have done with one.
- [Implementing md-mesh](implementing-md-mesh.md): the spec, the cases, and
  passing them.

Background:

- [How it compares](how-it-compares.md): MCP, `llms.txt`, WebDAV and
  others.
- [Design choices](design-choices.md): what was decided, and why.
- [Where it stands](where-it-stands.md): what's agreed, built and next.
- [Glossary](glossary.md): the terms.

And [the spec](spec.md) itself. These docs explain; the spec
decides. Where the two disagree, the spec is right.

---

md-mesh is made by Alexander Pett, under the
[Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0).

*Explains [spec §1](spec.md#1-what-md-mesh-is). Checked against
draft 5 on 2026-12-20.*
