# Reading over HTTP

Level 1 of md-mesh says how a machine serves a mesh over plain HTTP, so a
program, a person or an agent on another machine can read it. The machine
is a **node**, and whatever reads from it is a **client**. Level 1 is
proposed: its main parts are agreed, and the rest may still change. The
rules are in [the spec, §4](spec.md#4-level-1-reading-over-http-proposed).

## A node

A node serves one or more meshes over HTTPS, on a private network or on
the open internet. Either way, reaching a node isn't enough to read from
it: every request carries a token (§4.1), except to read a mesh the node
serves openly (Public meshes, below).

At Level 1 a node only reads: it serves the files as they are. Writing
is Level 2 ([Writing over HTTP](writing-over-http.md)).

## Discovery

A client starts by asking the node what it serves, at one fixed address,
`/.well-known/md-mesh`. A node serving the demo answers, laid out for
reading:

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

It names the draft of the spec the node speaks, and gives three addresses
for each mesh: the **base**, under which its files are served; its
**index**; and its **view** ([The view](the-view.md)). The spec fixes only
discovery's own address. The rest are whatever the node says here, so a
client takes them from discovery rather than building them, and a note's
path can never collide with one. Discovery lists only the meshes the
request may read: its token's, and the public ones. (§4.2)

## The index

The index lists every file in the mesh, notes and attachments, sorted by
path, ignoring case. Each entry gives the file's path in the mesh, its full
address, and the headers that reading it returns: its type, size, date and
**ETag**, a tag that changes whenever the file does. The front page shows
one entry ([What is md-mesh?](README.md)). The index has an ETag of its
own, which changes whenever any entry does. (§4.3)

The index is all a client needs to resolve links. Level 0's rules never
look at the disk, only at the list of files, so a client applies them to
the index and gets the same answers as on the node's own disk
([Meshes and links](meshes-and-links.md)). The node needn't understand
links at all, except to make the view.

## Reading a file

A file is read at its base and its path:
`https://node.example/m/demo/Crops/Runner%20beans.md`. It comes back
exactly as stored. A note is sent as `text/markdown; charset=utf-8`, the
standard type for Markdown (RFC 7763), and an attachment with the type its
extension implies, such as `image/svg+xml`. (§4.4)

A client that already holds a copy sends its ETag back, in an
`If-None-Match` header. If the file hasn't changed, the node answers `304
Not Modified`, with no body: the same caching browsers use (RFC 9110).

A node serves only the files its index lists. Anything else gets `404`,
however it's asked for: a file in a dot-folder such as `.git`, a path that
climbs out with `..`, or a file that isn't there. A symlinked file that
points outside the mesh is left out of the index, so it's never served.

## Keeping up with changes

A client keeps up by asking for the index again, with the index's ETag in
`If-None-Match`. While nothing has changed, each check costs one `304`.
When something has, the new index shows which files' ETags changed, and
the client reads only those. Pushing changes to clients is a question for
later. (§4.5)

## Tokens

A token goes in a header, `Authorization: Bearer <token>`, the standard way
(RFC 6750). It never goes in an address, where logs and browser histories
would keep it, except in a share link (below). A token in a query string,
such as `?token=…`, counts for nothing.

- **One token for each program on each node,** allowed to read or write,
  in all of a mesh or part of it. `md-mesh-node` issues tokens that read,
  or read and write, one whole mesh.
- **The node keeps only a hash** of each token, and any token can be
  revoked.
- **Every request is logged with the token's id,** never the token.

The answers are chosen so a token learns nothing beyond what it may read
(§4.6):

| The request | The answer |
|---|---|
| No token, for a mesh that isn't public; or a token that's unknown, revoked or expired | `401` |
| For a mesh or a file the token may not read | `404`, as if it weren't there |
| For more than the token allows, such as a write | `403` |
| Too many requests in a while | `429` |

## Share links

Some clients can't send a header: an AI agent in an ordinary chat can only
open the addresses it's given. For them there are **share links**, which
carry a read token in the path. Any of a node's addresses for a mesh, with
`/s/<token>` in front of its path, is a share link:

```text
https://node.example/s/<token>/view/demo/
```

- A share link reads one mesh, and never writes.
- It lasts a day, and can be revoked sooner.
- Every address in what it serves carries its `/s/<token>`, so following
  a link keeps the token.
- The node tells browsers not to pass the link on to other sites
  (`Referrer-Policy: no-referrer`), and leaves the token out of its log.

A share link is as good as public: anyone it reaches, and any service it
passes through, can read the mesh. Share only a mesh that could be public.
(§4.10)

## Public meshes

A node may serve a mesh **openly**, as a website is served: anyone may
read it with no token, at addresses that never expire. A project's docs
are the obvious case, these among them. Every other mesh on the node keeps
its tokens.

- With no token, a request may read a public mesh's files, its index and
  its view. Anything else gets `401`, as before, so it learns nothing about
  the node's other meshes.
- A token that is sent is still checked: a bad one gets `401`, even for a
  public mesh. A good one reads the public meshes as well as its own.
- Reading may be public; writing never is.

(§4.12)

## Links between nodes

A note links to a note on another node with a plain web address, in a
Markdown link: `[their plan](https://other.example/m/notes/Plan.md)`.
md-mesh has no address scheme of its own. A client that holds a token for
that node opens the note itself, and sends any other address to the
browser. Wikilinks stay inside one mesh. (§4.7)

## Links that leave a mesh

A path that climbs out of its mesh, such as
`../../old-drive/minutes.md`, and any `file:` address, name a file on the
node's machine, not the reader's. Opened on the reader's machine, such a
path could show a private file or run something. So over HTTP the link is
**dead**: never opened, embedded or followed, and shown as an unresolved
link would be. (§4.8)

## Full addresses

Every address a node gives, in discovery, the index and the view, is a
full address, with scheme, host and path, so a client can open it as it
stands. Some agents open only addresses they've been given or found in a
page, never one they work out, and to them a relative link leads nowhere.
A node is told the address it's reached at, in its settings, rather than
guessing it from each request. (§4.11)

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed). Checked
against draft 5 on 2026-12-20.*
