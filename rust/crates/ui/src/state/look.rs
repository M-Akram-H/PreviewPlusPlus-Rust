//! Whether the window is light or dark (Swift: SystemAppearanceWave.swift).

use super::{App, OpenDocument, Screen};
use crate::{
    browser::{pause, wave},
    notes::scroller_of,
};
use leptos::prelude::*;
use model::{book, settings::Theme};
use std::time::Duration;
use web_sys::Element;

/// Time for the documents to draw their new look behind the old one.
const REDRAW: Duration = Duration::from_millis(80);

impl App {
    /// Follows the settings and the system. Notes and books on the screen change in a wave.
    pub(super) fn follow_look(self, system_is_dark: Signal<bool>) {
        let wanted = move || match self.settings.with(|settings| settings.theme) {
            Theme::System => system_is_dark.get(),
            Theme::Light => false,
            Theme::Dark => true,
        };
        Effect::new(move || {
            let is_dark = wanted();
            if is_dark == self.is_dark.get_untracked() {
                return;
            }
            if self.screen.get_untracked() == Screen::Starting {
                return self.is_dark.set(is_dark);
            }
            wave(untrack(|| self.documents_that_follow()), async move {
                // It may be back to what it was by now.
                self.is_dark.set(untrack(wanted));
                pause(REDRAW).await;
            });
        });
    }

    /// The notes and books on the screen that are as light or dark as the window.
    fn documents_that_follow(self) -> Vec<Element> {
        let panes = self.session.with(|session| {
            let tab = session.tabs.iter().find(|tab| Some(tab.id) == session.active_tab);
            tab.map(|tab| tab.panes.iter().map(|pane| (pane.id, pane.kind)).collect::<Vec<_>>()).unwrap_or_default()
        });
        let place = |(pane, kind)| match self.document(pane)? {
            OpenDocument::Note(editor) if self.fixed_appearance(kind).is_none() => scroller_of(editor),
            OpenDocument::Book(book) if book.look().theme == book::Theme::Auto => book.frame.get().map(Into::into),
            _ => None,
        };
        panes.into_iter().filter_map(place).collect()
    }
}
