//! Keeps the same words at the top when a note changes between writing and reading.
//!
//! Its lines have other heights then, and formulas, diagrams and pictures get theirs only after a while. So the place is
//! held for as long as the text stays the same, and found again whenever the note becomes higher or lower.

use super::{
    editor::Editor,
    position::{scroll_to, scroller_of, top},
};
use crate::{
    browser::{before_it_shows, on_resize, style_value},
    state::{App, OpenDocument},
};
use leptos::prelude::*;
use model::session::MarkdownMode;
use uuid::Uuid;
use web_sys::Element;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    /// A line, and how much of it is above the top.
    place: f64,
    /// How far below the top it is to be, in pixels.
    below: f64,
    /// Where the note was scrolled to for that, once it was.
    at: Option<i32>,
}

impl Held {
    /// Whether somebody has scrolled since, to `now`. Then the place that shows is the one to hold.
    fn is_left(self, now: i32) -> bool {
        // Browsers round.
        self.at.is_some_and(|at| (at - now).abs() > 1)
    }
}

impl App {
    /// Changes between writing and reading a note.
    pub fn show_note_as(self, pane: Uuid, mode: MarkdownMode) {
        if let Some(OpenDocument::Note(editor)) = untrack(|| self.document(pane))
            && untrack(|| editor.document.mode()) != mode
        {
            editor.hold_place();
        }
        self.update_view(pane, |view| view.markdown_mode = mode);
    }

    /// The pills above the notes are about to come or go, together with everything around the documents. What is at the
    /// upper edge of a note stays there (Swift: holdScrollPositionThroughInsetChanges in DocumentChrome.swift).
    pub fn hold_notes(self) {
        let panes = self.session.with_untracked(|session| {
            session.active().map(|tab| tab.panes.iter().map(|pane| pane.id).collect::<Vec<_>>()).unwrap_or_default()
        });
        for pane in panes {
            if let Some(OpenDocument::Note(editor)) = untrack(|| self.document(pane)) {
                editor.hold_edge();
            }
        }
    }
}

/// How much of a note the pills cover.
fn covered(scroller: &Element) -> f64 {
    style_value(scroller, "--pills-height").trim().trim_end_matches("px").parse().unwrap_or(0.0)
}

impl Editor {
    fn hold_place(self) {
        let now = scroller_of(self).map_or(0, |scroller| scroller.scroll_top());
        // Going back and forth ends where it began, and not a little off.
        let held = self.held.get_value().filter(|held| !held.is_left(now));
        let held = held.or_else(|| top(self).map(|place| Held { place, below: 0.0, at: None }));
        self.held.set_value(held.map(|held| Held { at: None, ..held }));
    }

    /// A place is counted from below the pills, so going back to it would move the words by their height as well.
    fn hold_edge(self) {
        // A note at its beginning stays there.
        let Some(scroller) = scroller_of(self).filter(|scroller| scroller.scroll_top() > 0) else { return };
        let (now, before) = (scroller.scroll_top(), covered(&scroller));
        self.hold_place();
        let Some(held) = self.held.get_value() else { return };
        // Between two blocks, the way back to a place is not exact.
        scroll_to(self, held.place);
        let off = f64::from(scroller.scroll_top() - now);
        scroller.set_scroll_top(now);
        before_it_shows(move || {
            self.held.try_set_value(Some(Held { below: off + before - covered(&scroller), ..held }));
            self.stay();
        });
    }

    /// Forgets the place, because somebody wants to go to another one.
    pub(super) fn let_go(self) {
        self.held.set_value(None);
    }

    /// Goes back to the place when the note has got another height.
    pub(super) fn keep_place(self) {
        on_resize(self.page, move || self.stay());
        on_resize(self.host, move || self.stay());
        Effect::new(move || {
            self.document.text.track();
            self.let_go();
        });
    }

    fn stay(self) {
        let Some(held) = self.held.try_get_value().flatten() else { return };
        let Some(scroller) = scroller_of(self).filter(|scroller| scroller.client_height() > 0) else { return };
        let held = if held.is_left(scroller.scroll_top()) {
            top(self).map(|place| Held { place, below: 0.0, at: None })
        } else {
            Some(held)
        };
        let Some(held) = held else { return };
        scroll_to(self, held.place);
        if held.below != 0.0 {
            scroller.set_scroll_top(scroller.scroll_top() - held.below.round() as i32);
        }
        self.held.set_value(Some(Held { at: Some(scroller.scroll_top()), ..held }));
    }

    /// Goes to the place where the note was in another window. The text has just been loaded.
    pub(super) fn arrive_at(self, place: f64) {
        before_it_shows(move || {
            self.held.try_set_value(Some(Held { place, below: 0.0, at: None }));
            self.stay();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_who_scrolls_gets_a_new_place() {
        let held = Held { place: 12.5, below: 0.0, at: None };
        assert!(!held.is_left(900), "the note has just changed, and shows whatever it did before");
        let there = Held { at: Some(300), ..held };
        assert_eq!([298, 299, 300, 301, 302].map(|now| there.is_left(now)), [true, false, false, false, true]);
    }
}
