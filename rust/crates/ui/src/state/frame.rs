//! The frame around the page: full screen, and in the desktop app the buttons that the system
//! would otherwise draw (Swift: WindowChromeConfigurator.swift).
//!
//! In full screen and in Focus Mode, there is nothing around the document. `focus_mode.rs` is about the latter.

use super::App;
use crate::browser;
use leptos::prelude::*;

impl App {
    pub fn is_full_screen(self) -> bool {
        self.frame.get().is_full
    }

    /// Whether the window has no frame of its own, so that the page shows its buttons and corners.
    pub fn draws_frame(self) -> bool {
        self.is_desktop() && !self.is_full_screen() && !self.is_floating()
    }

    pub fn is_maximized(self) -> bool {
        self.frame.get().is_maximized
    }

    /// Whether the page gives the window corners like those of others. At the edges of the screen it
    /// has none, and Windows cuts them itself.
    pub fn has_round_corners(self) -> bool {
        let frame = self.frame.get();
        self.draws_frame() && !frame.is_maximized && !frame.is_tiled && !frame.is_on_windows
    }

    /// Whether the page has to say where the window can be made higher, because nobody else does.
    pub fn has_upper_edge(self) -> bool {
        let frame = self.frame.get();
        self.draws_frame() && frame.is_on_windows && !frame.is_maximized
    }

    /// Whether another window has the keyboard. The page cannot tell by itself, because it also loses
    /// the keyboard to the chapter of a book.
    pub fn is_behind(self) -> bool {
        self.frame.get().is_behind
    }

    pub fn toggle_full_screen(self) {
        if untrack(|| self.is_desktop()) {
            browser::tell_window("fullscreen");
        } else {
            browser::toggle_full_screen();
        }
    }

    /// Whether nothing but the document has a place in the window.
    pub fn hides_chrome(self) -> bool {
        self.is_full_screen() || self.is_focus_mode()
    }

    /// Entering or leaving full screen or Focus Mode begins without islands above the document.
    pub(super) fn keep_islands_down(self) {
        Effect::new(move |known: Option<(bool, bool)>| {
            let now = (self.is_full_screen(), self.is_focus_mode());
            if known.is_some_and(|known| known != now) {
                self.islands.hide();
            }
            now
        });
    }
}
