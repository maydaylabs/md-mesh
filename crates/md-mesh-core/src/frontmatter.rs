//! YAML front matter: Obsidian's "properties", which reading clients hide
//! (spec §3.10). Copied from Amber's `amber-core` at `5a2c5df`.

/// Splits front matter off the top of a note: `(front matter, body)`.
///
/// Front matter is a `---` line at the very top, closed by a `---` or `...`
/// line. Without the closing line there is none, and the whole text is body.
pub fn split(text: &str) -> (Option<&str>, &str) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split_inclusive('\n');
    match lines.next() {
        Some(first) if first.trim_end() == "---" => {}
        _ => return (None, text),
    }
    let start = text.find('\n').map_or(text.len(), |i| i + 1);
    let mut offset = start;
    for line in lines {
        let next = offset + line.len();
        if matches!(line.trim_end(), "---" | "...") {
            return (Some(&text[start..offset]), &text[next..]);
        }
        offset = next;
    }
    (None, text)
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn strips_front_matter() {
        assert_eq!(split("---\ntags: [a]\n---\n# Hi\n"), (Some("tags: [a]\n"), "# Hi\n"));
        assert_eq!(split("---\r\na: 1\r\n...\r\nbody"), (Some("a: 1\r\n"), "body"));
        assert_eq!(split("\u{feff}---\n---\nbody"), (Some(""), "body"));
    }

    #[test]
    fn leaves_other_text_alone() {
        assert_eq!(split("# No front matter\n"), (None, "# No front matter\n"));
        assert_eq!(split("---\nnever closed\n"), (None, "---\nnever closed\n"));
        assert_eq!(split("text\n---\na\n---\n"), (None, "text\n---\na\n---\n"));
        assert_eq!(split(""), (None, ""));
    }
}
