//! Links in a note: finding them and taking them apart (spec §3.5, §3.6,
//! §3.9). Where one goes is [`crate::Mesh::resolve`]. Copied from Amber's
//! `amber-core` at `5a2c5df`, where finding links was part of rewriting a
//! note for display.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;

use markdown::mdast::{Node, ReferenceKind};

use crate::tree::{parse, plain_text, span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `[[target#heading|alias]]`
    Wiki,
    /// `[text](path)`, or a reference link: `[text][ref]`, `[ref][]` or
    /// `[ref]`, with `[ref]: path` elsewhere in the note.
    Markdown,
}

/// A link as written in a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub kind: Kind,
    /// `![[…]]` or `![…](…)`.
    pub embed: bool,
    /// What the link names, as written, without its heading or alias.
    /// Percent-decoded in a Markdown link, and the whole URL in an external
    /// one. Empty in `[[#heading]]`.
    pub target: String,
    /// What follows the first `#`: a heading, or a heading path
    /// (`Part#Subpart`). A block reference (`#^id`) isn't a heading, so it
    /// leaves this empty.
    pub heading: Option<String>,
    /// A wikilink's alias, after its `|`, as written. In an embed it may be a
    /// size instead.
    pub alias: Option<String>,
    /// The text shown (spec §3.5): a wikilink's alias, else its target and
    /// heading; a Markdown link's text, or an image's alt text.
    pub label: String,
    /// An embed's size, from `|300` or `|300x200`.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Where the link is in the text it was found in, `!` included. For a
    /// reference link, that's the reference, not its definition.
    pub range: Range<usize>,
}

/// Where a link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    Note(PathBuf),
    /// An attachment.
    File(PathBuf),
    /// Nothing has the name.
    Unresolved,
    /// More than one file has the name (spec §3.4): the candidates, by
    /// lowercase path.
    Ambiguous(Vec<PathBuf>),
    /// Not the mesh's to follow (spec §3.6): a URL (a destination with a
    /// scheme, or starting `//`), or a path that leaves the mesh, which
    /// [`crate::Mesh::outside_path`] gives.
    External,
}

/// Whether a Markdown link's destination is outside the mesh: it has a
/// scheme (`https:`, `mailto:`) or starts `//`. A single letter before the
/// colon is a Windows drive, not a scheme (spec §3.6).
pub fn is_external(destination: &str) -> bool {
    if destination.starts_with("//") {
        return true;
    }
    let Some((scheme, _)) = destination.split_once(':') else { return false };
    scheme.len() >= 2
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Every link in `markdown`, a note's body after its front matter, in order.
/// None is found in code, HTML, maths blocks, or another link's text or
/// destination (spec §3.9).
pub fn find(markdown: &str) -> Vec<Link> {
    find_in(markdown, &parse(markdown))
}

/// As [`find`], in a tree already parsed from `markdown` by [`crate::parse`].
pub fn find_in(markdown: &str, tree: &Node) -> Vec<Link> {
    let mut definitions = HashMap::new();
    collect_definitions(tree, &mut definitions);
    let mut links = Vec::new();
    walk(tree, &Source { markdown, definitions: &definitions }, &mut links);
    links.sort_by_key(|link| link.range.start);
    links
}

/// What finding links in one note needs besides its tree.
struct Source<'a> {
    markdown: &'a str,
    /// Each reference definition's destination, by its identifier.
    definitions: &'a HashMap<String, String>,
}

/// Reference definitions, `[ref]: path`, anywhere in the note. As in
/// CommonMark, the first of two with the same label wins.
fn collect_definitions(node: &Node, out: &mut HashMap<String, String>) {
    if let Node::Definition(definition) = node {
        out.entry(definition.identifier.clone()).or_insert_with(|| definition.url.clone());
    }
    for child in node.children().into_iter().flatten() {
        collect_definitions(child, out);
    }
}

/// Links live in the inline content of paragraphs, headings and table cells;
/// never in code, HTML or maths blocks.
fn walk(node: &Node, text: &Source, links: &mut Vec<Link>) {
    match node {
        Node::Paragraph(paragraph) => inline(&paragraph.children, text, links),
        Node::Heading(heading) => inline(&heading.children, text, links),
        Node::TableCell(cell) => inline(&cell.children, text, links),
        Node::Code(_) | Node::Html(_) | Node::Math(_) | Node::Yaml(_) | Node::Toml(_) => {}
        _ => {
            for child in node.children().into_iter().flatten() {
                walk(child, text, links);
            }
        }
    }
}

