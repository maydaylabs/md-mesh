# Design choices

The choices that shaped md-mesh, and why. The reasons for
[ambiguous links](meshes-and-links.md#two-notes-with-one-name),
[dead links](reading-over-http.md#links-that-leave-a-mesh),
[tokens](reading-over-http.md#tokens) and
[guarded writes](writing-over-http.md#a-write) are with their rules.

- **A spec and cases, not a program.** Programs that read notes are written
  in many languages. No one library could serve them all, but one set of
  expected answers can.
- **No new syntax.** Any folder of Markdown is already a mesh. md-mesh takes
  many ideas from Obsidian and reads what it writes, and the spec says where
  their rules differ.
- **A mesh, not a vault.** That's Obsidian's word, and md-mesh isn't tied to
  Obsidian.
- **No one-page form of a mesh,** to hand an agent whole. It wouldn't scale,
  and the point is to follow links, reading only what's needed.
- **Public meshes.** They're likely to be at least as common as private
  ones, since a project's docs are for anyone to read.
- **Agents write, and their apps ask.** The apps agents run in already ask a
  person before they act, so md-mesh needn't. Who wrote a note, and how far
  to trust it, is left to the programs built on md-mesh.

*Checked against draft 5 on 2026-12-23.*
