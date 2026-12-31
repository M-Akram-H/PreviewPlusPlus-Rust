//! Finding what is selected, and replacing what was found.
//!
//! Swift: searchForSelection and replaceMatches in WorkspaceSessionController+Search.swift,
//! replaceText in MarkdownEditorController.swift

use super::{editing::Change, editor::Editor, position::line_at};
use crate::browser;
use find::Pattern;
use leptos::prelude::*;
use model::{document::DocumentKind, session::MarkdownMode};
use rtf::Runs;
use std::ops::Range;

impl Editor {
    /// Opens the find bar for what is selected, so that it need not be typed again.
    pub fn open_find(self) {
        // While the bar or another field has the keyboard, what is typed there counts.
        if !browser::is_typing_elsewhere(self.host.get_untracked().as_deref()) {
            self.look_for_selection();
        }
        self.find.open();
    }

    pub fn open_replace(self) {
        self.find.is_replacing.set(true);
        self.open_find();
    }

    /// The selected place becomes the current match, so nothing scrolls.
    fn look_for_selection(self) {
        let Some((words, start)) = self.words_to_find() else { return };
        let (find, options) = (self.find, self.find.options.get_untracked());
        // A query that already finds the selection, such as a regular expression, is left as it was typed.
        let is_found = Pattern::new(&find.query.get_untracked(), options)
            .ok()
            .flatten()
            .is_some_and(|pattern| pattern.ranges(&words, 1).first() == Some(&(0..words.len())));
        if !is_found {
            find.query.set(Pattern::plain(&words, options));
        }
        let known = self.matches.with_untracked(|matches| matches.iter().position(|found| found.start >= start));
        match known.filter(|_| is_found && find.is_open.get_untracked()) {
            Some(index) => find.current.set(index),
            None => self.starts_at.set_value(Some(start)),
        }
    }

    /// The selected words within a line, and where they are in the text.
    fn words_to_find(self) -> Option<(String, usize)> {
        let (words, start) = if untrack(|| self.document.mode()) == MarkdownMode::Read {
            (browser::selected_text()?, line_at(self, &browser::selected_element()?)?)
        } else {
            let range = self.selection();
            (self.document.text.with_untracked(|text| text[range.clone()].to_owned()), range.start)
        };
        (!words.contains('\n') && !words.trim().is_empty()).then_some((words, start))
    }

    /// Whether the find bar offers to replace something. JSON that is shown neatly only has to be shown as it is.
    pub fn can_replace(self) -> bool {
        let document = self.document;
        document.is_writable() || document.kind == DocumentKind::Json && !document.app.is_floating()
    }

    /// Replaces the match that is shown and goes on to the next one, or replaces them all.
    pub fn replace(self, is_all: bool) {
        let (find, document) = (self.find, self.document);
        let app = document.app;
        if untrack(|| document.json.is_spread()) {
            return app.tell("Click Raw to change the file as it is written.");
        }
        let pattern = Pattern::new(&find.query.get_untracked(), find.options.get_untracked());
        let Some(pattern) = pattern.ok().flatten().filter(|_| untrack(|| document.is_writable())) else { return };
        let template = find.replacement.get_untracked();
        let mut edits = document.text.with_untracked(|text| pattern.replacements(text, &template));
        let Some(last) = edits.len().checked_sub(1) else { return };
        if is_all {
            self.make_all(&edits);
            find.current.set(0);
            return app.tell(if last == 0 {
                "Replaced 1 match".into()
            } else {
                format!("Replaced {} matches", last + 1)
            });
        }
        let (range, new) = edits.swap_remove(find.current.get_untracked().min(last));
        // The new words can match as well, as when "a" becomes "aa". The search goes on after them.
        let place = range.start + new.len();
        self.make_all(&[(range, new)]);
        let left = document.text.with_untracked(|text| pattern.ranges(text, usize::MAX));
        let next = left.iter().position(|found| found.start >= place).unwrap_or(0);
        find.total.set(Some(left.len()));
        find.current.set(next);
        self.matches.set(left);
        self.show_match(next);
    }

    /// Changes several places, which are in order, in one step for undo.
    fn make_all(self, edits: &[(Range<usize>, String)]) {
        let Some((change, look)) = self.document.text.with_untracked(|text| {
            let change = joined(text, edits)?;
            let look = self.is_rich().then(|| self.document.rich.runs.with_untracked(|runs| look_of(runs, edits)));
            Some((change, look))
        }) else {
            return;
        };
        self.rewrite(change, look, false);
        self.refresh();
    }
}

/// One change from the first place to the last.
fn joined(text: &str, edits: &[(Range<usize>, String)]) -> Option<Change> {
    let (first, last) = (edits.first()?.0.start, edits.last()?.0.end);
    let mut new = String::new();
    let mut place = first;
    for (range, words) in edits {
        new.push_str(&text[place..range.start]);
        new.push_str(words);
        place = range.end;
    }
    let end = first + new.len();
    Some(Change { range: first..last, text: new, selection: end..end })
}

/// How the same change looks in rich text: every place keeps the look that it began with.
fn look_of(runs: &Runs, edits: &[(Range<usize>, String)]) -> Runs {
    let mut look = Runs::default();
    let mut place = edits.first().map_or(0, |(range, _)| range.start);
    for (range, words) in edits {
        look.extend(&runs.slice(place..range.start));
        look.push(words.len(), runs.at(range.start).cloned().unwrap_or_default());
        place = range.end;
    }
    look
}

#[cfg(test)]
mod tests {
    use super::*;
    use rtf::Style;
    use std::sync::Arc;

    fn edits(places: &[(Range<usize>, &str)]) -> Vec<(Range<usize>, String)> {
        places.iter().map(|(range, text)| (range.clone(), (*text).to_owned())).collect()
    }

    /// Swift: MarkdownEditorControllerTests.testReplaceAllIsOneStepToUndo
    #[test]
    fn several_places_are_one_change() {
        let text = "a cat, a cat and a dog";
        let change = joined(text, &edits(&[(2..5, "mouse"), (9..12, "")])).unwrap();
        assert_eq!(change.apply(text), "a mouse, a  and a dog");
        assert_eq!((change.range, change.selection), (2..12, 11..11));
        assert!(joined(text, &[]).is_none());
    }

    #[test]
    fn every_place_keeps_its_look() {
        let bold = Arc::new(Style { bold: true, ..Style::default() });
        let mut runs = Runs::uniform(Arc::default(), 4);
        runs.push(3, bold.clone());
        runs.push(4, Arc::default());
        // "The cat ate" becomes "The mouse at": bold words stay bold, and only they do.
        let look = look_of(&runs, &edits(&[(4..7, "mouse"), (8..11, "at")]));
        assert_eq!(look.len(), 8);
        assert_eq!((look.at(4), look.at(5)), (Some(&bold), Some(&Arc::default())));
    }
}
