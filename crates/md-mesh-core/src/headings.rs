//! Headings and sections (spec §3.7). Begun as Amber's `amber-core` had
//! them on 2026-12-13. Since 2026-12-15 a heading path is matched as
//! Obsidian 1.15.1 matches it, and headings fold Obsidian's characters,
//! both read from its code, not checked by running it.

use std::ops::Range;

use markdown::mdast::Node;

use crate::tree::{parse, plain_text};

/// The characters Obsidian folds to a space when it compares a heading
/// with a link's, and `-` and `_`, which it doesn't: md-mesh folds those so
/// that a GitHub-style anchor (`#my-heading`) and a heading in `_italics_`
/// match too.
const FOLDED: &str = "!\"#$%&()*+,.:;<=>?@^`{|}~/[]\\-_";

/// The form a heading and a link to it are compared in: lowercase, with each
/// run of whitespace and of the characters in [`FOLDED`] made one space, and
/// trimmed. So `[[note#My heading]]`, `[x](note.md#my-heading)` and
/// `## My Heading` all match, and so do `[[note#Step 2 build]]` and
/// `## Step 2: build`.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_whitespace() || FOLDED.contains(c) {
            pending_space = !out.is_empty();
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(c);
        }
    }
    out
}

/// The last part of a heading path (`Part#Subpart`). Links don't match by it
/// any more: [`find`] matches the whole path.
pub fn last_segment(fragment: &str) -> &str {
    fragment.rsplit('#').next().unwrap_or(fragment)
}

/// Which of `headings`, a note's headings in order as `(level, text)`, the
/// heading in a link names (spec §3.7), by its index.
///
/// `fragment` is a heading, or a heading path (`Part#Subpart`), matched as
/// Obsidian matches one: going through the headings in order, each part is
/// the first heading after the last part's that matches it and is deeper
/// than it. A part needn't sit inside the one before: in `## C`, `## D`,
/// `### Under D`, the path `C#Under D` names `Under D`. Empty parts, as in
/// `A##B`, are dropped.
pub fn find<'a>(headings: impl IntoIterator<Item = (u8, &'a str)>, fragment: &str) -> Option<usize> {
    let parts: Vec<String> = fragment.split('#').filter(|part| !part.is_empty()).map(normalize).collect();
    let (mut next, mut level) = (0, 0);
    for (ix, (depth, text)) in headings.into_iter().enumerate() {
        if next < parts.len() && depth > level && normalize(text) == parts[next] {
            next += 1;
            level = depth;
            if next == parts.len() {
                return Some(ix);
            }
        }
    }
    None
}

/// Where the section under the heading `fragment` names (see [`find`]) is
/// in `body`: the heading's line, up to the next heading at the same level
/// or above.
pub fn section(body: &str, fragment: &str) -> Option<Range<usize>> {
    let mut headings = Vec::new();
    collect(&parse(body), &mut headings);
    let ix = find(headings.iter().map(|(level, text, _)| (*level, text.as_str())), fragment)?;
    let (level, start) = (headings[ix].0, headings[ix].2);
    let end = headings[ix + 1..].iter().find(|(l, _, _)| *l <= level).map_or(body.len(), |h| h.2);
    Some(start..end)
}