/// The links in one paragraph, heading or table cell.
fn inline(children: &[Node], text: &Source, links: &mut Vec<Link>) {
    markdown_links(children, text, links);
    let (Some(first), Some(last)) = (children.first().and_then(span), children.last().and_then(span)) else {
        return;
    };
    let mut opaque = Vec::new();
    opaque_parts(children, text.markdown, &mut opaque);
    wikilinks(text.markdown, first.start..last.end, &opaque, links);
}

/// Wikilinks, found in the text as written, so one may span several nodes
/// (`[[note|*alias*]]`), but never one that is code, HTML, maths or another
/// link.
fn wikilinks(markdown: &str, inline: Range<usize>, opaque: &[Range<usize>], links: &mut Vec<Link>) {
    let start = inline.start;
    let text = &markdown[inline];
    let mut from = 0;
    while let Some(found) = text[from..].find("[[") {
        let open = from + found;
        let Some(len) = text[open + 2..].find("]]") else { break };
        let inner = &text[open + 2..open + 2 + len];
        let close = open + 2 + len + 2;
        let embed = text[..open].ends_with('!');
        let at = if embed { open - 1 } else { open };
        let range = start + at..start + close;
        let in_opaque = opaque.iter().any(|o| o.start < range.end && range.start < o.end);
        if inner.trim().is_empty() || inner.contains(['\n', '[']) || in_opaque {
            from = open + 1;
            continue;
        }
        links.push(wikilink(inner, embed, range));
        from = close;
    }
}

/// `[[target#heading|alias]]`, taken apart. In a table the bar is written
/// `\|`, so the table isn't split.
fn wikilink(inner: &str, embed: bool, range: Range<usize>) -> Link {
    let (target, alias) = match inner.find('|') {
        Some(bar) => {
            let target = &inner[..bar];
            let target = target.strip_suffix('\\').unwrap_or(target);
            (target, Some(inner[bar + 1..].trim()).filter(|alias| !alias.is_empty()))
        }
        None => (inner, None),
    };
    let (name, heading) = match target.split_once('#') {
        Some((name, fragment)) => (name.trim(), heading(fragment)),
        None => (target.trim(), None),
    };
    // An embed's numeric alias is a size, not a label.
    let size = alias.filter(|alias| embed && is_size(alias));
    let label = match (alias, &heading) {
        (Some(alias), _) if size.is_none() => alias.to_string(),
        (_, Some(heading)) if name.is_empty() => heading.replace('#', " > "),
        (_, Some(heading)) => format!("{name} > {}", heading.replace('#', " > ")),
        (_, None) => name.to_string(),
    };
    let (width, height) = match size.map(|size| size.split_once('x')) {
        Some(Some((width, height))) => (width.parse().ok(), height.parse().ok()),
        Some(None) => (size.and_then(|width| width.parse().ok()), None),
        None => (None, None),
    };
    Link {
        kind: Kind::Wiki,
        embed,
        target: name.to_string(),
        heading,
        alias: alias.map(str::to_string),
        label,
        width,
        height,
        range,
    }
}

/// Markdown links and images, inline or by reference, including an image in
/// a link's text.
fn markdown_links(nodes: &[Node], text: &Source, links: &mut Vec<Link>) {
    for node in nodes {
        match node {
            Node::Link(link) => {
                if let Some(range) = span(node) {
                    links.extend(markdown_link(&link.url, plain_text(&link.children), false, range));
                }
                markdown_links(&link.children, text, links);
            }
            Node::Image(image) => {
                if let Some(range) = span(node) {
                    links.extend(markdown_link(&image.url, image.alt.clone(), true, range));
                }
            }
            Node::LinkReference(reference) if !in_wikilink(node, text.markdown) => {
                if let (Some(range), Some(url)) = (span(node), text.definitions.get(&reference.identifier)) {
                    links.extend(markdown_link(url, plain_text(&reference.children), false, range));
                }
                markdown_links(&reference.children, text, links);
            }
            Node::ImageReference(reference) => {
                if let (Some(range), Some(url)) = (span(node), text.definitions.get(&reference.identifier)) {
                    links.extend(markdown_link(url, reference.alt.clone(), true, range));
                }
            }
            _ => {
                if let Some(children) = node.children() {
                    markdown_links(children, text, links);
                }
            }
        }
    }
}

/// Whether `node` is the `[Plan]` in `[[Plan]]`, which CommonMark reads as
/// a reference when the note defines `[plan]:`. It is part of a wikilink.
fn in_wikilink(node: &Node, markdown: &str) -> bool {
    let (Node::LinkReference(reference), Some(range)) = (node, span(node)) else { return false };
    reference.reference_kind == ReferenceKind::Shortcut
        && markdown[..range.start].ends_with('[')
        && markdown[range.end..].starts_with(']')
}

