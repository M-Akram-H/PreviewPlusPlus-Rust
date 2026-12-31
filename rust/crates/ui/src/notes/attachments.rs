//! Links to files that were brought into a note.
//!
//! Swift: insertAttachmentLinks in WorkspaceSessionController+Markdown.swift

use super::{editing::Change, offsets::line_start};
use std::ops::Range;

/// Puts `links` into the text. With `is_block` they get lines of their own, and the cursor goes below them: a player
/// shows as its source for as long as the cursor is in its line.
pub fn attached(text: &str, selection: Range<usize>, links: &str, is_block: bool) -> Change {
    if !is_block {
        return Change::insert(selection, links);
    }
    let before = &text[line_start(text, selection.start)..selection.start];
    let (starts_line, ends_line) = (before.trim().is_empty(), text[selection.end..].starts_with('\n'));
    let words = format!("{}{links}{}", if starts_line { "" } else { "\n" }, if ends_line { "" } else { "\n" });
    let mut change = Change::insert(selection, &words);
    if ends_line {
        change.selection = change.selection.end + 1..change.selection.end + 1;
    }
    change
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_stand_on_their_own() {
        let put = |text: &str, at: usize, is_block| {
            let change = attached(text, at..at, "![[a.mp3]]", is_block);
            (change.apply(text), change.selection.start)
        };
        assert_eq!(put("ab", 1, false), ("a![[a.mp3]]b".into(), 11));
        assert_eq!(put("ab", 1, true), ("a\n![[a.mp3]]\nb".into(), 13));
        assert_eq!(put("a\n\nb", 2, true), ("a\n![[a.mp3]]\nb".into(), 13));
        assert_eq!(put("", 0, true), ("![[a.mp3]]\n".into(), 11));
    }
}
