# Meshes and links

Level 0 of md-mesh says which file each link in a note means. It needs no
network: these are the rules for reading a mesh on disk, and the same
rules hold when the mesh is read over HTTP. The examples come from the
demo, a made-up allotment society's notebook, and from md-mesh's test
cases. The rules themselves are in
[the spec, §3](spec.md#3-level-0-a-mesh-on-disk).

## A mesh

A mesh is a folder of **notes**, the `.md` files, and **attachments**,
which is everything else: images, PDFs, drawings. A note belongs to the
nearest folder above it that holds a `.mesh/` folder, md-mesh's marker, or
an `.obsidian/` folder, so an Obsidian vault needs no change. With neither,
the mesh is the note's own folder, so a README in a code repository can
still link to the notes beside it. Dot-files and dot-folders, such as
`.git`, aren't part of the mesh. (§3.1, §3.2)

## Names

A link names a file in its mesh in one of three ways:

- **by name:** `[[Plot 7]]`;
- **by its path from the mesh root:** `[[Plots/Plot 7]]`;
- **by the end of its path:** `[[Old/Notes]]` finds `Archive/Old/Notes.md`,
  as long as no path from the root matches it and no other file's path ends
  the same way.

A note's name is its file name, with or without the `.md`. An attachment's
name is its whole file name, such as `plot-map.svg`. A target is tried as a
note first, then as an attachment, and case never matters: `[[ideas]]`
finds `Ideas.md`. (§3.3)

## Two notes with one name

Here md-mesh departs from Obsidian on purpose. A mesh shouldn't hold two
notes with the same name, but plenty do: the demo has `Meetings/Notes.md`
and `Shed/Notes.md`. Obsidian quietly picks one. md-mesh won't guess: a
link that could mean two files means neither. It's **ambiguous**, and every
implementation lists the candidates and reports the clash.

The demo's home page holds a bare `[[Notes]]`. Read through the view, that
sentence comes out as:

```markdown
A bare Notes (ambiguous: [Meetings/Notes](https://node.example/view/demo/Meetings/Notes.md), [Shed/Notes](https://node.example/view/demo/Shed/Notes.md)) can't say which page it means
```

A path from the root, `[[Meetings/Notes]]`, still finds exactly one note.
(§3.4)

## Wikilinks

A wikilink is `[[target#heading|text]]`, and only the target is needed.

- **The target** names a file, as above. An empty one means the note the
  link is in: `[[#Soil]]`.
- **The heading** names a heading in that note (see Headings, below).
- **The text** is what the link shows. Without it, a link shows its target,
  with headings joined by `>`: `[[Rules#Water]]` reads "Rules > Water".

A link to a note that doesn't exist yet is **unresolved**. It stays a link
to that name, so writing the note later mends it. (§3.5)

## Markdown links

Ordinary Markdown links work too: `[text](path)`, `![alt](path)` for an
image, and reference links. The path is percent-decoded, so `Plot%207.md`
is `Plot 7.md`, and the `.md` may be left off. The path is tried three
ways, in order:

1. from the note's own folder: in `Crops/Tomatoes.md`,
   `[its clay](../Plots/Plot%207.md#Soil)` finds `Plots/Plot 7.md`;
2. from the mesh root;
3. by name, as a wikilink's target would be.

Between them, those cover the three ways Obsidian writes Markdown links,
depending on a setting, and the way GitHub reads them.

A URL, such as `https://…` or `mailto:…`, is **external**: md-mesh never
follows it. Neither does it follow a path that climbs out of the mesh. The
demo's meeting notes point to older minutes at `../../old-drive/minutes.md`,
outside the mesh. A program on the same machine may open such a path
itself, but md-mesh never does, and over HTTP the link is **dead**, shown
as plain text. (§3.6, §4.8)

## Headings

A link can point at a heading: `[[Plot 7#Soil]]`. Headings are compared
loosely: case is ignored, and punctuation, `-` and `_` count as spaces. So
`[[Paths#Step 2 build fast]]` finds `## Step 2: build (fast)`, and a
GitHub-style `#my-heading` finds `## My Heading`. A path of headings, such
as `[[Tomatoes#Sowing#Indoors]]`, finds Indoors under Sowing, as Obsidian
does. (§3.7)

## Embeds

An embed is a link with `!` in front, and puts one thing inside another:
`![[Plot 7]]` puts in a whole note's body, `![[Plot 7#Soil]]` one section,
and `![[plot-map.svg]]` an attachment. A number after the bar is a size:
`![[plot-map.svg|300]]`. The demo's calendar is built from embeds, such as
`![[Tomatoes#Sowing#Indoors]]` under March. How an embed is drawn is up to
the program showing it; md-mesh only says what it points at. (§3.8)

## What is never a link

Anything in code, such as `` `[[Ideas]]` ``, in a code block, in HTML or in
a maths block, and anything inside another link's text. That's why every
example on this page is set as code: none of them is a link. (§3.9)

## Front matter

A note may begin with YAML between `---` lines, which Obsidian calls
properties. md-mesh reads it with JSON's types only: text, numbers, `true`
and `false`, `null`, lists and maps. A date stays text. A property whose
value is a wikilink, such as Plot 7's `keeper: "[[Ada]]"`, is a
**relation**. Interpolation, written `{{note.property}}`, reads a property
and can follow relations, but parts of it are still open, and it has no
test cases yet. (§3.10, §3.11)

## How implementations are held to it

Level 0 has 56 test cases in `fixtures/cases.json`, each an expected answer
such as "this link, written in this note, goes to that note". This one
shows the end of a path at work:

```json
{
  "spec": "3.4",
  "from": "vault/Home.md",
  "link": "[[Old/Notes]]",
  "note": "vault/Archive/Old/Notes.md",
  "why": "the end of a path that only one note's path ends with"
}
```

Every implementation runs every case. Where an implementation and the spec
disagree, the implementation is wrong
([Implementing md-mesh](implementing-md-mesh.md)).

*Explains [spec §3](spec.md#3-level-0-a-mesh-on-disk). Checked
against draft 5 on 2026-12-20.*
