# Writing over HTTP

Level 2 of md-mesh says how a program or an agent writes to a mesh over
HTTP, through the same node it reads from. Level 2 is proposed: that
agents write as any program does is agreed, and the rest may still
change. The rules are in
[the spec, §5](spec.md#5-level-2-writing-proposed).

## A write

A client writes a note whole: it reads the note, makes its change, and
sends the whole new text back with `PUT`, to the note's own address. So
the node never needs to understand Markdown, links, or anything else in
the note (§5.2).

Every write is **guarded**. With the new text, the client sends the ETag
the note had when it read it, in an `If-Match` header, and the node writes
only if the note is still that version. So a write never overwrites a
change its writer hasn't seen, whether a person made it in an editor or
another program made it over HTTP.

Here a client adds a line, `Side shoots pinched out on 2026-12-20.`, to
the end of the demo's note on tomatoes, which it read when its ETag was
`"280d7132a0abc2051d768b10adf0bd1c"`:

```bash
curl -i -X PUT "https://node.example/m/demo/Crops/Tomatoes.md" \
  -H "Authorization: Bearer <token>" \
  -H 'If-Match: "280d7132a0abc2051d768b10adf0bd1c"' \
  --data-binary @Tomatoes.md
```

The node answers `204`, with the note's new ETag,
`"722b0008e2cdff859b7ab8baa900bafb"`, so the client can write again
without reading first. Had the note changed in the meantime, the node
would have answered `412` and written nothing. The client then reads the
note again, makes its change to what's there now, and sends that.

## A new note

To create a note, a client sends `If-None-Match: *` instead, and the node
writes only if nothing is at that path yet:

```bash
curl -i -X PUT "https://node.example/m/demo/Crops/Garlic.md" \
  -H "Authorization: Bearer <token>" \
  -H "If-None-Match: *" \
  --data-binary @Garlic.md
```

The node answers `201`, with the new note's ETag. Any folders on the way
that don't exist yet are made. A new note's name mustn't clash with
another note's, ignoring case (§3.4): with `Crops/Garlic.md` in the demo,
the node refuses `Shed/Garlic.md` with `409`, so the bare `[[Garlic]]`
keeps meaning one note.

## The answers

| The write | The answer |
|---|---|
| Replaced | `204`, with the new `ETag` |
| Created | `201`, with the new `ETag` |
| A body that isn't UTF-8 | `400` |
| No token, or one that's unknown, revoked or expired | `401`, even for a public mesh |
| A token that may read the mesh but not write it: a read token, a share link, or another mesh's token on a public mesh | `403` |
| For a mesh the token may not read | `404`, as if it weren't there |
| A path in a dot-folder, or one that climbs out of the mesh | `404` |
| A file that isn't a note, or an address outside a mesh's base, such as the view | `405` |
| Something other than a plain file at the path, such as a symlink, or a new note whose name clashes | `409` |
| The note has changed since it was read, or a new note's path is taken | `412` |
| A note larger than the node takes | `413` |
| Neither `If-Match` nor `If-None-Match` | `428` |

Only notes are written, for now: not attachments, and nothing is deleted
or renamed. `md-mesh-node` takes notes of up to 1 MiB. (§5.4)

## What readers see

A write changes the note's file on the node's disk, and nothing else. The
new text goes to a temporary file beside the note, which is then moved
into place, so nothing ever reads half a note. From then on:

- a program with the folder open, such as Obsidian, sees the file change,
  as it would see any edit;
- the index lists the note with its new ETag, so a client keeping a copy
  fetches it again;
- the view shows the new text, with its links resolved. The demo's new
  garlic note, `Planted on [[Plot 7]] in November.`, reads in the view as
  `Planted on [Plot 7](https://node.example/view/demo/Plots/Plot%207.md) in November.`,
  and the view's list of notes includes it.

## Tokens that write

A write needs a token that may write to the mesh, sent in a header. With
`md-mesh-node`, `token <mesh> --write` issues one, and a token that writes
may read too ([Serving a mesh](serving-a-mesh.md)). Writing is never
public: anyone may read a public mesh, but only a token that writes may
write to it. A share link never writes.

Give each program, and each agent, a token of its own. The node logs every
request with its token's id, so one writer's writes can be told from
another's, and one token can be revoked without touching the rest.

## Agents

An agent writes as any program does, with a write token of its own, and
its writes are guarded like any other. Whether a person approves a write
first is left to the app the agent runs in: such apps already ask before
an agent acts, and md-mesh needn't ask again
([Design choices](design-choices.md)).

To write, an agent must send headers: its token in `Authorization`, and
the note's ETag in `If-Match`. An agent that can run a command such as
`curl` can. An agent in an ordinary chat, which can only open the
addresses it's given, can read a mesh through a share link, but can't
write to one.

*Explains [spec §5](spec.md#5-level-2-writing-proposed). Checked against
draft 5 on 2026-12-20.*
