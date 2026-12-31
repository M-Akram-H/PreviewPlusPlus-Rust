//! A note as its readers get it, still in Markdown: without what only the writer sees.
//!
//! Every line keeps its number, so what is said about lines is true for the note itself as well.
//!
//! Swift: readable in MarkdownExcerpt.swift, renderBodyHTML in MarkdownHTMLRenderer+Blocks.swift

use crate::syntax::Lines;
use live::Note;
use std::{borrow::Cow, ops::Range};

pub(crate) struct Readable<'a> {
    pub text: Cow<'a, str>,
    /// Where the footnotes begin that were taken out of their lines, and which lines these were.
    pub footnotes: Vec<(usize, usize)>,
}

/// Without `%%comments%%` and the names of blocks.
pub(crate) fn without_hidden(text: &str) -> Cow<'_, str> {
    if !text.contains("%%") && !text.contains('^') {
        return Cow::Borrowed(text);
    }
    let hidden = Note::of(text, true).hidden().map(|range| (range.clone(), breaks(&text[range]))).collect();
    edited(text, hidden)
}

/// The same, with all that the Markdown parser does not know written in a way that it does.
pub(crate) fn readable(text: &str) -> Readable<'_> {
    if !text.contains("%%") && !text.contains('^') && !text.contains("[] ") {
        return Readable { text: Cow::Borrowed(text), footnotes: Vec::new() };
    }
    let note = Note::of(text, true);
    let mut edits: Vec<(Range<usize>, String)> =
        note.hidden().map(|range| (range.clone(), breaks(&text[range]))).collect();
    edits.extend(note.empty_boxes(text).map(|end| (end..end, " ".to_owned())));
    let lines = Lines::of(text);
    let mut footnotes: Vec<(usize, String)> = Vec::new();
    let mut number = 0;
    for range in note.footnotes() {
        // It gets the next number that is free.
        let label = loop {
            number += 1;
            let label = format!("[^{number}]");
            if !text.contains(&label) {
                break label;
            }
        };
        let words = without_hidden(&text[range.start + 2..range.end - 1]).trim().to_owned();
        footnotes.push((lines.at(range.start), format!("{label}: {words}")));
        edits.push((range, label));
    }
    let mut text = edited(text, edits);
    let mut places = Vec::new();
    for (line, footnote) in footnotes {
        let text = text.to_mut();
        text.push_str("\n\n");
        places.push((text.len(), line));
        text.push_str(&footnote);
    }
    Readable { text, footnotes: places }
}

fn breaks(text: &str) -> String {
    "\n".repeat(text.matches('\n').count())
}

/// What lies within something that is replaced goes with it.
fn edited(text: &str, mut edits: Vec<(Range<usize>, String)>) -> Cow<'_, str> {
    if edits.is_empty() {
        return Cow::Borrowed(text);
    }
    edits.sort_by_key(|(range, _)| (range.start, std::cmp::Reverse(range.end)));
    let mut result = String::with_capacity(text.len() + edits.len());
    let mut position = 0;
    for (range, words) in edits {
        if range.start >= position {
            result.push_str(&text[position..range.start]);
            result.push_str(&words);
            position = range.end;
        }
    }
    result.push_str(&text[position..]);
    Cow::Owned(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_their_numbers() {
        assert_eq!(readable("a %%b\nc%% d\ne ^f").text, "a \n d\ne");
        assert_eq!(readable("- [] a\n- [ ]\n- [x] b").text, "- [ ] a\n- [ ]\n- [x] b");
        assert!(matches!(readable("x^2 and [] and 5%% off").text, Cow::Borrowed(_)));
    }

    #[test]
    fn footnotes_get_the_next_free_number() {
        let found = readable("a^[one %%no%%] b[^2] c^[three]\n\n[^2]: two");
        assert_eq!(found.text, "a[^1] b[^2] c[^3]\n\n[^2]: two\n\n[^1]: one\n\n[^3]: three");
        assert_eq!(found.footnotes.iter().map(|(_, line)| *line).collect::<Vec<_>>(), [0, 0]);
    }
}