/// `[text](destination)` or `![alt](destination)`. A destination is
/// percent-decoded, unless it's external. An empty one names nothing, so it
/// isn't a link.
fn markdown_link(url: &str, label: String, embed: bool, range: Range<usize>) -> Option<Link> {
    if url.is_empty() {
        return None;
    }
    let (target, heading) = if is_external(url) {
        (url.to_string(), None)
    } else {
        match url.split_once('#') {
            Some((path, fragment)) => (decode(path), heading(&decode(fragment))),
            None => (decode(url), None),
        }
    };
    Some(Link { kind: Kind::Markdown, embed, target, heading, alias: None, label, width: None, height: None, range })
}

/// The heading a fragment names: none if it's empty or a block reference.
fn heading(fragment: &str) -> Option<String> {
    let fragment = fragment.trim();
    (!fragment.is_empty() && !fragment.starts_with('^')).then(|| fragment.to_string())
}

/// The parts of a paragraph, heading or cell a wikilink may not overlap.
fn opaque_parts(nodes: &[Node], markdown: &str, out: &mut Vec<Range<usize>>) {
    for node in nodes {
        match node {
            Node::LinkReference(_) if in_wikilink(node, markdown) => {}
            Node::InlineCode(_)
            | Node::Html(_)
            | Node::InlineMath(_)
            | Node::Link(_)
            | Node::Image(_)
            | Node::LinkReference(_)
            | Node::ImageReference(_)
            | Node::FootnoteReference(_) => out.extend(span(node)),
            _ => {
                if let Some(children) = node.children() {
                    opaque_parts(children, markdown, out);
                }
            }
        }
    }
}

/// `300` or `300x200`.
fn is_size(alias: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match alias.split_once('x') {
        Some((width, height)) => digits(width) && digits(height),
        None => digits(alias),
    }
}

