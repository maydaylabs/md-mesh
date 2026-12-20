//! The Markdown tree md-mesh reads a note's links and headings from. Copied
//! from Amber's `amber-core` at `5a2c5df`.

use std::ops::Range;

use markdown::mdast::{Node, Root};

/// Parses a note's body, after its front matter, as md-mesh reads it:
/// GitHub-flavoured Markdown, with maths blocks (`$$`). Inline maths (`$…$`)
/// is left as text, as Amber leaves it, so a link inside it is still a link
/// (spec §3.9).
pub fn parse(text: &str) -> Node {
    let mut options = markdown::ParseOptions::gfm();
    options.constructs.math_flow = true;
    markdown::to_mdast(text, &options).unwrap_or_else(|_| Node::Root(Root { children: Vec::new(), position: None }))
}

/// Where a node is in the text it was parsed from, in bytes.
pub(crate) fn span(node: &Node) -> Option<Range<usize>> {
    node.position().map(|p| p.start.offset..p.end.offset)
}

/// A heading's or a link's text, without its formatting.
pub(crate) fn plain_text(nodes: &[Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Text(text) => out.push_str(&text.value),
            Node::InlineCode(code) => out.push_str(&code.value),
            Node::InlineMath(math) => out.push_str(&math.value),
            _ => {
                if let Some(children) = node.children() {
                    out.push_str(&plain_text(children));
                }
            }
        }
    }
    out
}
