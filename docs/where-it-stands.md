# Where it stands

What's agreed, built, next and open, on 2026-12-23, with the spec at draft 5.

- **Agreed:** Level 0, but for parts of interpolation; at Level 1, serving
  on private networks or the open internet, links between nodes, dead links,
  the view, share links, full addresses and public meshes; at Level 2, that
  agents write as any program does, and that their apps ask a person first.
- **Built:** everything but interpolation. `md-mesh-client` reads from one
  node at a time, and doesn't write yet.
- **Next:** an agent given a task that needs writing, and writing in
  `md-mesh-client`.

## Open questions

- **Interpolation:** where it happens, which folder holds templates, what a
  result looks like, missing values, how deep relations go, and cycles. It
  has no cases yet.
- **Big meshes:** should the index page or stream, for tens of thousands of
  files?
- **Changes:** should a node push them, rather than clients polling the
  index?
- **Tokens:** their format, how they're issued, and what counts as one
  program.
- **Blocks:** a link to one, `#^id`, finds its note. Should it find the
  block?
- **Other formats:** does JSON Canvas, say, need more than serving as it is?
- **Paths:** should a node work under one, not only at its host's root?
- **Numbered headings:** GitHub's link to `4.6 Tokens` drops the dot, so
  doesn't match.
- **Writing attachments,** and deleting or renaming notes.

## Later

- **Backlinks,** which mean reading every note, or a node that offers them.
- **Following links between nodes** in `md-mesh-client`.
- **An MCP server** that reads a mesh.
- **Proposals:** writes held for a person to approve, for agents whose apps
  don't ask.
- **Level 0 in TypeScript.**

*Explains [spec §5](spec.md#5-level-2-writing-proposed). Checked against
draft 5 on 2026-12-23.*
