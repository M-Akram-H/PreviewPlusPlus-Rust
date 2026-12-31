//! What is folded away below headings.
//!
//! Folded lines stay in the text and on the page, only that nobody sees them. So searching, copying and saving work
//! with the whole note.
//!
//! Swift: MarkdownFolding.swift

use crate::parse::{Kind, Part};
use std::{collections::BTreeSet, ops::Range};

/// A heading that has something below it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// Where its line starts.
    pub heading: usize,
    /// Behind the last letter of its line.
    pub heading_end: usize,
    /// From the next line to the next heading that is as important. The last one ends behind the text, because it has
    /// an empty last line as well.
    pub body: Range<usize>,
}

impl Section {
    /// Whether a cursor or what is selected cannot be seen if this is folded.
    fn hides(&self, selection: &Range<usize>) -> bool {
        self.body.start <= selection.start
            && (selection.end < self.body.end || !selection.is_empty() && selection.end == self.body.end)
    }
}

pub fn sections(text: &str, parts: &[Part]) -> Vec<Section> {
    let headings: Vec<_> = parts
        .iter()
        .filter_map(|part| match part.kind {
            Kind::Heading { level } => Some((level, &part.range)),
            _ => None,
        })
        .collect();
    let section = |(index, (level, range)): (usize, &(usize, &Range<usize>))| {
        let start = range.end + text[range.end..].find('\n')? + 1;
        let next = headings[index + 1..].iter().find(|(other, _)| other <= level);
        let body = start..next.map_or(text.len() + 1, |(_, next)| next.start);
        (body.end.min(text.len()) > start).then_some(Section { heading: range.start, heading_end: range.end, body })
    };
    headings.iter().enumerate().filter_map(section).collect()
}

/// Which headings are folded, by where their lines start in a text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folds {
    headings: BTreeSet<usize>,
    text: String,
}

impl Folds {
    pub fn is_empty(&self) -> bool {
        self.headings.is_empty()
    }

    pub fn is_folded(&self, section: &Section) -> bool {
        self.headings.contains(&section.heading)
    }

    /// Folds these sections and returns where the cursor has to go, if it would no longer be seen: to the end of the
    /// outermost heading around it.
    pub fn fold<'a>(
        &mut self,
        text: &str,
        sections: impl Iterator<Item = &'a Section>,
        selection: &Range<usize>,
    ) -> Option<usize> {
        text.clone_into(&mut self.text);
        let mut cursor = None;
        for section in sections {
            self.headings.insert(section.heading);
            if cursor.is_none() && section.hides(selection) {
                cursor = Some(section.heading_end);
            }
        }
        cursor
    }

    pub fn unfold(&mut self, section: &Section) {
        self.headings.remove(&section.heading);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// A fold belongs to its heading, also after something was written above it. Folds around the cursor open, and
    /// those are forgotten whose heading is gone.
    pub fn follow(&mut self, text: &str, sections: &[Section], selection: &Range<usize>) {
        if self.is_empty() {
            return;
        }
        if self.text != text {
            let headings = std::mem::take(&mut self.headings);
            self.headings = headings.into_iter().filter_map(|heading| moved(heading, &self.text, text)).collect();
            text.clone_into(&mut self.text);
        }
        self.headings
            .retain(|heading| sections.iter().any(|section| section.heading == *heading && !section.hides(selection)));
    }

    /// What is not to be seen, in order. Folds within others do not count.
    pub fn hidden(&self, sections: &[Section]) -> Vec<Range<usize>> {
        let mut hidden: Vec<Range<usize>> = Vec::new();
        for section in sections.iter().filter(|section| self.is_folded(section)) {
            if hidden.last().is_none_or(|outer| outer.end <= section.heading) {
                hidden.push(section.body.clone());
            }
        }
        hidden
    }
}

/// Where the start of a line is after a change. `None` if it was part of the change.
fn moved(position: usize, old: &str, new: &str) -> Option<usize> {
    let (before, after) = (old.as_bytes(), new.as_bytes());
    let same_start = before.iter().zip(after).take_while(|(old, new)| old == new).count();
    let most = before.len().min(after.len()) - same_start;
    let same_end = before.iter().rev().zip(after.iter().rev()).take(most).take_while(|(old, new)| old == new).count();
    if position < same_start || position == same_start && same_start == before.len() {
        Some(position)
    } else {
        (position >= before.len() - same_end).then(|| position + after.len() - before.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Note;

    const TEXT: &str = "# A\none\n## B\ntwo\n## C\n# D\nend\n";

    fn found(text: &str) -> Vec<(&str, &str)> {
        let note = Note::of(text, false);
        let words = |section: &Section| {
            (&text[section.heading..section.heading_end], &text[section.body.start..section.body.end.min(text.len())])
        };
        note.sections().iter().map(words).collect()
    }

    #[test]
    fn a_section_ends_at_a_heading_that_is_as_important() {
        assert_eq!(found(TEXT), [("# A", "one\n## B\ntwo\n## C\n"), ("## B", "two\n"), ("# D", "end\n")]);
        assert!(found("# A\n").is_empty() && found("# A").is_empty() && found("text\n# A\n# B").is_empty());
        assert_eq!(found("# A\n```\n# no heading\n```"), [("# A", "```\n# no heading\n```")]);
    }

    #[test]
    fn the_cursor_leaves_what_is_folded() {
        let note = Note::of(TEXT, false);
        let at = |words: &str| TEXT.find(words).unwrap();
        let fold = |selection: Range<usize>| Folds::default().fold(TEXT, note.sections().iter(), &selection);
        assert_eq!(fold(at("two")..at("two")), Some(3), "to the outermost heading");
        assert_eq!(fold(TEXT.len()..TEXT.len()), Some(at("# D") + 3));
        assert_eq!(fold(at("# D")..at("# D")), None);
        assert_eq!(fold(0..TEXT.len()), None);
    }

    #[test]
    fn folds_move_with_the_text_and_open_for_the_cursor() {
        let mut folds = Folds::default();
        folds.fold(TEXT, Note::of(TEXT, false).sections().iter(), &(0..0));
        let mut follow = |text: &str, cursor: usize| {
            let note = Note::of(text, false);
            folds.follow(text, note.sections(), &(cursor..cursor));
            folds
                .hidden(note.sections())
                .iter()
                .map(|range| &text[range.start..range.end.min(text.len())])
                .collect::<Vec<_>>()
                .join("|")
        };
        assert_eq!(follow(TEXT, 0), "one\n## B\ntwo\n## C\n|end\n");
        assert_eq!(follow(&format!("new\n{TEXT}"), 0), "one\n## B\ntwo\n## C\n|end\n");
        assert_eq!(follow(TEXT, 5), "two\n|end\n", "the cursor opens the first one");
        assert_eq!(follow(&TEXT.replace("## B", "B"), 0), "end\n", "without a heading, there is no fold");
    }
}
