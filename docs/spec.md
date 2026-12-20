# md-mesh: draft 5

**Draft 5, 2026-12-20:** writing over HTTP: guarded `PUT`s of whole notes,
with their cases (§5.4, §6).
**Draft 4, 2026-12-20:** a node may serve a mesh openly, to anyone, with no
token (§4.12). Agents write with tokens of their own, and proposals are
left for later (§5.3).
**Draft 3, 2026-12-20:** the folder a link resolves in is a **mesh**, not a
vault, in the text and on the wire (§2, §4.2, §4.3).
**Draft 2, 2026-12-18:** every address a node gives is a full URL (§4.11).
**Draft 1, 2026-12-15:** Pett went through Level 0 (§3) rule by rule. Levels 1
and 2 are Claude's recommendations, marked **Proposed**, except where a
section says Pett agreed. Why the main rules are as they are is in
[Design choices](design-choices.md), and what is still open is in
[Where it stands](where-it-stands.md).

The version changes whenever an expected answer in `fixtures/cases.json` or
`fixtures/cases-level-1.json` changes, so an implementation can say which
version it passes.

Copyright 2026 Alexander Pett, under the
[Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0).

## 1. What md-mesh is

A mesh of Markdown notes, linked by wikilinks, read from disk or over HTTP.
Applications are built on it, as sites are built on the web: Amber, Chainsaw,
Parachord and PressNet.

md-mesh is **this spec and its test**, `fixtures/cases.json`. Every
implementation passes the test, so they all resolve the same link to the same
note. Where an implementation and the spec disagree, the implementation is
wrong. `md-mesh-core`, in this repo, is the reference implementation, in Rust
(§6).

md-mesh is inspired by Obsidian and aims to be compatible with it, but it is
its own thing. Where it departs from Obsidian, the rule says so.

The levels:

| Level | What | Status |
|---|---|---|
| 0 | A mesh on disk: finding notes, resolving links and interpolations | Agreed, except parts of interpolation (§3.11) |
| 1 | Reading notes over HTTP from another machine, with a token or openly | Proposed |
| 2 | Writing over HTTP, guarded, by programs and agents alike | Proposed |

Out of scope:

- **How a note looks:** which files show inline, highlights, line breaks,
  themes, how deep embeds nest, and how a missing or ambiguous link is drawn.
  These are each application's choice. md-mesh says only what a link or an
  embed points at.
- **Who wrote a note and how far to trust it.** That is Parachord's.

## 2. Terms

- **Note:** a `.md` file, UTF-8.
- **Attachment:** any other file in a mesh: images, PDFs, `.canvas` files.
- **Mesh:** a folder of notes and attachments (§3.1).
- **Link:** a wikilink (§3.5) or a Markdown link (§3.6) in a note. An embed is
  a link too (§3.8).
- **Resolving** a link: finding the file in the mesh it names. A link
  resolves to a note or an attachment; or to nothing (**unresolved**); or to
  more than one file (**ambiguous**, §3.4); or it isn't md-mesh's to resolve
  (**external**, §3.6).
- **Node:** a machine serving one or more meshes over HTTP (Level 1).
- **Public mesh:** a mesh a node serves to anyone, with no token (§4.12).
- **Client:** a program that reads a mesh: Amber, an agent, a build.

## 3. Level 0: a mesh on disk

`fixtures/cases.json` is the test of this section. Each case names the
section it tests. The spec and the cases change together.

### 3.1 The mesh root

The mesh holding a note is the nearest folder above it that holds a `.mesh/`
folder or an `.obsidian/` folder. Without either, it is the note's own folder,
so a README in a code repository can still link to the notes beside it.

`.mesh/` is md-mesh's own marker. `.obsidian/` counts too, so an Obsidian
vault needs no change. What goes inside `.mesh/` isn't specified yet.

### 3.2 What is in a mesh

Every file under the root, except dot-files and anything in a dot-folder
(`.mesh`, `.obsidian`, `.git`, `.trash`). Symlinked files are followed, but
symlinked folders aren't, so indexing can never loop. Notes are the `.md`
files; everything else is an attachment.

md-mesh sets no limits on the size of a mesh. A client may set its own, such
as folders it skips; a link into what it skips doesn't resolve for it.