/// Every heading under `node`, in order, wherever it is (in a quote or a
/// list too, but never in code): `(level, text without formatting, start)`.
fn collect(node: &Node, out: &mut Vec<(u8, String, usize)>) {
    match node {
        Node::Heading(heading) => {
            if let Some(position) = node.position() {
                out.push((heading.depth, plain_text(&heading.children), position.start.offset));
            }
        }
        _ => {
            for child in node.children().into_iter().flatten() {
                collect(child, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_case_spaces_and_hyphens() {
        assert_eq!(normalize("  My  Heading "), "my heading");
        assert_eq!(normalize("my-heading"), "my heading");
        assert_eq!(normalize("Step 2: `cargo` *build*"), "step 2 cargo build");
        assert_eq!(normalize("Ünïcode Title"), "ünïcode title");
    }

    #[test]
    fn folds_the_characters_obsidian_folds() {
        assert_eq!(normalize("Step 2: build (fast)"), "step 2 build fast");
        assert_eq!(normalize(r#"a!b"c$d&e+f,g.h;i<j=k>l?m@n{o}p~q/r\s"#), "a b c d e f g h i j k l m n o p q r s");
        assert_eq!(normalize("My _italic_ heading"), "my italic heading");
        // Not an apostrophe or other letters.
        assert_eq!(normalize("Pett's notes: café"), "pett's notes café");
    }

    #[test]
    fn sections_run_to_the_next_heading_at_the_same_level_or_above() {
        let body = "# Top\n\n## A\n\none\n\n### A1\n\ndeeper\n\n## B\n\ntwo\n";
        let a = section(body, "a").unwrap();
        assert_eq!(&body[a], "## A\n\none\n\n### A1\n\ndeeper\n\n");
        let b = section(body, "B").unwrap();
        assert_eq!(&body[b], "## B\n\ntwo\n");
        assert_eq!(section(body, "Top#A#A1").map(|r| &body[r]), Some("### A1\n\ndeeper\n\n"));
        assert_eq!(section(body, "C"), None);
    }

    #[test]
    fn a_heading_matches_by_its_text_without_formatting() {
        let body = "## Step 2: `cargo` *build*\n\ntext\n";
        assert_eq!(section(body, "step-2-cargo-build"), Some(0..body.len()));
    }

    #[test]
    fn headings_in_code_are_not_headings() {
        assert_eq!(section("```\n## Fake\n```\n", "Fake"), None);
    }

    #[test]
    fn heading_paths_match_every_part() {
        let headings = [(1, "Top"), (2, "A"), (3, "Intro"), (2, "B"), (3, "Intro"), (2, "C"), (2, "D"), (3, "Under D")];
        let find = |fragment| find(headings, fragment);
        assert_eq!(find("Intro"), Some(2));
        assert_eq!(find("A#Intro"), Some(2));
        assert_eq!(find("B#Intro"), Some(4));
        assert_eq!(find("Top#B#Intro"), Some(4));
        assert_eq!(find("b#INTRO"), Some(4));
        // Each part must be deeper than the last, and come after it.
        assert_eq!(find("A#B"), None);
        assert_eq!(find("Intro#A"), None);
        assert_eq!(find("B#Nowhere"), None);
        // But it needn't sit inside it, as in Obsidian.
        assert_eq!(find("C#Under D"), Some(7));
        assert_eq!(find("A##Intro"), Some(2));
        assert_eq!(find(""), None);
        assert_eq!(find("#"), None);
    }

    #[test]
    fn sections_follow_a_heading_path() {
        let body = "## A\n\n### Intro\n\na\n\n## B\n\n### Intro\n\nb\n";
        assert_eq!(section(body, "B#Intro").map(|r| &body[r]), Some("### Intro\n\nb\n"));
        assert_eq!(section(body, "A#Intro").map(|r| &body[r]), Some("### Intro\n\na\n\n"));
    }

    #[test]
    fn headings_in_quotes_and_lists_count() {
        let body = "> ## Quoted\n>\n> text\n\n- ## Listed\n";
        assert_eq!(section(body, "Quoted").map(|r| r.start), Some(2));
        assert!(section(body, "Listed").is_some());
    }

    #[test]
    fn the_first_of_two_same_headings_wins() {
        let body = "## Same\n\none\n\n## Same\n\ntwo\n";
        assert_eq!(section(body, "same").map(|r| &body[r]), Some("## Same\n\none\n\n"));
    }

    #[test]
    fn the_last_segment_of_a_path() {
        assert_eq!(last_segment("Part#Subpart"), "Subpart");
        assert_eq!(last_segment("Only"), "Only");
    }
}
