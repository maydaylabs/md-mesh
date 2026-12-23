# Giving a mesh to an agent

An AI agent that can fetch web pages can read a mesh from one link. Here's
which link to give, and what agents did in December 2026.

## Which link

Give [the view](the-view.md), not the files: its own address for a public
mesh, such as [the demo's](https://md-mesh.maydaylabs.dev/view/demo/), or
else a share link, the first address `share` prints.

A share link is [as good as public](reading-over-http.md#share-links): the
agent's provider, and anyone who sees the conversation, can open it.

Ask something whose answer is spread across notes, and say it's in the mesh.

## What agents did

Each was given the demo and [four questions](try-it.md), and the node logged
every request.

- **ChatGPT, logged out, 2026-12-17.** Given one link, it read that page and
  no other: it probably opens only addresses OpenAI's crawler already knows,
  which a share link's never are, so it needs another way in, such as
  [an MCP server](how-it-compares.md#mcp). Given every file's address, it
  chose seven of the twelve notes by name, and missed a fact one link away:
  three full answers. Given every page of the view, it read them all: four.
- **Claude's desktop app, 2026-12-18.** Its fetch tool couldn't read the
  link to the view, so it used the app's browser, and walked 9 of the 13
  pages: four full answers, the first from a single link.
- **Claude in an ordinary chat, 2026-12-18.** It couldn't read the view's
  list, probably because its fetch tool drops a final slash. From the home
  page, whose links were then relative, it worked out the next addresses
  correctly, but the tool refused them: it opens only addresses it was given
  or found in a page.
- **The same, later that day,** with full addresses. From one link it read
  the list, the home page and the seven notes it needed, in 19 seconds: four
  full answers. For the bare `[[Notes]]` it named both pages, then picked
  one from the heading above it.

Claude's fetch tool also asks for `/robots.txt` first, but isn't put off by
the `401` it gets.

## Letting one write

[Some agents can write too](writing-over-http.md#who-can-write). On
2026-12-20 Claude Code wrote to a copy of the demo with
[these commands](try-it.md#write-to-it). None has yet been given a task that
needs writing.

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed): §4.9 to
§4.11. Checked against draft 5 on 2026-12-23.*
