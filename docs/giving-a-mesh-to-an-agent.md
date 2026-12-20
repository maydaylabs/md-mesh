# Giving a mesh to an agent

An AI agent that can fetch web pages can read a mesh from a single link,
with nothing installed. This page says which link to give, and what
agents did with one in the first tests, in December 2026.

## Which link

Give the **view**: its own address, for a public mesh, or else a share
link to it, the first address `share` prints, ending `/view/<mesh>/`. The
view is the mesh as plain Markdown pages, each link already a full address
([The view](the-view.md)). An agent opens the list of notes, then follows
links to what it needs. The demo is public, so its view's address is all
an agent needs:
[md-mesh.maydaylabs.dev/view/demo/](https://md-mesh.maydaylabs.dev/view/demo/).

The raw files suit a program that knows md-mesh. An agent reading them
sees wikilinks it can't follow, and has to choose notes by their names in
the index.

A share link is as good as public. The agent's provider fetches it, and
anyone who sees the conversation can open it until it ends, a day later,
or until it's revoked. Share only a mesh that could be public.

## What to ask

Ask a question whose answer is spread across notes, so that answering
takes following links, and say that the answer is in the mesh. The demo's
four questions are of that kind ([Try it](try-it.md)).

## What agents did

Each test gave an agent a share link to the demo, and the four questions.
The node's log shows every request each agent made.

**ChatGPT, logged out, 2026-12-17.** Given one link, to the index or to
the view's list, it read that page and no note: it never asked the node
for anything else. Given every note's address in the message, it read
them:

- given the raw notes, it read the index, then seven of the twelve notes
  at once, chosen by name before it had read any. It skipped Plot 7, the
  page that describes the tomatoes' soil, so it knew only "its clay", a
  link's text. It answered three questions in full, and the fourth in part.
- given the view, it read the list and all twelve notes, and answered all
  four in full.

ChatGPT probably opens an address by itself only if OpenAI's crawler
already knows it, under OpenAI's rules for link safety, and a share link's
addresses never are. So one link isn't enough for it yet.

**Claude in its desktop app, 2026-12-18,** given one link to the view. Its
fetch tool couldn't read it, so it opened the link in the app's built-in
browser. There it walked 9 of the 13 pages, each chosen from the page
before, and answered all four questions in full: the first complete answer
from a single link.

**Claude in an ordinary chat, 2026-12-18.** Given the view's list, it
couldn't read it, probably because it dropped the final slash, which the
list didn't yet answer without. Given the home page's view, it read the
page, and worked out the addresses of the notes the page links to,
correctly. But its fetch tool refused to open them: it opens only
addresses it has been given or has found in a page, never one it builds.
The view's links were then relative. That day every address a node gives
became a full one, in draft 2 of the spec.

**Claude in an ordinary chat, after draft 2, 2026-12-18,** given one link
to the view. It read the list, then the home page, then the notes it
needed, in two rounds: nine requests in 19 seconds. It answered all four
questions. On the bare `[[Notes]]`, it named both pages, as the view does,
then picked one from the heading it sits under.

## What the tests showed

- **Full addresses matter.** Agents follow addresses they're given; they
  don't build them. So every address a node gives is a full one (§4.11).
- **The view matters.** Given raw notes, an agent chooses by name, and
  misses facts one link away. Given the view, it follows the links.
- **Some fetchers drop a final slash,** as Anthropic's did, so the view's
  list answers without it (§4.9).
- **Anthropic's fetcher asks for `/robots.txt` first.** The node answers
  `401`, as it does any request without a token, and the fetcher went
  ahead anyway.
- **One link isn't yet enough for every agent.** An agent that opens only
  addresses its provider already knows needs another way in, such as an
  MCP server that reads the mesh for it
  ([How it compares](how-it-compares.md)).

## Letting an agent write

An agent that can send headers, such as one that can run `curl`, can
write to a mesh with a write token of its own
([Writing over HTTP](writing-over-http.md)). A share link never writes.
On 2026-12-20, Claude Code, which can run `curl`, wrote to a copy of the
demo with the commands in [Try it](try-it.md#write-to-it). No agent has
yet been given a task that needs writing, as these tests gave tasks that
needed reading.

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed): §4.9 to
§4.11. Checked against draft 5 on 2026-12-20.*