/// Decodes `%XX` sequences, leaving malformed ones as written.
fn decode(text: &str) -> String {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push(hi << 4 | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one link in `text`.
    fn one(text: &str) -> Link {
        let mut found = find(text);
        assert_eq!(found.len(), 1, "{text:?}: {found:?}");
        found.remove(0)
    }

    fn targets(text: &str) -> Vec<String> {
        find(text).into_iter().map(|link| link.target).collect()
    }

    #[test]
    fn wikilinks_are_taken_apart() {
        let text = "See [[Plan#Next steps|the plan]].";
        let link = one(text);
        assert_eq!((link.kind, link.embed), (Kind::Wiki, false));
        assert_eq!(link.target, "Plan");
        assert_eq!(link.heading.as_deref(), Some("Next steps"));
        assert_eq!(link.alias.as_deref(), Some("the plan"));
        assert_eq!(link.label, "the plan");
        assert_eq!(&text[link.range], "[[Plan#Next steps|the plan]]");
    }

    #[test]
    fn labels_join_headings_with_arrows() {
        assert_eq!(one("[[Plan#Part#Subpart]]").label, "Plan > Part > Subpart");
        assert_eq!(one("[[#Part]]").label, "Part");
        assert_eq!(one("[[#Part]]").target, "");
        assert_eq!(one("[[a*b*]]").label, "a*b*");
        assert_eq!(one("[[note|*italic alias*]]").label, "*italic alias*");
    }

    #[test]
    fn block_references_are_not_headings() {
        let link = one("[[note#^abc123]]");
        assert_eq!((link.target.as_str(), link.heading, link.label.as_str()), ("note", None, "note"));
        assert_eq!(one("[x](note.md#^abc123)").heading, None);
    }

    #[test]
    fn embeds_and_sizes() {
        let image = one("![[pixel.png|300x200]]");
        assert!(image.embed);
        assert_eq!((image.width, image.height, image.label.as_str()), (Some(300), Some(200), "pixel.png"));
        assert_eq!(one("![[pixel.png|300]]").width, Some(300));
        // Not an embed: the number is a label.
        let link = one("[[pixel.png|300]]");
        assert_eq!((link.width, link.label.as_str()), (None, "300"));
        assert!(is_size("300") && is_size("300x200"));
        assert!(!is_size("3oo") && !is_size("x") && !is_size("") && !is_size("300x") && !is_size("1x2x3"));
    }

    #[test]
    fn markdown_links_are_decoded() {
        let link = one("[with a heading](Projects/Plan.md#Next%20steps)");
        assert_eq!((link.kind, link.embed), (Kind::Markdown, false));
        assert_eq!((link.target.as_str(), link.heading.as_deref()), ("Projects/Plan.md", Some("Next steps")));
        assert_eq!(link.label, "with a heading");
        assert_eq!(one("[same](#Part)").target, "");
        assert_eq!(one("[same](#Part)").heading.as_deref(), Some("Part"));
        let image = one("![a pixel](attachments/pixel.png)");
        assert!(image.embed);
        assert_eq!(image.label, "a pixel");
    }

    #[test]
    fn external_destinations_stay_whole() {
        let link = one("[web](https://example.com/page%20x#part)");
        assert_eq!((link.target.as_str(), link.heading), ("https://example.com/page%20x#part", None));
        assert_eq!(
            targets("<https://example.com> and https://example.org"),
            ["https://example.com", "https://example.org"]
        );
    }

    #[test]
    fn code_html_and_maths_blocks_hold_no_links() {
        let text = "Inline `[[x]]` here.\n\n```\n[[x]]\n```\n\n<div>[[x]]</div>\n\n$$\n[[x]]\n$$\n";
        assert!(find(text).is_empty());
    }

    #[test]
    fn inline_maths_is_text_as_in_amber() {
        assert_eq!(targets("$[[x]]$"), ["x"]);
    }

    #[test]
    fn a_wikilink_in_a_links_text_is_part_of_that_link() {
        assert_eq!(targets("[see [[x]]](y.md)"), ["y.md"]);
        assert_eq!(targets("[see [[x]]][y]\n\n[y]: y.md\n"), ["y.md"]);
    }

    #[test]
    fn reference_links_take_their_definitions_destination() {
        let text = "[the plan][plan], [plan][] and [plan].\n\n> ![a pixel][pic]\n\n\
                    [plan]: Projects/Plan.md#Next%20steps\n[PIC]: <attachments/pixel.png>\n[plan]: second.md\n";
        let found = find(text);
        let found: Vec<_> = found
            .iter()
            .map(|l| (&text[l.range.clone()], l.target.as_str(), l.heading.as_deref(), l.label.as_str(), l.embed))
            .collect();
        let plan = |range, label| (range, "Projects/Plan.md", Some("Next steps"), label, false);
        assert_eq!(
            found,
            [
                plan("[the plan][plan]", "the plan"),
                plan("[plan][]", "plan"),
                plan("[plan]", "plan"),
                ("![a pixel][pic]", "attachments/pixel.png", None, "a pixel", true),
            ]
        );
    }

    #[test]
    fn a_definition_is_not_a_link_and_needs_one() {
        assert!(find("[plan]: Plan.md\n").is_empty());
        assert!(find("[the plan][nowhere]").is_empty());
    }

    #[test]
    fn a_wikilink_is_never_a_reference() {
        // CommonMark reads the `[Plan]` in `[[Plan]]` as a reference here.
        assert_eq!(targets("[[Plan]] and ![[Plan]]\n\n[plan]: elsewhere.md\n"), ["Plan", "Plan"]);
    }

    #[test]
    fn an_image_in_a_link_is_found_too() {
        let found = find("[![alt](img.png)](page.md)");
        let found: Vec<_> = found.iter().map(|link| (link.target.as_str(), link.embed)).collect();
        assert_eq!(found, [("page.md", false), ("img.png", true)]);
    }

    #[test]
    fn what_is_not_a_link() {
        for text in ["[[note|[x]]]", "[[]]", "[[ ]]", "[[a\nb]]", "[x]()", "[[unclosed"] {
            assert!(find(text).is_empty(), "{text:?}");
        }
    }

    #[test]
    fn links_in_tables_headings_lists_and_quotes() {
        let link = one("| a |\n|---|\n| [[Gone\\|alias]] |\n");
        assert_eq!((link.target.as_str(), link.label.as_str()), ("Gone", "alias"));
        assert_eq!(targets("## [[A]]\n\n- [[B]]\n\n> ![[C]]\n\n[^1]\n\n[^1]: [[D]]\n"), ["A", "B", "C", "D"]);
    }

    #[test]
    fn links_come_in_order_with_byte_ranges() {
        let text = "café [[x]] then [y](y.md) and ![[z]]";
        let found = find(text);
        let spans: Vec<_> = found.iter().map(|link| &text[link.range.clone()]).collect();
        assert_eq!(spans, ["[[x]]", "[y](y.md)", "![[z]]"]);
    }
}