### 3.3 Names

A link names a note or an attachment in its mesh by:

- its name: `[[Plan]]`
- a path from the mesh root: `[[Projects/Plan]]`
- the end of a path: `[[Projects/Plan]]` also matches
  `deep/down/Projects/Plan.md`, unless a path from the root matches

A note's name is its file name without `.md`, which a link may leave off or
keep: `[[Plan]]`, `[[Plan.md]]`. An attachment's name is its whole file name:
`![[pixel.png]]`. A target is tried as a note first, then as an attachment.
Names and paths are compared ignoring case.

### 3.4 Names are unique

A mesh may not hold two notes with the same name, or two attachments with
the same file name. A note never clashes with an attachment: `Plan.md` and
`Plan.pdf` are fine. Since paths are compared ignoring case, `P/Notes.md` and
`P/notes.md`, which a case-sensitive disk allows, clash too.

A mesh that breaks the rule can still be read:

- Every implementation reports the clashing names, each with its files.
- A link whose target fits more than one file is **ambiguous**: a bare name
  that clashes, or the end of a path that more than one file's path ends
  with. It resolves to no file, and lists the candidates, sorted by lowercase
  path.
- A path from the mesh root still resolves, and so does the end of a path
  that only one file's path ends with.
- A write that would create a clash is refused (§5.1).

**Departs from Obsidian**, which allows clashing names and picks one. In
md-mesh, a link that could mean two files means neither.

### 3.5 Wikilinks

`[[target#heading|alias]]`:

- The **target** names a note or an attachment in the same mesh (§3.3),
  never a file outside it. An empty target, as in `[[#heading]]`, is the note
  the link is in.
- The **heading** names a heading in that note (§3.7). `#^id` names a block,
  not a heading, and the link resolves to the note. Blocks aren't specified
  yet.
- The **alias** is the link's text. Without one, the text is the target as
  written, with headings joined by ` > `: `[[Plan#Next steps]]` reads
  "Plan > Next steps". In an embed, an alias can be a size instead (§3.8).
- In a table, the bar is written `\|`, so the table isn't split:
  `[[Ideas\|alias]]`.
- A wikilink can't be empty, or hold `[` or a line break: `[[note|[x]]]` isn't
  a link.
- A link to a note that doesn't exist is **unresolved**. It stays a link, to
  its name. A link whose name clashes is **ambiguous** (§3.4).

### 3.6 Markdown links

`[text](destination)` and `![alt](destination)`. Reference links count too:
`[text][ref]`, `[ref][]` and `[ref]`, with `[ref]: destination` elsewhere in
the note, and `![alt][ref]` for an image.

- The reference is the link; its definition isn't one. When two definitions
  have the same label, the first counts.
- `[[Plan]]` is always a wikilink, even in a note that defines `[plan]:`.
- An empty destination, `[text]()`, names nothing, so it isn't a link.

A destination is a URL or a path:

- **A URL** has a scheme (`https:`, `mailto:`, `file:`) or starts with `//`.
  A single letter before the colon is a Windows drive, so `C:/notes/x.md` is a
  path. A bare URL in the text (`https://example.com`) is a link too, as
  GitHub-flavoured Markdown makes it. A URL is **external**: md-mesh never
  resolves it.
- **A path** is percent-decoded (`Plan.md#Next%20steps`), and so is the
  heading after its `#`. `#^id` names a block (§3.5).

A path is looked up in the mesh's index, never on the disk, so it resolves
the same way over HTTP (§4.3). Each path is tried with `.md` added first, so
`[x](Projects/Plan)` finds `Projects/Plan.md`. A relative path is tried:

1. from the note's own folder, with `.` and `..` worked out;
2. from the mesh root;
3. by name, as a wikilink's target is (§3.3).

Obsidian writes these links relative to the note, from the root, or as the
shortest unique name, depending on a setting, so one mesh can hold all
three.

An absolute path is the file at that path, if the path is inside the mesh.
Otherwise it is tried from the mesh root, as GitHub reads a leading `/`.

**A path that leaves the mesh** is external, like a URL: a relative path
that climbs out of the mesh from the note's folder, or an absolute path
outside the mesh that names nothing from the root. md-mesh never reads,
embeds or follows it, for an agent or anyone else. A client may open it
itself, on the machine the note is on; over HTTP it is dead (§4.8).

