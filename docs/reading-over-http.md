# Reading over HTTP

Level 1 says how a **node**, a machine on a private network or the open
internet, serves meshes over HTTPS to a **client**: a program, a person or
an agent. Every request carries a token, unless the mesh is public. (§4.1)
[The main parts are agreed](where-it-stands.md), and the rest proposed.

## Discovery

A client starts at one fixed address, `/.well-known/md-mesh`:

```json
{
  "md-mesh": "draft 5",
  "node": "md-mesh-node",
  "meshes": [
    { "name": "demo",
      "base": "https://node.example/m/demo/",
      "index": "https://node.example/m/demo.index.json",
      "view": "https://node.example/view/demo/" }
  ]
}
```

That's the draft the node speaks and, for each mesh the request may read,
the **base** its files are under, its **index** and its
[**view**](the-view.md). Every address a node gives is complete, since
[some agents can open nothing less](giving-a-mesh-to-an-agent.md), and
starts as [its settings](serving-a-mesh.md#settings) say. The spec fixes
none of them, so none can collide with a note's path. (§4.2, §4.11)

## The index

The index lists every file, sorted by path, ignoring case, with the headers
that reading it returns:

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

The **ETag** changes whenever the file does, and the index's own whenever
any entry does. The index is all a client needs to resolve links, since
[Level 0's rules](meshes-and-links.md) never look at the disk, and the node
needn't understand them, except to make the view. (§4.3)

## Reading a file

A file is at its base plus its path, and comes back exactly as stored: a
note as `text/markdown; charset=utf-8`, an attachment as its extension
implies. Anything the index doesn't list gets `404`: a file in a dot-folder,
a path that climbs out with `..`, a symlink that leaves the mesh. (§4.4)

To check its copy, a client sends the ETag back in `If-None-Match`, and gets
`304`, with no body, if it's current. The index works the same way, so
keeping up costs one `304` until something changes, when the new ETags show
what to read again. (§4.5)

## Tokens

A token goes in a header, `Authorization: Bearer <token>`, never in an
address, which logs and browser histories keep. Each program has its own on
each node, to read or write all or part of a mesh (with `md-mesh-node`, all
of it). The node keeps only a hash, logs only an id, and can revoke it.
(§4.6) A token learns nothing beyond what it may read:

| The request | The answer |
|---|---|
| No token, or a bad one: unknown, revoked or expired | `401` |
| A mesh or file the token may not read | `404`, as if it weren't there |
| More than the token allows, such as a write | `403` |
| Too many in a while | `429` |

## Share links

An agent in an ordinary chat can't send a header, only open the addresses
it's given. So a **share link** carries a read token in its path, in front
of any of the node's paths for one mesh:

```text
https://node.example/s/<token>/view/demo/
```

It never writes, lasts a day, and can be revoked sooner. Every address it
serves carries the token too. The node keeps the token out of its log, and
tells browsers not to pass it on (`Referrer-Policy: no-referrer`). But
**it's as good as public:** anyone it reaches, and any service it passes
through, can read the mesh. Share only one that could be public. (§4.10)

## Public meshes

A node may serve a mesh **openly**, as a website is served: a project's
docs, such as these. Anyone may read it, at addresses that never expire. The
node's other meshes still need a token. A bad token gets `401`, even here,
and a good one reads the public meshes too. Writing is never public. (§4.12)

## Links between nodes

A note links to one on another node with a plain web address:
`[their plan](https://other.example/m/notes/Plan.md)`. A client with a token
for that node opens it itself, and sends any other address to the browser.
Wikilinks stay inside one mesh. (§4.7)

## Links that leave a mesh

A path that climbs out of its mesh, or a `file:` address, names a file on
the node's machine. On the reader's, it could show a private file or run
something. So it's **dead**: never opened, embedded or followed, and shown
as an unresolved link is. (§4.8)

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed). Checked
against draft 5 on 2026-12-23.*
