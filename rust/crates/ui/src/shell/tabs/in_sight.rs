//! Keeps the open tab in sight when there are more tabs than the strip can show at once.

use super::dragging::TabDrag;
use crate::{
    browser,
    state::{App, use_app},
};
use leptos::prelude::*;
use std::ops::Range;
use uuid::Uuid;
use wasm_bindgen::JsCast;
use web_sys::{HtmlElement, ScrollBehavior, ScrollToOptions};

/// What stays free beside the tab, enough for its feet. As much as before the first one, see 21-tabs.css.
const EDGE: i32 = 8;

/// What decides where the open tab is.
#[derive(Clone, PartialEq)]
struct Tabs {
    open: Option<Uuid>,
    /// A split view gets wider with each of them.
    panes: usize,
    count: usize,
}

impl Tabs {
    fn now(app: App) -> Self {
        app.session.with(|session| {
            let open = session.tabs.iter().find(|tab| session.active_tab == Some(tab.id));
            Self {
                open: open.map(|tab| tab.id),
                panes: open.map_or(0, |tab| tab.panes.len()),
                count: session.tabs.len(),
            }
        })
    }

    /// Whoever closes tabs far away from the open one wants to stay there. A split view that takes in another tab is
    /// something else: it gets wider.
    fn only_lost_others(&self, before: &Self) -> bool {
        (self.open, self.panes) == (before.open, before.panes) && self.count < before.count
    }
}

/// Scrolls the strip to the open tab whenever that is another one, a tab comes, or there is less room.
pub fn keep_open_tab_in_sight(drag: TabDrag) {
    let app = use_app();
    let tabs = Memo::new(move |_| Tabs::now(app));
    let size = browser::use_size(drag.strip);
    let is_dragged = Memo::new(move |_| drag.is_active());
    Effect::new(move |before: Option<Tabs>| {
        size.track();
        // A tab that is dragged is where the pointer is. This comes back when it has been dropped.
        let is_dragged = is_dragged.get();
        let now = tabs.get();
        if !is_dragged && !before.as_ref().is_some_and(|before| now.only_lost_others(before)) {
            // At the start, nobody has seen it anywhere else.
            let glides = before.is_some_and(|before| before.open.is_some());
            // Once the tabs have their new widths.
            request_animation_frame(move || show_open_tab(app, drag, glides));
        }
        now
    });
}

/// Scrolls only as far as needed, and not at all while the button of the mouse is down on a tab: it may be about to
/// be dragged.
pub fn show_open_tab(app: App, drag: TabDrag, glides: bool) {
    if drag.is_held() {
        return;
    }
    let Some(strip) = drag.strip.try_get_untracked().flatten() else { return };
    let Some(open) = app.session.try_with_untracked(|session| session.active_tab).flatten() else { return };
    let tab = strip.query_selector(&format!("[data-tab='{open}']")).ok().flatten();
    let Some(tab) = tab.and_then(|tab| tab.dyn_into::<HtmlElement>().ok()) else { return };
    let place = tab.offset_left()..tab.offset_left() + tab.offset_width();
    let is_last = app.session.with_untracked(|session| session.tabs.last().is_some_and(|last| last.id == open));
    // The buttons behind the last tab come along.
    let behind = if is_last { strip.scroll_width() - place.end } else { EDGE };
    let seen = strip.scroll_left()..strip.scroll_left() + strip.client_width();
    if let Some(left) = way_to(place, behind, seen) {
        let options = ScrollToOptions::new();
        options.set_left(left.into());
        if glides && !browser::prefers_calm() {
            options.set_behavior(ScrollBehavior::Smooth);
        }
        strip.scroll_to_with_scroll_to_options(&options);
    }
}

/// How far the strip has to be scrolled, so that all of a tab can be seen. `None` if it can be already.
fn way_to(tab: Range<i32>, behind: i32, seen: Range<i32>) -> Option<i32> {
    if tab.start >= seen.start && tab.end <= seen.end {
        return None;
    }
    let (start, end, width) = (tab.start - EDGE, tab.end + behind, seen.end - seen.start);
    // Names begin at the left, so that side counts when there is no room for all of it.
    let left = if tab.start < seen.start || end - start > width { start } else { end - width };
    Some(left.max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_scrolls_only_as_far_as_needed() {
        assert_eq!(way_to(8..112, EDGE, 0..500), None);
        assert_eq!(way_to(396..500, EDGE, 0..500), None, "it just fits");
        assert_eq!(way_to(428..532, EDGE, 0..500), Some(40), "cut off at the right");
        assert_eq!(way_to(323..427, EDGE, 400..900), Some(315), "cut off at the left");
        assert_eq!(way_to(8..112, EDGE, 400..900), Some(0), "the first one");
    }

    #[test]
    fn the_buttons_come_along_behind_the_last_tab() {
        assert_eq!(way_to(900..1004, 30, 0..500), Some(534));
        assert_eq!(way_to(900..1004, 30, 520..1020), None, "but nothing moves for them alone");
    }

    #[test]
    fn a_tab_wider_than_the_strip_shows_its_beginning() {
        assert_eq!(way_to(600..900, EDGE, 0..200), Some(592));
    }

    #[test]
    fn closing_tabs_far_away_leaves_the_strip_alone() {
        let open = Some(Uuid::new_v4());
        let tabs = |open, count| Tabs { open, panes: 1, count };
        assert!(tabs(open, 11).only_lost_others(&tabs(open, 12)));
        assert!(!tabs(open, 13).only_lost_others(&tabs(open, 12)));
        assert!(!Tabs { panes: 2, ..tabs(open, 11) }.only_lost_others(&tabs(open, 12)), "it took in another one");
        assert!(!tabs(Some(Uuid::new_v4()), 11).only_lost_others(&tabs(open, 12)), "the open one was closed");
    }
}