### 3.7 Headings and sections

A heading counts wherever it is, in a quote or a list too, but not in code.
It is compared without its formatting: `## My *Heading*` has the text "My
Heading".

A link's heading matches a note's heading when the two are the same once
**folded**: lowercased, with each run of whitespace, `-`, `_` and the
characters `` ! " # $ % & ( ) * + , . / : ; < = > ? @ [ \ ] ^ ` { | } ~ ``
made one space, and trimmed. So `[[note#My heading]]`,
`[x](note.md#my-heading)` and `## My Heading` all match, and so do
`[[note#Step 2 build]]` and `## Step 2: build`.

**Departs from Obsidian** a little: Obsidian folds the same characters except
`-` and `_`. md-mesh folds those too, so that a GitHub-style anchor
(`#my-heading`) and a heading in `_italics_` match.

A link may name a heading by its **path**: `[[note#Part#Subpart]]`. It is
matched as Obsidian matches it. Going through the note's headings in order,
each part of the path is the first heading after the previous part's that
matches it and is deeper than it. A part needn't sit inside the one before:
in a note with `## C`, `## D` and `### Under D`, the path `C#Under D` finds
`Under D`. Empty parts, as in `A##B`, are skipped. A heading with no path is
the first heading that matches it.

A **section** is a heading and everything after it, up to the next heading at
the same level or above.

### 3.8 Embeds

An embed is a link with `!` before it: `![[note]]`, `![alt](path)`.

- `![[note]]` embeds the note's body: everything after its front matter.
- `![[note#heading]]` embeds that section (§3.7).
- `![[file]]` embeds an attachment.
- An alias that is a number is a size: `![[image.png|300]]` gives a width,
  and `![[image.png|300x200]]` a width and a height. Any other alias is the
  embed's text.
- An embed of a note or a heading that doesn't exist is **missing**. An embed
  whose name clashes is **ambiguous** (§3.4).

### 3.9 What is never a link

Text inside inline code, code blocks, HTML, maths blocks (`$$`), and another
link's text or destination. `` `[[Ideas]]` `` stays literal, and so does the
wikilink in `[see [[Ideas]]](Plan.md)`: that is one link, to `Plan.md`.

Inline maths (`$…$`) isn't recognised, so a link inside it is still a link.

### 3.10 Front matter

A `---` line at the very top of a note, closed by a `---` or `...` line,
optionally after a byte-order mark. If the closing line is missing, there is no
front matter. The note's body is everything after it.

