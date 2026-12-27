//! A tab held outside of its window, and one from another window that is held over this one
//! (Swift: TabStripDragController+Windows.swift).

use super::TabDrag;
use crate::{api, state::Arriving, widgets::Glyph};
use leptos::{prelude::*, task::spawn_local};
use model::{
    document::DocumentKind,
    moving::Destination,
    session::{arrival_index, is_pulled_out},
};
use uuid::Uuid;

/// The tab that was pulled out. Its name stays in this window, as nothing can be drawn outside of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Outside {
    pub at: (f64, f64),
    pub label: String,
    pub glyph: Glyph,
}

/// What the other windows know of the tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Told {
    #[default]
    Nothing,
    /// They are hearing of it right now.
    Asking,
    Shown,
    /// The system does not say where the pointer is, so there is nothing to show.
    Never,
}

impl TabDrag {
    /// Returns whether the pointer has left the window with the tab.
    pub(super) fn hold_outside(self, x: f64, y: f64) -> bool {
        let is_out = is_pulled_out((x, y), self.app.window_size.get_untracked());
        let Some(grip) = self.grip.get_value().filter(|_| is_out) else {
            self.come_back();
            return false;
        };
        let Some(pane) = untrack(|| self.app.pane(grip.pane)) else { return false };
        if self.outside.with_untracked(Option::is_none) {
            self.leave_documents(grip.pane);
            // The tab waits in its place, and slides there if it was somewhere else.
            let place = self.lifted.with_untracked(|lifted| lifted.map(|lifted| untrack(|| self.way(lifted.item))));
            self.lifted.update(|lifted| {
                if let Some(lifted) = lifted {
                    lifted.by = place.unwrap_or_default();
                }
            });
        }
        let is_graph = pane.kind == DocumentKind::Graph;
        let label = if is_graph { "Graph stays in its workspace".to_owned() } else { pane.title().to_owned() };
        self.outside.set(Some(Outside { at: (x, y), label, glyph: Glyph::for_kind(pane.kind) }));
        if !is_graph {
            self.tell_others();
        }
        true
    }

    /// The window below shows where the tab would go. It hears of the next place when it has shown the last one.
    fn tell_others(self) {
        if matches!(self.told.get_value(), Told::Asking | Told::Never) {
            return;
        }
        self.told.set_value(Told::Asking);
        spawn_local(async move {
            let is_shown = api::tab_held(self.app.window).await.unwrap_or_default();
            self.told.try_set_value(if is_shown { Told::Shown } else { Told::Never });
            // It may have come back or been let go in the meantime.
            if is_shown && self.outside.try_with_untracked(Option::is_none) == Some(true) {
                let _ = api::tab_let_go().await;
            }
        });
    }

    /// The tab is in the window again, or nobody holds it any more.
    pub(super) fn come_back(self) {
        if self.outside.with_untracked(Option::is_none) {
            return;
        }
        self.outside.set(None);
        if self.told.get_value() == Told::Shown {
            spawn_local(async { drop(api::tab_let_go().await) });
        }
    }

    /// Lets go of the tab outside of the window. Returns whether it was there.
    pub(super) fn drop_outside(self) -> bool {
        let is_out = self.outside.with_untracked(Option::is_some);
        self.come_back();
        self.told.set_value(Told::Nothing);
        is_out
    }

    pub(super) fn bring_elsewhere(self, pane: Uuid) {
        let may_open = untrack(|| self.app.may_leave_for_new_window());
        self.app.move_tab(pane, Destination::Pointer { may_open });
    }

    pub(super) fn outside(self) -> Option<Outside> {
        self.outside.get()
    }

    pub fn is_outside(self) -> bool {
        self.outside.with(Option::is_some)
    }

    // The window that a tab comes to.

    /// Gives tabs from other windows their place.
    pub(super) fn keep_receiving(self) {
        let app = self.app;
        Effect::new(move || {
            let Some(Arriving { ticket, at, index }) = app.moving.arriving.get() else { return };
            app.take_tab(ticket, index.or_else(|| self.index_at(at?)));
        });
    }

    /// The tab that one from another window would arrive before. Anywhere but on the strip it goes last.
    fn index_at(self, (x, y): (f64, f64)) -> Option<usize> {
        let bounds = self.strip.get_untracked()?.get_bounding_client_rect();
        let is_on_strip =
            (bounds.left()..=bounds.right()).contains(&x) && (bounds.top()..=bounds.bottom()).contains(&y);
        let row = self.measure(None).filter(|_| is_on_strip)?;
        let slots: Vec<_> = row.tabs.into_iter().map(|(_, slot)| slot).collect();
        Some(arrival_index(self.along(x), &slots))
    }

    /// Where the line is drawn that shows this, along the strip.
    pub fn arrival_line(self) -> Option<f64> {
        let at = self.app.moving.over.get()?;
        let index = untrack(|| self.index_at(at));
        let tabs = self.measure(None)?.tabs;
        let place = |index: usize| tabs.get(index).map(|(_, slot)| slot.left - 1.0);
        let last = || tabs.last().map(|(_, slot)| slot.right() - 1.0);
        Some(index.and_then(place).or_else(last).unwrap_or(4.0).max(0.0))
    }
}
