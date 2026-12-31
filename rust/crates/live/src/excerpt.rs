//! The parts of a note that links can lead to by a name of their own: paragraphs and the items of lists.
//!
//! Such a name stands at the end of the block, as in `some words ^name`, or alone on the line below it.
//!
//! Swift: MarkdownExcerpt.swift

use crate::{
    Note,
    parse::{Kind, block_name},
};
use std::ops::Range;

/// A block with a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    /// The whole paragraph or item, with its name.
    pub range: Range<usize>,
}

/// A block that a link could lead to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linkable {
    pub range: Range<usize>,
    pub name: Option<String>,
    /// Without the name.
    pub words: String,
}

/// Where the words begin, after the properties at the top.
pub fn body_start(text: &str) -> usize {
    if text.starts_with("---") { start_of_body(text, &Note::of(text, true)) } else { 0 }
}

fn start_of_body(text: &str, note: &Note) -> usize {
    let properties = note.parts.iter().find(|part| part.kind == Kind::Properties);
    properties.map_or(0, |part| (part.range.end + 1).min(text.len()))
}

pub fn blocks(text: &str) -> Vec<Block> {
    if text.contains('^') { named_blocks(text, &Note::of(text, true)) } else { Vec::new() }
}

/// Where the block with this name is. It does not matter how the name is capitalised.
pub fn find(text: &str, name: &str) -> Option<Range<usize>> {
    blocks(text).into_iter().find(|block| block.name.eq_ignore_ascii_case(name)).map(|block| block.range)
}

fn named_blocks(text: &str, note: &Note) -> Vec<Block> {
    let names = note.parts.iter().filter(|part| part.kind == Kind::BlockName).map(|part| part.range.clone());
    let body = start_of_body(text, note);
    let name_of = |range: Range<usize>| {
        let name = text[range.clone()].trim().trim_start_matches('^').to_owned();
        let block = block_ending_at(range.start, text);
        // The properties can stand right above it.
        Block { name, range: block.start.max(body)..block.end }
    };
    names.map(name_of).collect()
}

/// Every paragraph and every item of a list. Headings have links of their own.
pub fn linkable(text: &str) -> Vec<Linkable> {
    let note = Note::of(text, true);
    let code = note.parts.iter().filter(|part| matches!(part.kind, Kind::Code { .. }));
    let code: Vec<Range<usize>> = code.map(|part| part.range.clone()).collect();
    let named = named_blocks(text, &note);
    let mut found = Vec::new();
    let body = start_of_body(text, &note);
    let mut position = body;
    while position < text.len() {
        let line = line_at(position, text);
        position = line.end;
        let words = &text[line.clone()];
        let is_code = code.iter().any(|code| code.start < line.end && line.start < code.end);
        if is_code || words.trim().is_empty() || starts_alone(words) {
            continue;
        }
        let around = block_around(line.clone(), text, true);
        let range = trimmed(around.start.max(body)..around.end, text);
        // Items within another item can be linked to as well.
        let is_item = item_indent(words).is_some();
        if !is_item {
            position = position.max(line_at(range.end, text).end);
        }
        let own = if is_item { trimmed(line, text) } else { range.clone() };
        let name = named.iter().find(|block| block.range.start == range.start).map(|block| block.name.clone());
        let words: Vec<&str> = text[own.clone()].lines().map(without_name).collect();
        let words = words.join("\n").trim().to_owned();
        if !words.is_empty() {
            found.push(Linkable { range: own, name, words });
        }
    }
    found
}

/// Where to put which words to give a block a name.
pub fn naming(range: &Range<usize>, name: &str, text: &str) -> (usize, String) {
    let is_other = text[range.clone()].trim_start_matches([' ', '\t']).starts_with(['|', '>']);
    // At the end of a table or a quote, the name would become a part of it.
    (range.end, if is_other { format!("\n\n^{name}") } else { format!(" ^{name}") })
}

fn without_name(line: &str) -> &str {
    block_name(line).map_or(line, |(start, _)| &line[..start])
}

fn block_ending_at(name: usize, text: &str) -> Range<usize> {
    let mut line = line_at(name, text);
    if !text[line.clone()].trim().starts_with('^') {
        return trimmed(block_around(line, text, false), text);
    }
    let end = line.end;
    // The block may be right above, or above one empty line.
    for _ in 0..2 {
        if line.start > 0 {
            line = line_at(line.start - 1, text);
            if !text[line.clone()].trim().is_empty() {
                break;
            }
        }
    }
    let is_empty = text[line.clone()].trim().is_empty();
    let start = if is_empty { name } else { block_around(line, text, false).start };
    trimmed(start..end, text)
}

