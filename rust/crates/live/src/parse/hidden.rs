//! What the Markdown parser does not know because it is not meant for readers, and footnotes within a line:
//!
//! * `%%a comment%%`, also over several lines
//! * ` ^name` at the end of a line, which links can lead to
//! * `^[a footnote right where it belongs]`
//!
//! Swift: MarkdownExcerpt.swift, tokenize in MarkdownSyntaxHighlighter.swift

use super::{Kind, Part};
use std::ops::Range;

pub fn find(text: &str, parts: &mut Vec<Part>) {
    if !text.contains("%%") && !text.contains('^') {
        return;
    }
    let is_taken = |part: &&Part| {
        // In a formula `^2` is a power, and `%` begins a comment of its own.
        matches!(part.kind, Kind::Code { .. } | Kind::Properties | Kind::Formula { .. } | Kind::Escape)
            || matches!(part.kind, Kind::Styled { class: "code", .. })
    };
    let taken: Vec<Range<usize>> = parts.iter().filter(is_taken).map(|part| part.range.clone()).collect();
    let comments: Vec<Range<usize>> = comments(text).filter(|range| !meets(&taken, range)).collect();
    parts.retain(|part| !meets(&comments, &part.range) || lies_around(&part.range, &comments));

    let mut found = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let is_free = |range: &Range<usize>| !meets(&taken, range) && !meets(&comments, range);
        for (index, _) in line.match_indices("^[") {
            let range = start + index..start + index + footnote(&line[index..]).unwrap_or_default();
            if range.len() > 3 && is_free(&(range.start..range.start + 2)) && is_free(&(range.end - 1..range.end)) {
                found.push(Part::new(range, Kind::Footnote));
            }
        }
        if let Some((from, _)) = block_name(line) {
            let range = start + from..start + line.trim_end().len();
            if is_free(&range) {
                found.push(Part::new(range, Kind::BlockName));
            }
        }
        start += line.len() + 1;
    }
    found.extend(comments.into_iter().map(|range| Part::new(range, Kind::Aside)));
    if !found.is_empty() {
        parts.append(&mut found);
        parts.sort_by_key(|part| (part.range.start, std::cmp::Reverse(part.range.end)));
    }
}

fn meets(ranges: &[Range<usize>], range: &Range<usize>) -> bool {
    ranges.iter().any(|other| other.start < range.end && range.start < other.end)
}

/// Whether a comment is within a part, such as bold words, rather than the other way round.
fn lies_around(part: &Range<usize>, comments: &[Range<usize>]) -> bool {
    comments.iter().all(|comment| part.start <= comment.start && comment.end <= part.end || !meets_one(comment, part))
}

fn meets_one(one: &Range<usize>, other: &Range<usize>) -> bool {
    one.start < other.end && other.start < one.end
}

fn comments(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut position = 0;
    std::iter::from_fn(move || {
        let start = position + text[position..].find("%%")?;
        let end = start + 2 + text[start + 2..].find("%%")? + 2;
        position = end;
        Some(start..end)
    })
}

/// The length of the footnote that `text` begins with. Links in it have brackets of their own.
fn footnote(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (index, char) in text.char_indices() {
        match char {
            '[' => depth += 1,
            ']' if depth == 1 => return Some(index + 1),
            ']' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The name at the end of a line, and where it begins, with the space before it. `^name` can also stand alone below
/// what it names.
pub fn block_name(line: &str) -> Option<(usize, &str)> {
    let (before, name) = line.trim_end().rsplit_once('^')?;
    let is_name = !name.is_empty() && name.chars().all(|char| char.is_ascii_alphanumeric() || char == '-');
    let words = before.trim_end_matches([' ', '\t']);
    let is_apart = before.is_empty() || !words.is_empty() && words.len() < before.len();
    (is_name && is_apart).then_some((words.len(), name))
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn found(text: &str) -> Vec<(&str, Kind)> {
        let is_ours = |part: &Part| matches!(part.kind, Kind::Aside | Kind::Footnote | Kind::BlockName);
        let parts = Note::of(text, true).parts.into_iter().filter(is_ours);
        parts.map(|part| (&text[part.range], part.kind)).collect()
    }

    #[test]
    fn comments_hide_everything_in_them() {
        assert_eq!(found("a %%b **c**%% d"), [("%%b **c**%%", Kind::Aside)]);
        let text = "%%\n# no title\n- no item\n%%\n# Title";
        let kinds: Vec<Kind> = Note::of(text, true).parts.into_iter().map(|part| part.kind).collect();
        assert_eq!(kinds, [Kind::Aside, Kind::Heading { level: 1 }]);
        // Bold words may have a comment in them.
        assert_eq!(Note::of("**a %%b%% c**", true).parts.len(), 2);
    }

    #[test]
    fn code_and_formulas_have_no_comments() {
        for text in
            ["`a %%b%%`", "```\n%%a%%\nb ^c\n```", "$$\nx %% y %%\n$$", "$x ^2$", "---\na: b ^c\n---", "50%% of"]
        {
            assert_eq!(found(text), [], "{text}");
        }
    }

    #[test]
    fn names_stand_at_the_end_of_a_line() {
        assert_eq!(found("some words ^a-1\nmore"), [(" ^a-1", Kind::BlockName)]);
        assert_eq!(found("^alone"), [("^alone", Kind::BlockName)]);
        for text in ["x^2", "a ^b c", "a ^", "  ^a", "[[#^a]]"] {
            assert_eq!(found(text), [], "{text}");
        }
    }

    #[test]
    fn footnotes_can_have_links_in_them() {
        assert_eq!(found("a^[see [[Other]] and [b](c)] d"), [("^[see [[Other]] and [b](c)]", Kind::Footnote)]);
        assert_eq!(found(r"a \^[b] `^[c]` ^[] x^2"), []);
    }
}
