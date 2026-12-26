//! Which part of the document a view shows.

use super::Viewer;
use crate::{
    browser,
    pdf::geometry::{
        held::{middle, staying},
        layout::{Anchor, Layout},
    },
    state::Jump,
};
use leptos::prelude::*;
use model::{pdf::PageLinkTarget, search::Place};
use std::mem;

impl Viewer {
    /// Stays at the same words when the zoom, the window or the pane changes.
    pub(super) fn keep_place(self) {
        let is_waiting = StoredValue::new(false);
        Effect::new(move || {
            self.layout.track();
            // Everything that changes until the pages are drawn again is one move.
            if is_waiting.try_update_value(|is_waiting| mem::replace(is_waiting, true)) != Some(false) {
                return;
            }
            browser::before_it_shows(move || {
                is_waiting.try_set_value(false);
                let Some(place) = self.layout.try_with_untracked(|layout| self.staying(layout)) else { return };
                self.stage.resized(place);
                if self.held.try_update_value(Option::take).flatten().is_some() {
                    self.moved();
                } else {
                    // The reader is where they were, even if the new size has no room for that right now.
                    self.scroll.set(place.1);
                }
            });
        });
    }

    fn staying(self, layout: &Layout) -> (f64, f64) {
        staying(
            layout,
            self.held.get_value(),
            self.anchor.get_value(),
            self.middle.get_value(),
            self.size.get_untracked().0,
        )
    }

    /// The pages to draw. When they get a new size, this already goes by where they will be scrolled to. By the old
    /// position, those in view would be taken away for a moment, and come back without their pictures.
    pub fn visible(self) -> Vec<usize> {
        self.scroll.track();
        let height = self.size.get().1;
        self.layout.with(|layout| layout.visible(self.staying(layout).1, height))
    }

    pub(super) fn follow_jumps(self) {
        Effect::new(move || {
            // Without pages there is nowhere to go yet.
            if self.document.page_count() == 0 {
                return;
            }
            match self.app.take_jump(self.pane) {
                Some(Jump::Place(Place::Page(page))) => self.go_to(page),
                Some(Jump::Match { query, hit }) => {
                    if let Some(Place::Page(page)) = hit.place {
                        self.go_to(page);
                        self.go_to_match(query, page, hit.nth);
                    }
                }
                _ => {}
            }
        });
    }

    /// Called on every scroll event.
    pub fn scrolled(self) {
        if self.stage.scrolled() {
            self.moved();
        }
    }

    /// Called when the wheel turns to scroll.
    pub fn turned(self, event: &web_sys::WheelEvent) {
        self.stage.turned(event, move || self.moved());
    }

    /// Goes to a place on the pages, as the scroll bars ask for.
    pub fn scroll_to(self, place: (f64, f64)) {
        self.stage.go_to(place);
        self.moved();
    }

    /// Another part of the document shows.
    fn moved(self) {
        let ((left, top), width) = (self.stage.place(), self.size.get_untracked().0);
        self.middle.set_value(self.layout.with_untracked(|layout| middle(layout, left, width)));
        self.scrolled_at.set_value(js_sys::Date::now());
        let (anchor, page) =
            self.layout.with_untracked(|layout| (layout.anchor(top), layout.page_at(top, self.size.get_untracked().1)));
        self.anchor.set_value(anchor);
        self.scroll.set(top);
        if self.view.with_untracked(|view| view.page != page && view.pdf_layout.is_continuous()) {
            self.app.moved_to(self.pane, page, false);
            self.app.update_view(self.pane, |view| view.page = page);
        }
    }

    /// Whether scrolling goes on from one page to the next.
    pub fn is_continuous(self) -> bool {
        self.view.with_untracked(|view| view.pdf_layout.is_continuous())
    }

    /// Jumps to a page, which "Back" can undo.
    pub fn go_to(self, page: usize) {
        self.app.moved_to(self.pane, page.min(self.last_page()), true);
        self.show_page(page);
    }

    fn last_page(self) -> usize {
        untrack(|| self.document.page_count()).saturating_sub(1)
    }

    pub fn show_page(self, page: usize) {
        let page = page.min(self.last_page());
        self.anchor.set_value(Anchor { page, fraction: 0.0 });
        self.app.update_view(self.pane, |view| view.page = page);
        request_animation_frame(move || {
            if let Some(top) = self.layout.try_with_untracked(|layout| layout.top_of(page)) {
                self.stage.go_to((self.stage.place().0, top));
                self.moved();
            }
        });
    }

    /// Scrolls just far enough to show a point on a page.
    pub fn reveal(self, page: usize, y: f64) {
        if self.view.with_untracked(|view| !view.pdf_layout.is_continuous()) {
            return self.go_to(page);
        }
        let ((left, top), (_, height)) = (self.stage.place(), self.size.get_untracked());
        let target = self.layout.with_untracked(|layout| layout.placed(page).map(|placed| placed.y + y * layout.scale));
        if let Some(target) = target.filter(|target| *target < top + 90.0 || *target > top + height - 60.0) {
            self.stage.go_to((left, (target - height / 3.0).max(0.0)));
            self.moved();
        }
    }

    /// Turns the page, or both when two are open.
    pub fn step_page(self, by: isize) {
        let (page, layout) = self.view.with_untracked(|view| (view.page, view.pdf_layout));
        let columns = layout.columns();
        let page = (page / columns * columns).saturating_add_signed(by * columns as isize).min(self.last_page());
        self.app.moved_to(self.pane, page, false);
        self.show_page(page);
    }

    pub fn follow(self, target: &PageLinkTarget) {
        match target {
            PageLinkTarget::Page { page, .. } => self.go_to(*page),
            PageLinkTarget::Url(address) => browser::open_externally(address),
        }
    }
}
