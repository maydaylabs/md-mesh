# Why md-mesh

## Notes already live in Markdown

A great deal of what people know is kept as plain Markdown files: personal
knowledge bases in [Obsidian](https://obsidian.md) and tools like it,
`docs/` folders in code repositories, wikis kept as files. The notes link
to each other by name, `[[Plan]]`, or by path, `[the plan](Projects/Plan.md)`.
The files belong to whoever wrote them, and any editor can open them.

## Every tool reads the links its own way

What a link means is up to the program reading it. Obsidian picks one note
when two share a name. GitHub follows paths, and shows a wikilink as plain
text. Static-site generators, and the many tools that let an AI agent read
a folder of notes, each have rules of their own. So one link can find a
note in one program, a different note in another, and nothing in a third.
As far as we've found, nobody had written down which file a link means,
with tests to hold every program to it.

## Agents can read the web, up to a point

AI agents fetch pages and follow links. What they can't do is install
something for every knowledge base they're pointed at, or work out an
address from a rule. The agents tried so far open only addresses they were
given, or found written out in full on a page they'd read
([Giving a mesh to an agent](giving-a-mesh-to-an-agent.md)).

## The bet

md-mesh uses the web as it is:

- **A mesh stays a folder of Markdown files,** written however its owner
  writes them. md-mesh asks for no change to the notes.
- **The rules for links are written down once,** with test cases that every
  implementation must pass, so a link means the same file everywhere
  ([Meshes and links](meshes-and-links.md)).
- **A node serves the files over plain HTTP:** an index of them, each file
  as it is, and a view in which every link is already a full address
  ([Reading over HTTP](reading-over-http.md), [The view](the-view.md)). An
  agent needs one link and nothing installed. A program can read the raw
  files and resolve the links itself, exactly as it would on disk.
- **Programs and agents write to it too,** each with a token of its own,
  and every write guarded. So a mesh is context they can add to, and
  stays a folder any editor opens
  ([Writing over HTTP](writing-over-http.md)).

At heart, that's all md-mesh is: an index, a table of contents, and the
notes themselves, each fetched over HTTP when it's needed, and written
back whole.

## What it isn't

- **Not an app.** md-mesh says what a link points at, not how a note looks.
  How notes, embeds and broken links are drawn is each program's business.
- **Not a protocol for tools.** MCP connects agents to tools and data;
  md-mesh is a format, and a way of addressing, for the data itself. The
  two fit together: an MCP server can read a mesh for agents that can't
  follow links ([How it compares](how-it-compares.md)).
- **Not only for private notes.** A mesh can be read with a token, shared
  through a link that lasts a day, or served openly to anyone.

## Why now

On 2026-12-07, OpenAI, Microsoft, NVIDIA and Notion published an
[open letter](https://interoperable-context.org/en/letter) pledging
standards for the context people carry from one AI agent to another. Their
first example is a knowledge base that many agents share. The standards
the letter names, MCP, AGENTS.md, Agent Skills and Agent Plugins, don't
define a linked knowledge base. md-mesh is an attempt at one, made in the
open, to be tried, argued with and improved.

*Explains [spec §1](spec.md#1-what-md-mesh-is). Checked against
draft 5 on 2026-12-20.*
