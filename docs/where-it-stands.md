# Where it stands

As of 2026-12-20, with the spec at draft 5.

## Agreed and built

- **Level 0, a mesh on disk,** is agreed, except parts of interpolation.
  Its 56 cases pass in `md-mesh-core`, which doesn't do interpolation yet.
- **Level 1, reading over HTTP,** is proposed, with its main parts agreed:
  serving on a private network or the open internet; links between nodes
  as plain web addresses; links that leave a mesh dead over HTTP; the
  view; share links; full addresses; and public meshes. Its 46 cases pass
  in `md-mesh-node`.
- **Level 2, writing over HTTP,** is proposed. Agreed: agents write as any
  program does, with tokens of their own, and asking a person first is
  left to their harness. Guarded writes of whole notes are built, and
  their 20 cases pass in `md-mesh-node`
  ([Writing over HTTP](writing-over-http.md)).
- **`md-mesh-client`** reads a mesh over HTTP, tested against
  `md-mesh-node`. It reads from one node at a time, and doesn't write yet.
- **The demo and these docs** are served openly by md-mesh's own node,
  at `https://md-mesh.maydaylabs.dev`. An agent has answered questions
  about the demo from a single link
  ([Giving a mesh to an agent](giving-a-mesh-to-an-agent.md)).

## Next

- **An agent writing to a mesh,** tested as reading was
  ([Giving a mesh to an agent](giving-a-mesh-to-an-agent.md)).
- **Writing in `md-mesh-client`.**

## Open questions

- **Interpolation:** where it happens, which folder holds templates, what
  a result looks like, what happens when a value isn't there, how deep
  relations are followed, and cycles. There are no cases for it yet.
- **Big meshes:** whether the index pages or streams, for meshes of tens
  of thousands of files.
- **Changes:** polling the index, as now, or pushing changes to clients.
- **Tokens:** their format, how they're issued, and what counts as one
  program.
- **Blocks:** a link to a block, `#^id`, resolves to its note; whether a
  mesh should find the block itself.
- **Other formats:** attachments are served as they are; whether formats
  such as JSON Canvas need more.
- **A node served under a path,** rather than at the root of its host.
- **Heading links in GitHub's form,** which drops the dot from a numbered
  heading such as `4.6 Tokens`, and so doesn't match md-mesh's rule.
- **Writing more than notes:** attachments, and deleting or renaming
  notes.

## Later

- **Backlinks:** which notes link to a given note. Following a link needs
  only the index; finding what links to a note means reading every note,
  or a node that offers backlinks.
- **Links between nodes in `md-mesh-client`,** so a client follows a link
  to a note on another node it holds a token for.
- **An MCP server that reads a mesh,** for agents that can't follow links.
- **Proposals:** writes held on the node for a person to approve, for
  agents whose harness doesn't ask.
- **Level 0 in TypeScript,** passing the same cases.

*Explains [spec §5](spec.md#5-level-2-writing-proposed). Checked against
draft 5 on 2026-12-20.*
