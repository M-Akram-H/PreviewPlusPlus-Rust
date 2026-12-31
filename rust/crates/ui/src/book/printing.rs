//! Prints the chapter on screen (Swift: printChapter in EPUBSelectionReader.swift).

use super::document::BookDocument;
use leptos::prelude::*;

impl BookDocument {
    /// The page in the frame prints by itself. How it looks on paper is at the end of its style.
    pub fn print(self) {
        let Some(frame) = self.frame.get_untracked().filter(|_| self.is_shown.get_untracked()) else { return };
        let (Some(window), Some(page)) = (frame.content_window(), frame.content_document()) else { return };
        // Files that are printed instead of paper get the name of the page.
        let title = page.title();
        page.set_title(&untrack(|| self.title()).unwrap_or_else(|| title.clone()));
        if window.print().is_err() {
            self.app.fail("The chapter could not be printed.");
        }
        page.set_title(&title);
    }
}