/// The block that a line belongs to. `down` also looks for lines below it.
fn block_around(line: Range<usize>, text: &str, down: bool) -> Range<usize> {
    let words = &text[line.clone()];
    let Range { mut start, mut end } = line;
    let is_blank = |line: &str| line.trim().is_empty();
    if let Some(indent) = item_indent(words) {
        // What lies within an item belongs to it.
        while end < text.len() {
            let next = line_at(end, text);
            if is_blank(&text[next.clone()]) || indentation(&text[next.clone()]) <= indent {
                break;
            }
            end = next.end;
        }
    } else if !starts_alone(words) {
        while start > 0 {
            let above = line_at(start - 1, text);
            let words = &text[above.clone()];
            if is_blank(words) || starts_alone(words) {
                break;
            }
            start = above.start;
            if item_indent(words).is_some() {
                break;
            }
        }
        while down && end < text.len() {
            let next = line_at(end, text);
            let words = &text[next.clone()];
            if is_blank(words) || starts_alone(words) || item_indent(words).is_some() {
                break;
            }
            end = next.end;
        }
    }
    start..end
}

/// The line around a position, with its line break.
fn line_at(position: usize, text: &str) -> Range<usize> {
    let start = text[..position].rfind('\n').map_or(0, |index| index + 1);
    let end = text[position..].find('\n').map_or(text.len(), |index| position + index + 1);
    start..end
}

fn trimmed(range: Range<usize>, text: &str) -> Range<usize> {
    range.start..range.start + text[range].trim_end_matches(['\n', '\r']).len()
}

/// Headings and the fences of code are no part of what stands next to them.
fn starts_alone(line: &str) -> bool {
    let line = line.trim_start();
    let level = line.len() - line.trim_start_matches('#').len();
    let is_heading = (1..=6).contains(&level) && line[level..].starts_with(char::is_whitespace);
    is_heading || line.starts_with("```") || line.starts_with("~~~")
}

fn indentation(line: &str) -> usize {
    line.chars().map_while(|char| [(' ', 1), ('\t', 4)].iter().find(|(space, _)| *space == char).map(|it| it.1)).sum()
}

fn item_indent(line: &str) -> Option<usize> {
    let words = line.trim_start();
    let digits = words.len() - words.trim_start_matches(|char: char| char.is_ascii_digit()).len();
    let sign = if digits == 0 { words.starts_with(['-', '*', '+']) } else { words[digits..].starts_with(['.', ')']) };
    let is_item = sign && digits <= 9 && words[digits + 1..].starts_with(char::is_whitespace);
    is_item.then(|| indentation(line))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: MarkdownExcerptTests.swift
    #[test]
    fn names_belong_to_what_stands_before_them() {
        let named = |text: &str| -> Vec<(String, String)> {
            blocks(text).into_iter().map(|block| (block.name, text[block.range].to_owned())).collect()
        };
        let one = |name: &str, block: &str| vec![(name.to_owned(), block.to_owned())];
        assert_eq!(named("# T\nfirst\nsecond ^a\nthird"), one("a", "first\nsecond ^a"));
        assert_eq!(named("- one\n- two ^b\n  - in it\n- three"), one("b", "- two ^b\n  - in it"));
        assert_eq!(named("> quote\n> more\n\n^c\n"), one("c", "> quote\n> more\n\n^c"));
        assert_eq!(named("| a |\n|---|\n^d"), one("d", "| a |\n|---|\n^d"));
        assert_eq!(named("```\nx ^e\n```\n\na: b ^f"), one("f", "a: b ^f"));
        assert_eq!(find("Words ^Name", "name"), Some(0..11));
        assert_eq!(find("Words", "name"), None);
    }

    #[test]
    fn everything_that_is_read_can_be_linked_to() {
        let text = "---\na: b\n---\none\ntwo ^x\n\n- item\n  - inner ^y\n\n```\ncode\n```\nlast";
        let found: Vec<(String, Option<String>)> =
            linkable(text).into_iter().map(|block| (block.words, block.name)).collect();
        let expected = [("one\ntwo", Some("x")), ("- item", None), ("- inner", Some("y")), ("last", None)];
        assert_eq!(found, expected.map(|(words, name)| (words.to_owned(), name.map(str::to_owned))));
        assert!(linkable(text).iter().all(|block| body_start(text) <= block.range.start));
    }

    #[test]
    fn a_name_goes_where_it_changes_nothing() {
        assert_eq!(naming(&(0..3), "a", "abc\nd"), (3, " ^a".to_owned()));
        assert_eq!(naming(&(0..7), "a", "> quote"), (7, "\n\n^a".to_owned()));
    }
}
