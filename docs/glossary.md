# Glossary

md-mesh's terms, each linked to the note that explains it.

- **[Ambiguous](meshes-and-links.md#two-notes-with-one-name):** a link that
  could mean several files, so means none.
- **[Attachment](meshes-and-links.md#a-mesh):** any file in a mesh but a
  note.
- **[Base](reading-over-http.md#discovery):** the address a mesh's files are
  under.
- **[Case](implementing-md-mesh.md#the-cases):** one expected answer, for
  testing.
- **[Client](reading-over-http.md):** an app, agent or build that reads a
  mesh.
- **[Dead](reading-over-http.md#links-that-leave-a-mesh):** a link out of
  its mesh, never followed over HTTP.
- **[Discovery](reading-over-http.md#discovery):** the JSON saying what a
  node serves, and where.
- **[Draft](implementing-md-mesh.md#spec-then-cases-then-code):** a numbered
  version of the spec.
- **[Embed](meshes-and-links.md#embeds):** a link that puts one thing inside
  another.
- **[ETag](reading-over-http.md#the-index):** a tag that changes whenever
  its file does.
- **[External](meshes-and-links.md#markdown-links):** a link to the web, or
  out of the mesh.
- **[Front matter](meshes-and-links.md#front-matter):** YAML at the top of a
  note.
- **[Guarded write](writing-over-http.md#a-write):** one refused if the note
  has changed since it was read.
- **[Index](reading-over-http.md#the-index):** the JSON list of a mesh's
  files.
- **[Interpolation](meshes-and-links.md#front-matter):** reading a value
  from front matter, with `{{note.property}}`.
- **[Link](meshes-and-links.md):** a wikilink, a Markdown link or an embed.
- **[Markdown link](meshes-and-links.md#markdown-links):** `[text](path)`.
- **[Marker](meshes-and-links.md#a-mesh):** `.mesh/` or `.obsidian/`, at a
  mesh's root.
- **[Mesh](meshes-and-links.md#a-mesh):** a folder of notes and attachments.
- **[Node](reading-over-http.md):** a machine serving meshes over HTTP.
- **[Note](meshes-and-links.md#a-mesh):** a Markdown file, ending `.md`.
- **[Public mesh](reading-over-http.md#public-meshes):** one anyone may
  read.
- **[Relation](meshes-and-links.md#front-matter):** a property whose value
  is a wikilink.
- **[Resolving](meshes-and-links.md#names):** finding the file a link means.
- **[Share link](reading-over-http.md#share-links):** an address carrying a
  read token, for a day.
- **[Token](reading-over-http.md#tokens):** a secret sent with each request.
- **[Unresolved](meshes-and-links.md#wikilinks):** a link to a note that
  doesn't exist yet.
- **[View](the-view.md):** a mesh as Markdown pages, its links all full
  addresses.
- **[Wikilink](meshes-and-links.md#wikilinks):** `[[target#heading|text]]`.

*Explains [spec §2](spec.md#2-terms). Checked against draft 5 on
2026-12-23.*
