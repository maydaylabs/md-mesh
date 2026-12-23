# Writing over HTTP

Level 2 says how programs and agents write to a mesh, through its node,
without overwriting changes they haven't seen. It's proposed, and
[partly agreed](where-it-stands.md).

## A write

A client reads a note, changes it, and `PUT`s the whole new text back, so
the node never needs to understand what's in it. (§5.2)

Every write is **guarded**: the client also sends the ETag the note had when
it was read, and the node writes only if that's still current. No change is
lost unseen, whether made in an editor or over HTTP:

```bash
curl -i -X PUT "https://node.example/m/demo/Crops/Tomatoes.md" \
  -H "Authorization: Bearer <token>" \
  -H 'If-Match: "280d7132a0abc2051d768b10adf0bd1c"' \
  --data-binary @Tomatoes.md
```

The node answers `204` with the new ETag, so the client can write again
without reading first. If the note has changed, it answers `412` and writes
nothing: the client reads it again, redoes its change and sends that.

## A new note

To create a note, a client sends `If-None-Match: *` in place of `If-Match`,
and the node writes only if nothing is at that path, making any missing
folders. It refuses a name another note has, ignoring case: beside
`Crops/Garlic.md`, `Shed/Garlic.md` would leave `[[Garlic]]` ambiguous.
(§3.4)

## The answers

| The write | The answer |
|---|---|
| A note replaced, or created | `204`, or `201`, with the new `ETag` |
| Text that isn't UTF-8 | `400` |
| No valid token, even for a public mesh | `401` |
| A share link, or a token that only reads | `403` |
| A mesh the token may not read, a dot-folder, or a path that climbs out | `404` |
| A file that isn't a note, or an address outside the base, such as the view's | `405` |
| A name that clashes, or a path holding something else, such as a symlink | `409` |
| A note that has changed, or a new one whose path is taken | `412` |
| A note over the node's limit, 1 MiB for `md-mesh-node` | `413` |
| Neither `If-Match` nor `If-None-Match` | `428` |

Only notes are written, for now, and nothing is deleted or renamed. (§5.4)

## What readers see

A program with the folder open, such as Obsidian, sees an ordinary edit. The
index has the new ETag, and the view the new text. The text is moved into
place whole, so nothing ever reads half a note.

## Who can write

Anything with [a token that writes](serving-a-mesh.md#commands), which may
read too. Give each program and agent its own, so the log can tell them
apart, and you can revoke one without the rest.

An agent must be able to send headers, as `curl` does, which rules out an
ordinary chat. Whether a person approves a write first is
[left to the app the agent runs in](design-choices.md).

*Explains [spec §5](spec.md#5-level-2-writing-proposed). Checked against
draft 5 on 2026-12-23.*
