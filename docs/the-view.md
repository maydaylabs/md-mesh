# The view

A node serves each mesh twice: as files, for programs that know md-mesh, and
as a **view**, for everyone else. The view is a small website of Markdown
pages whose links are all full addresses.

A wikilink means nothing to a program that doesn't know the rules, and [some
agents won't open an address they've had to
build](giving-a-mesh-to-an-agent.md). Here they just follow links.

## The list of notes

The view's own address lists the mesh's notes, in the index's order, in the
manner of [`llms.txt`](https://llmstxt.org):

```markdown
# demo

- [Calendar](https://node.example/view/demo/Calendar.md)
- [Crops/Runner beans](https://node.example/view/demo/Crops/Runner%20beans.md)
```

It answers without its final `/` too, since some clients drop it.

## A note in the view

Every link is replaced where it stands. Everything else stays as written,
front matter and code included. In the demo's meeting notes, this:

```markdown
- The [[Rules#Bonfires|bonfire rule]] stays as it is.
- The older minutes are on [the society's old drive](../../old-drive/minutes.md),
  which isn't part of this mesh.
```

becomes:

```markdown
- The [bonfire rule](https://node.example/view/demo/Rules.md#Bonfires) stays as it is.
- The older minutes are on the society's old drive,
  which isn't part of this mesh.
```

## What happens to each link

| The link | In the view |
|---|---|
| Resolves to a note or an attachment | `[label](url)` |
| An embed | The same, without its `!` |
| [Ambiguous](meshes-and-links.md#two-notes-with-one-name) | `label (ambiguous: [a](url), [b](url))`, each named by its path |
| Unresolved, or [dead](reading-over-http.md#links-that-leave-a-mesh) | `label`, as plain text |
| Any URL but `file:` | Unchanged |

The label is the link's text or, without any, its target, with headings
joined by `>`. The url is the target's address in the view, with the heading
after `#`. So `![[Tomatoes#Sowing#Indoors]]`, in the demo's calendar,
becomes
`[Tomatoes > Sowing > Indoors](https://node.example/view/demo/Crops/Tomatoes.md#Sowing%23Indoors)`.

Attachments are in the view too, as stored, so its links never leave it. Any
other path gets `404`.

*Explains [spec §4](spec.md#4-level-1-reading-over-http-proposed): §4.9 and
§4.11. Checked against draft 5 on 2026-12-23.*
