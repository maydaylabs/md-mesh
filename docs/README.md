# What is md-mesh?

md-mesh is a small, open standard for folders of linked Markdown notes. It
says which file each link means, so every program agrees, and how to serve
the folder over plain HTTP, so a person or an AI agent can read it from one
link, with nothing to install, and write to it with a token.

Such a folder is a **mesh**. An Obsidian vault is one, and so are these
docs. Meshes link to each other as websites do, with plain web addresses.

## In one example

The demo is a made-up allotment society's notebook. One note says:

```markdown
Grown on [[Plot 7]], in [its clay](../Plots/Plot%207.md#Soil).
```

One link is a name, the other a path. A **node**, a machine serving the
mesh, gives programs an **index** of its files, and everyone else a
**view**, whose links are all full addresses, here at `node.example`:

```markdown
Grown on [Plot 7](https://node.example/view/demo/Plots/Plot%207.md), in [its clay](https://node.example/view/demo/Plots/Plot%207.md#Soil).
```

An agent can follow those knowing nothing about md-mesh. Given one link to
the demo and four questions, Claude read nine pages in 19 seconds and
[answered them all](giving-a-mesh-to-an-agent.md). Try your own agent on
[the demo](https://md-mesh.maydaylabs.dev/view/demo/) or
[these docs](https://md-mesh.maydaylabs.dev/view/docs/README.md).

## The three levels

| Level | What it covers | Status in draft 5 | Test cases |
|---|---|---|---|
| 0 | [Which file each link means](meshes-and-links.md) | Agreed, except parts of interpolation | 56 |
| 1 | [Reading over HTTP](reading-over-http.md) | Proposed, parts agreed | 46 |
| 2 | [Writing over HTTP](writing-over-http.md) | Proposed, parts agreed | 20 |

md-mesh is a spec, these cases, which every implementation must pass, and
[reference code](implementing-md-mesh.md#the-reference-code) in Rust.

## Read on

The idea:

- [Why md-mesh](why-md-mesh.md)
- [Meshes and links](meshes-and-links.md)
- [Reading over HTTP](reading-over-http.md)
- [The view](the-view.md)
- [Writing over HTTP](writing-over-http.md)

Using it:

- [Try it](try-it.md)
- [Serving a mesh](serving-a-mesh.md)
- [Giving a mesh to an agent](giving-a-mesh-to-an-agent.md)
- [Implementing md-mesh](implementing-md-mesh.md)

Background:

- [How it compares](how-it-compares.md) with MCP and others
- [Design choices](design-choices.md)
- [Where it stands](where-it-stands.md), and what's next
- [Glossary](glossary.md)

These docs explain, but [the spec](spec.md) decides.

---

md-mesh is made by Alexander Pett, under the [Apache License, Version
2.0](https://www.apache.org/licenses/LICENSE-2.0).

*Explains [spec §1](spec.md#1-what-md-mesh-is). Checked against draft 5 on
2026-12-23.*
