# How it compares

md-mesh reuses what it can, and builds its own only where nothing else fits.

## HTTP

The plumbing is standards that every HTTP library speaks: well-known
addresses (RFC 8615), ETags and conditional requests (RFC 9110),
`text/markdown` (RFC 7763) and Bearer tokens (RFC 6750). md-mesh adds the
rules for links, the index, what tokens allow, and the view.

## MCP

The Model Context Protocol says how an AI agent talks to a server of tools
and data. md-mesh says what a folder of notes holds, and what its links
mean. Many MCP servers let agents read such folders but, as far as we've
found, each follows links by its own rules, with no shared tests. md-mesh
doesn't need MCP, but an MCP server can read a mesh for agents that can't
follow links.

## llms.txt

[`llms.txt`](https://llmstxt.org) gives AI agents a site's contents as
Markdown, at a known address, but no rules for links between notes. The
view's list of notes is like one.

## WebDAV and remoteStorage

WebDAV adds methods to HTTP for listing, moving, copying and locking files.
md-mesh needs only `GET`, `PUT` and an index. remoteStorage, an expired IETF
draft, lets web apps keep a user's files on a server the user chooses, with
listings, conditional requests and scoped tokens like md-mesh's. Neither
says anything about links.

## Solid

Solid keeps all of a person's data in a pod of their own, as linked data,
and lets them decide which apps may use it. md-mesh keeps to Markdown notes,
as people already write them.

## Obsidian Publish and static sites

Obsidian Publish, and generators such as Quartz, turn notes into HTML for
people, each with its own rules for links. A view stays Markdown, and the
node serves the files too.

*Explains [spec §7](spec.md#7-prior-art). Checked against draft 5 on
2026-12-23.*
