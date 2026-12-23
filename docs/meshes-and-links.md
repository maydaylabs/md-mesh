# Meshes and links

Level 0 says which file each link in a note means, on disk and over HTTP
alike. [Test cases](implementing-md-mesh.md#the-cases) hold programs to it.

## A mesh

A mesh is a folder of **notes**, its `.md` files, and **attachments**,
everything else but dot-files and dot-folders. Its root is the nearest
folder above a note that holds `.mesh/` or `.obsidian/`. With neither, it's
the note's own folder, so a repository's README can still link to the notes
beside it. (§3.1, §3.2)

## Names

A link names a file by its name, `[[Plot 7]]`, or by its path from the root,
`[[Plots/Plot 7]]`. The end of its path will do, if nothing matches from the
root and no other path ends the same way: `[[Old/Notes]]` finds
`Archive/Old/Notes.md`. A note's `.md` is optional, an attachment's
extension isn't, notes are tried first, and case never matters. (§3.3)

## Two notes with one name

A mesh shouldn't hold two, but plenty do. Obsidian picks one. md-mesh won't
guess, since a choice the reader can see beats a confident wrong answer: the
link is **ambiguous**, and means neither. Every implementation reports the
clash and lists the candidates. In [the view](the-view.md) of the demo,
`[[Notes]]` becomes:

```markdown
Notes (ambiguous: [Meetings/Notes](https://node.example/view/demo/Meetings/Notes.md), [Shed/Notes](https://node.example/view/demo/Shed/Notes.md))
```

`[[Meetings/Notes]]` still finds exactly one. (§3.4)

## Wikilinks

In `[[target#heading|text]]`, the heading and text are optional, and an
empty target, `[[#Soil]]`, means the same note. Without text, a link shows
its target, with headings joined by `>`: `[[Rules#Water]]` reads "Rules >
Water".

A link to a note that doesn't exist yet is **unresolved**. It stays a link,
so writing the note mends it. (§3.5)

## Markdown links

`[text](path)`, `![alt](path)` for an image, and reference links work too.
The path is percent-decoded, its `.md` is optional, and it's tried from the
note's folder, then from the root, then as a name. That covers all three
ways Obsidian writes them, and how GitHub reads them.

A URL is **external**: md-mesh never follows it, nor a path that climbs out
of the mesh, such as `../../old-drive/minutes.md`. A program on the same
machine may open that itself, but over HTTP it's
[dead](reading-over-http.md#links-that-leave-a-mesh). (§3.6)

## Headings

Case is ignored, and punctuation, `-` and `_` count as spaces. So
`[[Paths#Step 2 build fast]]` finds `## Step 2: build (fast)`, and a
GitHub-style `#my-heading` finds `## My Heading`. A path of headings,
`[[Tomatoes#Sowing#Indoors]]`, finds Indoors under Sowing, as in Obsidian.
(§3.7)

## Embeds

With `!` in front, a link puts one thing inside another: `![[Plot 7]]` a
note's body, `![[Plot 7#Soil]]` one section, `![[plot-map.svg|300]]` an
attachment, 300 wide. (§3.8)

## What is never a link

Anything in code, in HTML, in a maths block or inside another link's text.
(§3.9)

## Front matter

A note may begin with YAML between `---` lines, which Obsidian calls
properties. It's read with JSON's types only, so a date stays text. A
property whose value is a wikilink, `keeper: "[[Ada]]"`, is a **relation**.
**Interpolation**, `{{note.property}}`, reads properties and follows
relations, but [parts are still open](where-it-stands.md#open-questions).
(§3.10, §3.11)

*Explains [spec §3](spec.md#3-level-0-a-mesh-on-disk). Checked against draft
5 on 2026-12-23.*