Its contents are YAML (Obsidian's "properties"), read with YAML 1.2's core
schema, whose values have only JSON's types: text, numbers, `true` and
`false`, `null`, lists and maps. A date (`2026-12-13`) and `yes` stay text.

### 3.11 Interpolation

**Partly settled.** Parachord's graph code is where the rest starts. Settled
so far:

- `{{note.property}}` reads a property from a note's front matter. The part
  before the first `.` names the note, as a wikilink's target does (§3.3), so
  a name that clashes is ambiguous (§3.4). The rest is a path of properties.
- A property whose value is a wikilink is a **relation**:
  `gpu: "[[RTX_3070]]"`. Extending the path follows it:
  `{{server.gpu.vram_mib}}` reads `vram_mib` from the note `RTX_3070`. md-mesh
  has no other syntax for relations.
- A resolved value carries no authority. That is Parachord's to add (§1).
- Nothing inside code is interpolated: `` `{{x.y}}` `` stays as written.
- Nothing is interpolated inside the mesh's templates folder, where
  Obsidian's core Templates plugin uses `{{title}}`, `{{date}}` and
  `{{time}}`.

Still open ([Where it stands](where-it-stands.md)): where interpolation
happens, which folder is the templates folder, the shape of a result, the
results for absence, the depth cap and cycles. There are no cases for interpolation yet.

## 4. Level 1: reading over HTTP (Proposed)

### 4.1 Where a node serves

**Agreed with Pett:** md-mesh isn't only for a tailnet. A node serves over
HTTPS, on a tailnet or on the open internet. On a tailnet it can use the
tailnet's names and certificates (`tailscale serve`, MagicDNS). Either way,
every request carries a token (§4.6), except to read a public mesh (§4.12):
reaching a node isn't enough to read from it.

### 4.2 Discovery

`GET /.well-known/md-mesh` (RFC 8615) returns JSON. It names the node, the spec
version it speaks, and its meshes. For each mesh it gives where its files are
served, where its index is, and where its view is (§4.9), each as a full URL
(§4.11). They are given here, not fixed by the spec, so they can't collide
with a note's path. It lists only the meshes the request may read: its
token's, and the public ones (§4.12).

```json
{
  "md-mesh": "draft 5",
  "node": "demo",
  "meshes": [
    { "name": "example",
      "base": "https://node.example/m/example/",
      "index": "https://node.example/m/example.index.json",
      "view": "https://node.example/view/example/" }
  ]
}
```

### 4.3 The index

`GET <index>` returns the mesh's index as JSON (`application/json`): every
note and attachment (§3.2), sorted by lowercase path, then as written. Each
entry gives the file's mesh-relative path, its full URL (§4.11), and the
headers a `GET` of the file returns.

```json
{
  "mesh": "example",
  "files": [
    { "path": "Ideas.md", "url": "https://node.example/m/example/Ideas.md",
      "Content-Type": "text/markdown; charset=utf-8", "Content-Length": 21,
      "Last-Modified": "Sat, 12 Dec 2026 06:18:00 GMT", "ETag": "\"5d41402a\"" }
  ]
}
```

The index has an ETag of its own, which changes whenever an entry does.

A client resolves links from the index with the Level 0 rules, which never
read the disk (§3.6). Resolution then works the same on disk and over HTTP,
and the node needs no Level 0 of its own, except for the view (§4.9).

### 4.4 Reading

`GET <base><path>` returns the file as stored. Notes are sent as
`text/markdown; charset=utf-8` (RFC 7763), with an `ETag` and a
`Last-Modified` header. A request with `If-None-Match` gets a `304` when the
file hasn't changed (RFC 9110). An attachment's `Content-Type` comes from its
extension, or is `application/octet-stream`.

A node serves only the files in its index. Any other path gets `404`, however
it is written: in a dot-folder, climbing out with `..` (percent-encoded or
not), or simply not there. A symlinked file that points outside the mesh is
left out of the index, so it is never served.

### 4.5 Changes

A client polls the index with `If-None-Match`, which costs one `304` when
nothing has changed. Pushing changes (server-sent events) is a later
question.

### 4.6 Tokens

- They are sent in the header, `Authorization: Bearer <token>` (RFC 6750), and
  never in a URL, except in a share link (§4.10).
- There is one token per program per node, scoped to read or write, and to
  path prefixes. A token that may write may read too.
- The node stores only a hash of each token. A token can be revoked.
- Every request is logged with the token's id, never the token itself.
- A missing or bad token gets `401`, except that a public mesh needs no
  token (§4.12). Anything the token may not read, such as another mesh,
  gets `404`, as if it weren't there, so a token learns nothing beyond what
  it may read. A token that may read something but asks to do more, such
  as write, gets `403`.
- A node limits how many requests a token, or an address without one, can
  make in a while, and answers `429` beyond that.

### 4.7 Links between nodes

**Agreed with Pett.** A note links to a note on another node with a plain
`https://` URL in a Markdown link. md-mesh has no scheme of its own. A client
that holds a token for that node opens the note itself, and sends any other
URL to the browser. Wikilinks stay inside one mesh.

### 4.8 Links that leave a mesh are dead over HTTP

**Agreed with Pett.** In a note read from another machine, a path that leaves
its mesh (§3.6), and any `file:` URL, is **dead**: never opened, embedded or
followed. A client shows it as it shows an unresolved link. Such a path names
a file on the other machine, and opening it locally could run something or
show a private file.

### 4.9 The view

**Agreed with Pett.** A client that can only follow links, such as ChatGPT in
an ordinary chat, would have to work out each wikilink by the rules, and may
not be able to open an address it builds. So a node also serves each mesh
as a **view**: its notes with their links already resolved, to browse like a
small website.

`GET <view>` lists the mesh's notes, in the manner of `llms.txt`: a heading
with the mesh's name, then a line for each note, in the index's order, with
its path without `.md` linked to its view:
`- [Projects/Plan](https://node.example/view/example/Projects/Plan.md)`. The
view's own address works without its final `/` too, since some clients drop
it.

`GET <view><path>` returns the note at `<path>`, as
`text/markdown; charset=utf-8`, with each link (§3.5, §3.6) replaced where it
stands. Everything else, front matter and code included, stays as written.

| The link | Becomes |
|---|---|
| Resolves to a note or an attachment | `[label](url)` |
| An embed | The same, without its `!` |
| Ambiguous (§3.4) | `label (ambiguous: [a](url), [b](url))`, each candidate named by its path, without `.md` for a note |
| Unresolved, or dead (§4.8) | `label`, as plain text |
| A URL other than `file:` | Unchanged |

The label is the link's text (§3.5, §3.6). A url is the target's full
address in the view (§4.11), percent-encoded, with the link's heading after
`#`: `[[Ideas#Some idea]]` becomes
`[Ideas > Some idea](https://node.example/view/example/Ideas.md#Some%20idea)`.

`GET <view><path>` for an attachment returns it as stored, so the view's links
never leave the view. Any other path gets `404`.

The view is made from the files and the index, which stay as they are. To
make it, the node resolves links with the Level 0 rules, as any client does.

### 4.10 Share links

**Agreed with Pett.** A client that can't send a token in a header, such as
ChatGPT in an ordinary chat, can be given a **share link**: a read token
carried in the link's path. Any of a node's addresses for one mesh, with
`/s/<token>` in front, is a share link: `https://<node>/s/<token>/view/example/`
opens that mesh's view.

- A share link reads one mesh, and never writes.
- It lasts one day, and can be revoked sooner. Its token is stored as a hash
  and logged by its id, like any other.
- Every address in what it serves carries its `/s/<token>` (§4.11), so
  following one keeps the token.
- The node answers with `Referrer-Policy: no-referrer`, so the link isn't
  passed on to other sites, and leaves the token out of the paths it logs.
- An expired, revoked or unknown share link gets `401`, and so does a header
  token put in a share link's place. A share link used for another mesh
  gets `404` (§4.6).
- **A share link is as good as public:** anyone it reaches, and any service it
  passes through, can read the mesh. Share only a mesh that could be
  public. The first is a made-up demo mesh.

### 4.11 Full addresses

**Agreed with Pett.** Every address a node gives, in discovery, in the index
and in the view, is a full URL, scheme and host and path, so a client can
open it as it stands, without working one out. Some clients may open only an
address they were given or found in a page, never one they build: Claude's
web fetch, for one (tested 2026-12-18). To them a relative link or a bare
path leads nowhere.

- A node knows the address it is reached at. Behind a proxy it is set, not
  guessed from the request.
- An address given through a share link carries the link's `/s/<token>`
  (§4.10).

### 4.12 Public meshes

**Agreed with Pett:** a node may serve a mesh **openly**, as a website is
served, so anyone may read it with no token. A project's docs are the
first case. Every other mesh on the node keeps its tokens.

- A request with no token may read a public mesh: its files, its index and
  its view. Anything else it asks for gets `401`, as before (§4.6), so it
  learns nothing about what else the node holds. Within a public mesh, a
  path that isn't there gets `404`.
- Without a token, discovery lists the public meshes, and a node with none
  answers `401`. With a token, discovery lists the token's meshes and the
  public ones. Through a share link, it lists only the link's mesh, the
  one mesh a share link reads (§4.10).
- A token that is sent is checked, even to read a public mesh: a bad one
  gets `401`. A good one reads the public meshes as well as its own.
- Reading a mesh may be public; writing it never is (§5).

## 5. Level 2: writing (Proposed)

### 5.1 Guarded writes

A write happens only if the file is unchanged since the writer read it, so
it never overwrites a change it hasn't seen.

- On disk: the file must still hold exactly the text the writer read. Then
  the new text is written to a temporary file beside it and moved over it,
  so nothing ever reads half a file. Amber's `amber-core/src/write.rs` does
  this.
- Over HTTP: as §5.4 says.
- Creating or renaming a file whose name would clash with another (§3.4) is
  refused.

### 5.2 The node stays simple

A client reads the file, makes its change and writes the whole file back. The
node never needs to understand Markdown or know what a Kanban board is.

### 5.3 Agents write as any client does

**Agreed with Pett:** an agent writes with a write token of its own, and
its writes are guarded like any other (§5.1). Whether a person approves a
write first is left to the agent's harness, since the apps agents run in
already ask before they act. Readers of the mesh, such as Obsidian, see a
written file as they see any other change. Proposals, which would wait on
the node for a person to approve, are left for later.

### 5.4 Writing over HTTP

`PUT <base><path>` writes a note: the request's body is its whole new
text, in UTF-8. A body that isn't UTF-8 gets `400`.

- Every write is guarded (§5.1). `If-Match: <etag>` replaces the note only
  if its ETag is still that one, and `If-None-Match: *` creates it only if
  nothing is at that path. If the condition fails, the node answers `412`.
  A `PUT` with neither header gets `428`.
- The node answers `201` when it creates the note and `204` when it
  replaces it, each with the note's new `ETag`, so the writer can write
  again without reading first.
- A write needs a token that may write to the mesh (§4.6). None gets `401`,
  even for a public mesh; a read token or a share link gets `403`; a token
  for a mesh it may not read gets `404`.
- Only notes are written, for now: a `PUT` of any other file in the mesh,
  or of an address that isn't in a mesh's base, gets `405`.
- A path in a dot-folder, or one that climbs out of the mesh or through a
  symlinked folder, is never written: `404`, as for reading (§4.4).
  Missing folders on the way to a new note are made.
- If something other than a plain file is at the path, such as a symlink,
  the node answers `409` and changes nothing.
- A note whose name would clash with another's (§3.4) isn't created: `409`.
- A node may set the largest note it takes, and answer `413` beyond it.
- The new text goes to a temporary file beside the note, which is then
  moved into place, so nothing ever reads half a note.

## 6. Conformance

- `fixtures/` holds four made-up meshes: `vault/` (marked with `.obsidian/`),
  `mesh/` (marked with `.mesh/`), `plain/` (no marker) and `escape/`, which
  holds a symlink that leaves it. Never copy a real note into them.
- `fixtures/cases.json` holds the expected answers to Level 0. Its `version` is
  this spec's, and each case names the section it tests. Each implementation
  runs every case in its own language.
- `md-mesh-core` passes all 56 cases of draft 5, with the runner in
  `crates/md-mesh-core/tests/cases.rs`. The runner also fails when a case names
  a section this spec doesn't have, or when the two versions differ.
- Amber uses `md-mesh-core`, and its tests read these fixtures, so a change
  here can break Amber's tests.
- `fixtures/cases-level-1.json` holds the expected answers to Level 1, against
  the same fixtures. `md-mesh-node` runs them, with the runner in
  `crates/md-mesh-node/tests/cases.rs`, and passes them all.
- `fixtures/cases-level-2.json` holds the expected answers to Level 2, each
  run against a fresh copy of the fixtures, since writing changes them.
  `md-mesh-node` runs them, with the runner in
  `crates/md-mesh-node/tests/cases_level_2.rs`, and passes them all.

## 7. Prior art

Pieces reused rather than reinvented. A search for a protocol that already
does Level 1 found none that fits (2026-12-17), so md-mesh builds its own,
following HTTP's standards for the plumbing.

| What | Where it fits |
|---|---|
| Well-known URIs (RFC 8615) | Discovery (§4.2) |
| HTTP conditional requests: ETag, `If-None-Match`, `If-Match` (RFC 9110) | Change checks (§4.4) and guarded writes (§5.1) |
| `text/markdown` (RFC 7763) | The media type for notes |
| Bearer tokens (RFC 6750) | Sending tokens (§4.6) |
| remoteStorage, an expired IETF draft | A reference for file listings, conditional requests and scoped tokens |
| `llms.txt` | The view's list of notes (§4.9) |
| MCP resources | How agents might reach a mesh later, through an MCP server that is a client of it |
| Tailscale MagicDNS and `serve` | Names and HTTPS on a tailnet (§4.1) |
| JSON Canvas | Obsidian's `.canvas` files (Amber has shelved them) |
