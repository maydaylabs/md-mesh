# The view

A node serves each mesh twice: as its files, for programs that know
md-mesh, and as a **view**, for everything else. The view is the mesh as a
small website of Markdown pages, with every link already resolved to a
full address. An agent or a browser reads it by following links, and needs
to know nothing about md-mesh. The rules are in
[the spec, §4](spec.md#4-level-1-reading-over-http-proposed), sections 4.9
and 4.11.

## Why it exists

A wikilink such as `[[Plot 7]]` means nothing to a program that doesn't
know md-mesh's rules. To follow it, the program would have to fetch the
index, work out which file the link means, and build the file's address.
Some agents won't open an address they've built. In a test on 2026-12-17,
an agent given the demo's raw notes chose which to read by their names,
and missed a fact one link away. Given the view, it read every note it
needed
([Giving a mesh to an agent](giving-a-mesh-to-an-agent.md)).

## The list of notes

The view's own address lists the mesh's notes, one line each, linked to
their pages, in the manner of [`llms.txt`](https://llmstxt.org), a
convention for giving AI agents a site's contents as Markdown. The demo's
list begins:

```markdown
# demo

- [Calendar](https://node.example/view/demo/Calendar.md)
- [Crops/Runner beans](https://node.example/view/demo/Crops/Runner%20beans.md)
- [Crops/Tomatoes](https://node.example/view/demo/Crops/Tomatoes.md)
- [Home](https://node.example/view/demo/Home.md)
```

Each note is named by its path, without `.md`, in the index's order. The
list answers at its address without the final `/` too, since some clients
drop it: Anthropic's web fetch did, in a test on 2026-12-18.

## A note in the view

Each note comes back as Markdown, `text/markdown; charset=utf-8`, with
every link replaced where it stands, and everything else as written, front
matter and code included. Here is part of the demo's meeting notes, as
stored:

```markdown
- The [[Rules#Bonfires|bonfire rule]] stays as it is.
- The older minutes are on [the society's old drive](../../old-drive/minutes.md),
  which isn't part of this mesh.
```

And in the view:

```markdown
- The [bonfire rule](https://node.example/view/demo/Rules.md#Bonfires) stays as it is.
- The older minutes are on the society's old drive,
  which isn't part of this mesh.
```

The wikilink became an ordinary Markdown link, to the full address of the
page and the heading it means. The link to the old drive leaves the mesh,
so over HTTP it's dead, and only its text is left.

## What happens to each link

| The link | In the view |
|---|---|
| Resolves to a note or an attachment | `[label](url)` |
| An embed | The same, without its `!` |
| Ambiguous | `label (ambiguous: [a](url), [b](url))` |
| Unresolved, or dead | `label`, as plain text |
| Any URL but `file:` | Unchanged |

The label is the link's text: a Markdown link's text, or a wikilink's
alias, or else its target, with any headings joined by `>`. The url is the
target's full address in the view, with the link's heading after `#`. So
the demo's calendar, built from embeds such as
`![[Tomatoes#Sowing#Indoors]]`, becomes a page of links, such as
`[Tomatoes > Sowing > Indoors](https://node.example/view/demo/Crops/Tomatoes.md#Sowing%23Indoors)`.

An ambiguous link names every candidate by its path, so a reader sees the
choice rather than being handed one. The demo's home page shows it, in
[Meshes and links](meshes-and-links.md#two-notes-with-one-name).

Links in front matter stay as written, since front matter does: Plot 7's
`keeper: "[[Ada]]"` reads the same in the view.

## Attachments

A link to an attachment points into the view too, and the view serves the
attachment as stored. The demo's home page embeds a map,
`![[plot-map.svg]]`, which becomes a link to
`https://node.example/view/demo/attachments/plot-map.svg`, the map itself.
So following the view's links never leaves the view. Any path that isn't
a note or an attachment gets `404`.

## The view or the files?

The view is made from the files and the index, which stay as they are: the
node resolves each link with Level 0's rules, as any client would. So the
two never disagree about where a link goes.

- **A program that knows md-mesh** reads the files and the index. It gets
  each note exactly as written, keeps its copy up to date with ETags, and
  resolves the links itself ([Reading over HTTP](reading-over-http.md)).
- **An agent, a browser or a person** reads the view. It needs one link,
  and every address in it opens as it stands.

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed): §4.9
and §4.11. Checked against draft 5 on 2026-12-20.*
