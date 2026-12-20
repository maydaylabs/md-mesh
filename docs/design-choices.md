# Design choices

The main choices behind md-mesh, and the reasons for them. The spec states
the rules; this page says why they are as they are.

## A spec and its cases, not a program

md-mesh is a written spec and a set of test cases. Programs that read
notes are written in many languages, and no one library can serve them
all, but one set of expected answers can keep them agreeing. A rule
changes in the spec first, then in the cases, then in the code, and where
code and spec disagree, the code is wrong
([Implementing md-mesh](implementing-md-mesh.md)).

## The notes stay as they are

A mesh is a folder of Markdown files, written however their owner writes
them. md-mesh adds no syntax and asks for no change: an Obsidian vault is
already a mesh, and so is a folder of docs linked by relative paths.
md-mesh takes many of its ideas from Obsidian, and reads what Obsidian
writes, but it's its own thing: where its rules depart from Obsidian's,
the spec says so.

## An ambiguous link means neither file

When two notes share a name, a link by that name could mean either.
Obsidian picks one, and nothing shows that a choice was made. md-mesh
won't guess: the link resolves to neither, and every implementation lists
the candidates and reports the clash. A reader, person or agent, sees the
choice rather than a confident wrong answer, and a path from the mesh's
root still finds exactly one note
([Meshes and links](meshes-and-links.md)).

## Links resolve from the index alone

Level 0's rules never look at the disk, only at the list of files in the
mesh. So a client resolves links from a node's index exactly as it would
on the node's own disk, and the node needn't understand links at all.

## Links that leave a mesh are never followed for you

A link may point anywhere on the machine it was written on, and a program
there may open it. md-mesh never reads or follows such a link itself. Over
HTTP it's dead, since it names a file on someone else's machine, and
opening it on the reader's could show a private file or run something.

## Plain HTTP, and nothing new where something exists

No existing protocol was found that does what Level 1 needs, so md-mesh
defines its own, but builds it from HTTP's standards: a well-known address
for discovery, ETags for keeping up, `text/markdown` for notes, Bearer
tokens. A node is an ordinary web server, and reading a mesh needs nothing
installed ([How it compares](how-it-compares.md)).

## A node on the open internet

A node may serve on a private network or on the open internet. Reaching a
node is never enough to read from it: every request carries a token,
except to a mesh the node serves openly.

## Tokens that give nothing away

A node keeps only hashes of its tokens, and logs only their ids. A token
goes in a header, never in an address, which logs and histories keep. A
request for something a token may not read gets `404`, as if it weren't
there, not `403`, so a token can't probe for what else a node holds.
Share links, the one exception, carry their token in the path because
some agents can send nothing else; so they read one mesh, never write,
and end after a day.

## Every address in full

Every address a node gives is complete, with scheme, host and path. Some
agents open only addresses they've been given or found in a page, never
one they've built, and an early test showed a relative link leading
nowhere. For the same reason, the view's list answers with or without its
final slash, rather than redirecting
([Giving a mesh to an agent](giving-a-mesh-to-an-agent.md)).

## An index, a table of contents, and the notes

The core of md-mesh is small: an index, a table of contents, and the notes
themselves, each fetched over plain HTTP when it's needed. There's no
one-page form of a mesh to hand an agent whole. It wouldn't scale to a
large knowledge base, and the point is for a reader to find its way
through the links, reading only what it needs
([The view](the-view.md)).

## MCP is optional

Agents read a mesh over plain HTTP. An MCP server can sit in front of a
mesh, for an agent that for some reason can't follow links, but md-mesh
doesn't depend on one, and it isn't the main way in.

## Whole notes, every write guarded

A client writes a note whole, so the node never needs to understand
what's in it: Markdown, links, or anything an app builds from them. Every
write names the version it replaces, or says the note is new, and a write
that does neither is refused. A person in an editor and an agent over
HTTP may well change the same note, and neither should lose the other's
change unseen ([Writing over HTTP](writing-over-http.md)).

## Agents write; their harness asks

At Level 2, an agent writes as any program does, with a token of its own,
and every write is guarded, so it can't overwrite a change it hasn't
seen. Whether a person approves a write first is left to the agent's
harness: the apps agents run in already ask before they act, and md-mesh
needn't do it again. Readers such as Obsidian see the file change, as
they would if a person had edited it. Proposals, held on the node for a
person to approve, may come later. Who wrote a note, and how far to trust
it, is left to the programs built on md-mesh.

## Public meshes too

A mesh can be private, read with a token; shared for a day, through a
link; or served openly to anyone. Public meshes are likely to be at least
as common as private ones: a project's docs, such as these, are written
for anyone to read.

## A mesh, not a vault

The folder a link resolves in is called a **mesh**. Obsidian calls its
folders vaults, and md-mesh reads them unchanged, but md-mesh isn't tied to
Obsidian, and its own word says so.

*Checked against draft 5 on 2026-12-20.*
