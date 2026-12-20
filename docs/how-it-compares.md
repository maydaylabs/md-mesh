# How it compares

md-mesh reuses what it can, and builds its own only where nothing else
fits. This page sets it beside the things nearest to it: what it takes
from each, and where it differs. The spec's own list is in
[§7](spec.md#7-prior-art).

## HTTP's own standards

The plumbing is existing standards, which every language's HTTP library
already speaks:

- **Well-known addresses** (RFC 8615) for discovery, at
  `/.well-known/md-mesh`;
- **ETags and conditional requests** (RFC 9110), for keeping a copy up to
  date, and for guarded writes at Level 2;
- **`text/markdown`** (RFC 7763), the media type for notes;
- **Bearer tokens** (RFC 6750), for sending a token in a header.

What md-mesh adds on top is its own: the rules for links, the index, what
tokens allow, and the view.

## MCP

The Model Context Protocol connects AI agents to tools and data. An MCP
server can offer **resources**, such as files, for an agent to read, and
many MCP servers already let an agent read a folder of Markdown notes and
follow its links, some of them over the internet.

md-mesh works at a different layer. MCP says how an agent talks to a
server; md-mesh says what's in the folder, which file each link means, and
how the folder is served over plain HTTP. As far as we've found, each MCP
server for notes reads links its own way, with no shared rules or tests.
The two fit together: an MCP server can be a client of a mesh, for agents
that can't follow links themselves.

## llms.txt

[`llms.txt`](https://llmstxt.org) is a convention for giving AI agents a
site's contents as Markdown: a file at a known address, with a title, a
summary and lists of links. The view's list of notes follows its manner
([The view](the-view.md)). md-mesh adds the rules for the links inside
the notes, and an index for programs.

## WebDAV

WebDAV extends HTTP with methods for managing files on a server: listing
folders, moving, copying and locking. md-mesh needs much less: plain `GET`
for reading, and for writing, at Level 2, `PUT` with HTTP's ordinary
conditional headers. A mesh's index is one JSON file, fetched like any
other, rather than a folder listing. WebDAV knows nothing of links between
the files.

## Solid

Solid keeps each person's data in a store of their own, a pod, as linked
data, and lets them decide which apps may read and write it. It aims far
wider than md-mesh, at all of a person's data, in a model of its own.
md-mesh keeps to one kind of data, Markdown notes as people already write
them, and asks nothing of the notes.

## remoteStorage

remoteStorage, an IETF draft now expired, lets web apps keep a user's
files on a server the user chooses, with folder listings, conditional
requests and scoped tokens. md-mesh's index, ETags and tokens follow
similar patterns. Like WebDAV, it says nothing about links.

## Obsidian Publish and static sites

Obsidian Publish, and static-site generators such as Quartz, turn a folder
of notes into a website for people to read. The result is HTML, laid out
for a browser, with each tool's own rules for links. md-mesh's view is the
nearest thing it has to a published site, but it stays Markdown, and the
node also serves the files themselves, with an index, so a program can
read the mesh as it is.

## The Interoperable Context letter

On 2026-12-07, OpenAI, Microsoft, NVIDIA and Notion published an
[open letter](https://interoperable-context.org/en/letter) pledging to
adopt and extend standards for the context people share between AI
agents, and to write new ones together where none exist. Its first
example is a knowledge base that many agents share. The standards it
names cover other things: MCP connects agents to tools and data, AGENTS.md
gives coding agents a repository's instructions, and Agent Skills and
Agent Plugins package what an agent can do. None of them defines a linked
knowledge base. md-mesh is offered as one.

*Explains [spec §7](spec.md#7-prior-art). Checked against draft 5 on
2026-12-20.*
