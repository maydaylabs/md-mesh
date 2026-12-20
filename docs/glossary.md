# Glossary

The terms md-mesh uses, each with the page that explains it. The spec's
own definitions are in [§2](spec.md#2-terms).

- **Ambiguous:** said of a link that could mean more than one file. It
  resolves to none of them, and its candidates are listed.
  ([Meshes and links](meshes-and-links.md#two-notes-with-one-name))
- **Attachment:** any file in a mesh that isn't a note, such as an image
  or a PDF. ([Meshes and links](meshes-and-links.md#a-mesh))
- **Base:** the address under which a node serves a mesh's files, as
  discovery gives it. ([Reading over HTTP](reading-over-http.md#discovery))
- **Case:** one expected answer in the test files, such as "this link,
  written in this note, goes to that note".
  ([Implementing md-mesh](implementing-md-mesh.md#the-cases))
- **Client:** a program that reads a mesh: an app, an agent, a build.
  ([Reading over HTTP](reading-over-http.md))
- **Dead:** said of a link that leaves its mesh, in a note read over HTTP.
  It's never followed, and shows as plain text.
  ([Reading over HTTP](reading-over-http.md#links-that-leave-a-mesh))
- **Discovery:** the JSON at `/.well-known/md-mesh` that says what a node
  serves, and where. ([Reading over HTTP](reading-over-http.md#discovery))
- **Draft:** a numbered version of the spec. The number changes whenever
  an expected answer does.
  ([Implementing md-mesh](implementing-md-mesh.md#spec-then-cases-then-code))
- **Embed:** a link with `!` in front, which puts one thing inside
  another. ([Meshes and links](meshes-and-links.md#embeds))
- **ETag:** a tag a node gives each version of a file, so a client can
  ask whether its copy is still current.
  ([Reading over HTTP](reading-over-http.md#reading-a-file))
- **External:** said of a link md-mesh doesn't resolve: a web address, or
  a path that leaves the mesh.
  ([Meshes and links](meshes-and-links.md#markdown-links))
- **Fixture:** one of the made-up meshes the test cases run against.
  ([Implementing md-mesh](implementing-md-mesh.md#the-test-meshes))
- **Folding:** how headings are compared: case ignored, and punctuation,
  `-` and `_` taken as spaces.
  ([Meshes and links](meshes-and-links.md#headings))
- **Front matter:** YAML between `---` lines at the top of a note, which
  Obsidian calls properties.
  ([Meshes and links](meshes-and-links.md#front-matter))
- **Guarded write:** a write that happens only if the note is unchanged
  since its writer read it, or, for a new note, only if nothing is there
  yet. ([Writing over HTTP](writing-over-http.md#a-write))
- **Index:** the JSON list of every file in a mesh, with each file's
  address, type, size, date and ETag.
  ([Reading over HTTP](reading-over-http.md#the-index))
- **Interpolation:** reading a value from a note's front matter, written
  `{{note.property}}`. Partly settled.
  ([Meshes and links](meshes-and-links.md#front-matter))
- **Level:** one of md-mesh's three parts: 0, a mesh on disk; 1, reading
  over HTTP; 2, writing. ([What is md-mesh?](README.md#the-three-levels))
- **Link:** a wikilink, a Markdown link or an embed in a note.
  ([Meshes and links](meshes-and-links.md))
- **Markdown link:** `[text](path)`, or a reference link.
  ([Meshes and links](meshes-and-links.md#markdown-links))
- **Marker:** a `.mesh/` or `.obsidian/` folder, which marks the root of a
  mesh. ([Meshes and links](meshes-and-links.md#a-mesh))
- **Mesh:** a folder of notes and attachments, within which links
  resolve. ([Meshes and links](meshes-and-links.md#a-mesh))
- **Node:** a machine serving one or more meshes over HTTP.
  ([Reading over HTTP](reading-over-http.md#a-node))
- **Note:** a Markdown file, ending `.md`.
  ([Meshes and links](meshes-and-links.md#a-mesh))
- **Public mesh:** a mesh a node serves to anyone, with no token.
  ([Reading over HTTP](reading-over-http.md#public-meshes))
- **Relation:** a front-matter property whose value is a wikilink, such as
  `keeper: "[[Ada]]"`. ([Meshes and links](meshes-and-links.md#front-matter))
- **Resolving:** finding the file a link means.
  ([Meshes and links](meshes-and-links.md#names))
- **Scope:** what a token allows: reading or writing, in all of a mesh or
  part of it. ([Reading over HTTP](reading-over-http.md#tokens))
- **Share link:** an address with a read token in its path, for clients
  that can't send a token in a header. It lasts a day.
  ([Reading over HTTP](reading-over-http.md#share-links))
- **Token:** a secret a client sends with each request, which says what
  the client may read or do. ([Reading over HTTP](reading-over-http.md#tokens))
- **Unresolved:** said of a link to a note that doesn't exist yet. It stays
  a link, so writing the note mends it.
  ([Meshes and links](meshes-and-links.md#wikilinks))
- **View:** a mesh served as Markdown pages whose links are all full
  addresses, for agents and browsers. ([The view](the-view.md))
- **Wikilink:** `[[target#heading|text]]`, a link by name.
  ([Meshes and links](meshes-and-links.md#wikilinks))

*Explains [spec §2](spec.md#2-terms). Checked against draft 5 on
2026-12-20.*
