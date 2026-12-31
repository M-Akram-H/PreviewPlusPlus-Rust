//! Bookmarks on pages (Swift: WorkspaceSessionController+PDFPages.swift).

use crate::pdf::viewer::Viewer;
use leptos::prelude::*;
use model::pdf::PdfEdit;

impl Viewer {
    pub fn is_bookmarked(self, page: usize) -> bool {
        self.document.info.with(|info| info.as_ref().is_some_and(|info| info.is_bookmarked(page)))
    }

    pub fn toggle_bookmark(self, page: usize) {
        if self.document.is_locked() {
            return;
        }
        let is_on = !untrack(|| self.is_bookmarked(page));
        self.document.edit(PdfEdit::Bookmark { page, is_on });
        let done = if is_on { "Bookmarked" } else { "Removed the bookmark from" };
        self.app.tell(format!("{done} page {}", page + 1));
    }
}
