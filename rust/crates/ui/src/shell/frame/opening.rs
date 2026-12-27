//! A bar that comes down from the top of the window for as long as the pointer is there
//! (Swift: FullScreenNavigationModel).

use crate::browser::{self, Debounce};
use leptos::{ev, prelude::*};

/// Whatever was opened from a bar would vanish together with it.
const OPENED: &str = ".popup, .submenu";
/// Allows time to cross a seam.
const LINGER: u64 = 150;

/// Where the pointer opens a bar, and where it keeps it open. In pixels from the top of the window.
#[derive(Clone, Copy)]
pub struct Zones {
    pub opens: i32,
    pub stays: i32,
    /// What belongs to the bar and may reach further down.
    pub parts: Option<&'static str>,
    /// Whether it also opens while a button of the mouse is down.
    pub opens_when_pressed: bool,
}

impl Zones {
    /// Whether the bar is open with the pointer at `y`.
    fn holds(self, is_open: bool, y: i32, is_pressed: bool) -> bool {
        if is_open { y < self.stays } else { y < self.opens && (self.opens_when_pressed || !is_pressed) }
    }
}

/// Whether the bar is open, which the pointer decides.
pub fn use_opening(zones: Zones) -> RwSignal<bool> {
    let is_open = RwSignal::new(false);
    let closing = Debounce::new(LINGER);
    let is_leaving = StoredValue::new(false);
    let close = move || {
        if document().query_selector(OPENED).ok().flatten().is_none() {
            is_open.set(false);
        }
        is_leaving.set_value(false);
    };
    let stay = move || {
        closing.cancel();
        is_leaving.set_value(false);
        if !is_open.get_untracked() {
            is_open.set(true);
        }
    };
    let leave = move || {
        if is_open.get_untracked() && !is_leaving.get_value() {
            is_leaving.set_value(true);
            closing.run(close);
        }
    };
    // Another menu in the window calls no bar.
    let is_part = move |event: &web_sys::MouseEvent| {
        let is_in = |parts| browser::closest(event.target(), parts).is_some();
        is_open.get_untracked() && (is_in(OPENED) || zones.parts.is_some_and(is_in))
    };
    let moved = window_event_listener(ev::pointermove, move |event| {
        // A finger that moves scrolls.
        if event.pointer_type() == "touch" {
            return;
        }
        if zones.holds(is_open.get_untracked(), event.client_y(), event.buttons() != 0) || is_part(&event) {
            stay();
        } else {
            leave();
        }
    });
    // Out of the window.
    let left = window_event_listener(ev::pointerout, move |event| {
        if event.related_target().is_none() && event.pointer_type() != "touch" {
            leave();
        }
    });
    // Fingers do not hover, so they tap.
    let is_touch = StoredValue::new(false);
    let pressed = window_event_listener(ev::pointerdown, move |event| {
        is_touch.set_value(event.pointer_type() == "touch");
        if is_touch.get_value() && !zones.holds(is_open.get_untracked(), event.client_y(), false) && !is_part(&event) {
            leave();
        }
    });
    let tapped = window_event_listener(ev::click, move |event| {
        if is_touch.get_value() && zones.holds(is_open.get_untracked(), event.client_y(), false) {
            stay();
        }
    });
    on_cleanup(move || {
        moved.remove();
        left.remove();
        pressed.remove();
        tapped.remove();
    });
    is_open
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: testStripOpensOnlyAtTheTopEdgeThenStaysForItsWholeHeight
    #[test]
    fn it_opens_at_the_edge_only_and_stays_for_its_whole_height() {
        let zones = Zones { opens: 25, stays: 80, parts: None, opens_when_pressed: false };
        assert!(!zones.holds(false, 26, false));
        assert!(!zones.holds(false, 5, true), "selecting up to the edge leaves it hidden");
        assert!(zones.holds(false, 24, false));
        assert!(zones.holds(true, 79, true));
        assert!(!zones.holds(true, 90, false));
    }
}
