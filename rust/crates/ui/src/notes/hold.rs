//! Keeps the same words at the top when a note changes between writing and reading.
//!
//! Its lines have other heights then, and formulas, diagrams and pictures get theirs only after a while. So the place is
//! held for as long as the text stays the same, and found again whenever the note becomes higher or lower.

use super::{
    editor::Editor,
    position::{scroll_to, scroller_of, top},
};
use crate::{
    browser::{before_it_shows, on_resize},
    state::{App, OpenDocument},
};
use leptos::prelude::*;
use model::session::MarkdownMode;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    /// A line, and how much of it is above the top.
    place: f64,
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
}

impl Editor {
    fn hold_place(self) {
        let now = scroller_of(self).map_or(0, |scroller| scroller.scroll_top());
        // Going back and forth ends where it began, and not a little off.
        let held = self.held.get_value().filter(|held| !held.is_left(now)).map(|held| held.place);
        self.held.set_value(held.or_else(|| top(self)).map(|place| Held { place, at: None }));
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
        let place = if held.is_left(scroller.scroll_top()) { top(self) } else { Some(held.place) };
        let Some(place) = place else { return };
        scroll_to(self, place);
        self.held.set_value(Some(Held { place, at: Some(scroller.scroll_top()) }));
    }

    /// Goes to the place where the note was in another window. The text has just been loaded.
    pub(super) fn arrive_at(self, place: f64) {
        before_it_shows(move || {
            self.held.try_set_value(Some(Held { place, at: None }));
            self.stay();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_who_scrolls_gets_a_new_place() {
        let held = Held { place: 12.5, at: None };
        assert!(!held.is_left(900), "the note has just changed, and shows whatever it did before");
        let there = Held { at: Some(300), ..held };
        assert_eq!([298, 299, 300, 301, 302].map(|now| there.is_left(now)), [true, false, false, false, true]);
    }
}
