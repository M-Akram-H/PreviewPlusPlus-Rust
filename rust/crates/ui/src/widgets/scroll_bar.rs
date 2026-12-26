//! A thin bar at the edge that shows how much there is, and where the reader is in it. It is for everything that has no
//! bar of its own, or one that comes too late.

use crate::browser;
use leptos::{ev, prelude::*};

/// So that it can still be grabbed.
const SHORTEST: f64 = 24.0;
/// How much of what shows a click beside the thumb goes on by.
const PAGE: f64 = 0.9;

/// What a bar tells, in pixels, lines or whatever is scrolled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extent {
    pub all: f64,
    pub shown: f64,
    /// Where the part that shows begins.
    pub start: f64,
}

impl Extent {
    pub fn is_all_shown(self) -> bool {
        self.all < self.shown + 0.5
    }

    /// Where the thumb begins in a bar of some length, and how long it is.
    fn thumb(self, length: f64) -> (f64, f64) {
        let size = (length * self.shown / self.all.max(1.0)).max(SHORTEST).min(length.max(0.0));
        ((length - size) * (self.start / self.way()).clamp(0.0, 1.0), size)
    }

    /// Where to begin after the thumb was dragged.
    fn dragged(self, by: f64, length: f64) -> f64 {
        let free = (length - self.thumb(length).1).max(1.0);
        self.within(self.start + by / free * self.way())
    }

    /// Where to begin after a click beside the thumb.
    fn paged(self, at: f64, length: f64) -> f64 {
        let by = if at < self.thumb(length).0 { -PAGE } else { PAGE };
        self.within(self.start + by * self.shown)
    }

    fn way(self) -> f64 {
        (self.all - self.shown).max(1.0)
    }

    fn within(self, start: f64) -> f64 {
        start.clamp(0.0, self.way())
    }
}

#[component]
pub fn ScrollBar(
    /// Along the lower edge instead of the right one.
    #[prop(optional)]
    is_across: bool,
    extent: Signal<Extent>,
    #[prop(into)] length: Signal<f64>,
    /// Asks for another place to begin.
    go: Callback<f64>,
) -> impl IntoView {
    let shows = Memo::new(move |_| !extent.get().is_all_shown());
    let at = move |event: &ev::PointerEvent| f64::from(if is_across { event.client_x() } else { event.client_y() });
    let grabbed = StoredValue::new(None::<(f64, f64)>);
    let press = move |event: ev::PointerEvent| {
        event.prevent_default();
        event.stop_propagation();
        browser::capture_pointer(&event);
        grabbed.set_value(Some((at(&event), extent.get_untracked().start)));
    };
    let drag = move |event: ev::PointerEvent| {
        if let Some((from, start)) = grabbed.get_value() {
            let before = Extent { start, ..extent.get_untracked() };
            go.run(before.dragged(at(&event) - from, length.get_untracked()));
        }
    };
    let page = move |event: ev::PointerEvent| {
        event.prevent_default();
        let at = f64::from(if is_across { event.offset_x() } else { event.offset_y() });
        go.run(extent.get_untracked().paged(at, length.get_untracked()));
    };
    let thumb = move || {
        let (start, size) = extent.get().thumb(length.get());
        if is_across {
            format!("left: {start}px; width: {size}px")
        } else {
            format!("top: {start}px; height: {size}px")
        }
    };
    view! {
        <Show when=move || shows.get()>
            <div class="scroll-bar" class:across=is_across aria-hidden="true" on:pointerdown=page>
                <div
                    style=thumb
                    on:pointerdown=press
                    on:pointermove=drag
                    on:pointerup=move |_| grabbed.set_value(None)
                    on:pointercancel=move |_| grabbed.set_value(None)
                ></div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_shows_how_much_there_is_and_where_the_reader_is() {
        let at = |start: f64| Extent { all: 4_000.0, shown: 1_000.0, start }.thumb(800.0);
        assert_eq!(at(0.0), (0.0, 200.0));
        assert_eq!(at(1_500.0), (300.0, 200.0));
        assert_eq!(at(3_000.0), (600.0, 200.0));
        assert_eq!(at(9_000.0), (600.0, 200.0), "it never leaves the bar");
    }

    #[test]
    fn it_can_always_be_grabbed() {
        let long = Extent { all: 1_000_000.0, shown: 1_000.0, start: 999_000.0 };
        assert_eq!(long.thumb(800.0), (776.0, 24.0));
        assert_eq!(long.dragged(-776.0, 800.0), 0.0);
        assert_eq!(long.dragged(-388.0, 800.0), 499_500.0);
    }

    #[test]
    fn neither_dragging_nor_clicking_goes_past_the_ends() {
        let extent = Extent { all: 4_000.0, shown: 1_000.0, start: 500.0 };
        assert_eq!((extent.dragged(-900.0, 800.0), extent.dragged(900.0, 800.0)), (0.0, 3_000.0));
        assert_eq!((extent.paged(10.0, 800.0), extent.paged(700.0, 800.0)), (0.0, 1_400.0));
    }

    #[test]
    fn there_is_no_bar_when_all_of_it_shows() {
        assert!(Extent::default().is_all_shown());
        assert!(Extent { all: 800.3, shown: 800.0, start: 0.0 }.is_all_shown());
        assert!(!Extent { all: 801.0, shown: 800.0, start: 0.0 }.is_all_shown());
    }
}
