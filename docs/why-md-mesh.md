# Why md-mesh

People keep much of what they know in folders of linked Markdown files:
[Obsidian](https://obsidian.md) vaults, projects' `docs/`, wikis. The files
are theirs, and any editor opens them. But programs disagree about what the
links mean, and AI agents often can't follow them. md-mesh is a bet that the
web, as it is, can fix both.

## The problem

**Every program reads the links its own way.** When two notes share a name,
Obsidian picks one. GitHub shows a wikilink as plain text. Static-site
generators, and tools that let agents read notes, have rules of their own.
So one link can find a note here, a different one there, and nothing
elsewhere. As far as we've found, nobody had written down which file a link
means, with tests to hold programs to it.

**And agents can't install something for every knowledge base.** They fetch
pages and follow links, and those tried so far [won't open an address
they've had to work out](giving-a-mesh-to-an-agent.md).

## The bet

Leave the notes as they are. Write
[the rules for links](meshes-and-links.md) down once, with tests. Serve the
folder over plain HTTP: [files and an index](reading-over-http.md) for
programs, and [a view](the-view.md) for agents, which need only its address.
Let both [write to it](writing-over-http.md), without overwriting changes
they haven't seen.

## What it isn't

- **An app.** How notes and broken links look is each program's business.
- **A protocol for tools.** [That's MCP](how-it-compares.md#mcp), and the
  two fit together.
- **Only for private notes.** A mesh can be read with a token, shared for a
  day, or open to anyone.

## Why now

On 2026-12-07, OpenAI, Microsoft, NVIDIA and Notion
[pledged](https://interoperable-context.org/en/letter) to adopt and extend
standards for the context people carry between AI agents, and to write new
ones where none exist. Their first example is a knowledge base that many
agents share, but none of the standards they name defines one: MCP connects
agents to tools and data, AGENTS.md instructs coding agents in a repository,
and Agent Skills and Agent Plugins package what an agent can do. md-mesh is
an attempt at one, made in the open, to be tried, argued with and improved.

*Explains [spec §1](spec.md#1-what-md-mesh-is). Checked against draft 5 on
2026-12-23.*
