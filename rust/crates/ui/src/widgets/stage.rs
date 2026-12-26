//! Keeps pages and pictures steady while they become larger or smaller.
//!
//! The web view of Linux scrolls by itself, before the content is painted again. An area that gets larger content and
//! a new scroll position at once is empty until then, and so is everything that moves to a layer of its own. On a slow
//! computer, that takes half a second. What is painted again in the same place, on the other hand, stays until the new
//! picture is ready.
//!
//! That is why nothing scrolls while the size changes: the content is shifted instead. After a rest, the area scrolls
//! to where the reader is, and the shift goes. Meanwhile a copy of what the reader sees lies on top.
//!
//! Until then the area has the room of the size before, in which the content could be scrolled out of sight. So the
//! wheel moves the content itself for that moment, and whatever else scrolls takes it along at its ends. The scroll
//! bars of the area would be wrong as well. Those that show are drawn here, and follow every step.

use super::{
    Extent, ScrollBar,
    glide::{Fingers, Glide, is_click},
};
use crate::browser::{Debounce, Painted, before_it_shows, turned_by};
use leptos::{ev, html, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::{HtmlElement, HtmlImageElement, HtmlTextAreaElement, WheelEvent};

/// How long the size has to rest before the area scrolls, in milliseconds.
const REST: u64 = 400;
/// How long to wait to be sure that what was painted can be seen.
const PAINTING: u64 = 250;
/// Without a word from the touchpad for so long, the fingers are gone.
const LIFTED: u64 = 40;
/// How thick a scroll bar is. Where two meet, both leave the corner free.
const BAR: f64 = 10.0;

type Pair = (f64, f64);

#[derive(Clone, Copy)]
pub struct Stage {
    area: NodeRef<html::Div>,
    sheet: NodeRef<html::Div>,
    /// Holds the copy.
    cover: NodeRef<html::Div>,
    /// The size of the area.
    view: Signal<Pair>,
    /// The size of what is in it. It must not depend on how large the view is where the content is smaller.
    size: Signal<Pair>,
    /// How far the area can be scrolled. It never becomes smaller while the content is shifted.
    room: RwSignal<Pair>,
    /// How far the content is from where it belongs.
    shift: RwSignal<Option<Pair>>,
    is_covered: RwSignal<bool>,
    /// The place that the copy was made at. It holds only what was near.
    copied: StoredValue<Pair>,
    /// Where the area was scrolled to when it was asked the last time.
    known: StoredValue<Pair>,
    /// The place that shows, for the scroll bars.
    seen: RwSignal<Pair>,
    /// Goes on by itself while the wheel is not for the web view.
    glide: StoredValue<Option<Glide>>,
    fingers: StoredValue<Fingers>,
    lift: Debounce,
    rest: Painted,
    painting: Painted,
}

impl Stage {
    pub fn new(area: NodeRef<html::Div>, view: Signal<Pair>, size: Signal<Pair>) -> Self {
        Self {
            area,
            sheet: NodeRef::new(),
            cover: NodeRef::new(),
            view,
            size,
            room: RwSignal::new((0.0, 0.0)),
            shift: RwSignal::new(None),
            is_covered: RwSignal::new(false),
            copied: StoredValue::new((0.0, 0.0)),
            known: StoredValue::new((0.0, 0.0)),
            seen: RwSignal::new((0.0, 0.0)),
            glide: StoredValue::new(None),
            fingers: StoredValue::default(),
            lift: Debounce::new(LIFTED),
            rest: Painted::new(REST),
            painting: Painted::new(PAINTING),
        }
    }

    /// Where the view is in the content, from the left and from the top.
    pub fn place(self) -> Pair {
        let (scroll, shift) = (self.scroll(), self.shift.get_untracked().unwrap_or_default());
        (scroll.0 - shift.0, scroll.1 - shift.1)
    }

    /// To be called whenever the content has a new size, with the place to show.
    pub fn resized(self, place: Pair) {
        if self.view.get_untracked() == (0.0, 0.0) {
            // Not on the screen yet.
            return;
        }
        if self.room.get_untracked() == (0.0, 0.0) {
            // There was nothing before, so nothing can flicker.
            self.room.set(self.size.get_untracked());
            before_it_shows(move || self.scroll_to(self.within(place)));
        } else {
            self.show(place);
        }
    }

    /// Shows another place of the content.
    pub fn go_to(self, place: Pair) {
        if self.shift.with_untracked(Option::is_some) { self.show(place) } else { self.scroll_to(place) }
    }

    /// To be called when the area was scrolled. Says whether that shows another place.
    pub fn scrolled(self) -> bool {
        // A hidden tab reports position zero, which is not where the reader left off.
        if self.is_hidden() {
            return false;
        }
        let (now, before) = (self.scroll(), self.known.get_value());
        self.known.set_value(now);
        let (is_shifted, is_covered) = (self.shift.with_untracked(Option::is_some), self.is_covered.get_untracked());
        if now == before {
            return !is_shifted && !is_covered;
        }
        self.uncover();
        if is_shifted {
            self.shift_to(self.place());
            self.rest.run(move || self.settle());
        }
        self.see();
        true
    }

    /// To be called when the wheel turns to scroll. Until the area has the right room, the wheel is not for the web
    /// view. `moved` is called whenever another place shows because of that.
    pub fn turned(self, event: &WheelEvent, moved: impl Fn() + Copy + 'static) {
        if self.shift.with_untracked(Option::is_none) {
            return;
        }
        event.prevent_default();
        let (place, by, now) = (self.place(), turned_by(event), js_sys::Date::now());
        if is_click(event) {
            self.glide(Glide::click(place, by, self.glide.get_value(), now), moved);
        } else {
            self.glide.set_value(None);
            if self.move_to((place.0 + by.0, place.1 + by.1)) {
                moved();
            }
            self.fingers.update_value(|fingers| fingers.moved(by, now));
            self.lift.run(move || {
                let lifted = self.fingers.try_update_value(|fingers| fingers.lifted(self.place(), js_sys::Date::now()));
                if let Some(glide) = lifted.flatten().filter(|_| self.shift.with_untracked(Option::is_some)) {
                    self.glide(glide, moved);
                }
            });
        }
    }

    fn glide(self, glide: Glide, moved: impl Fn() + Copy + 'static) {
        let is_new = self.glide.get_value().is_none();
        self.glide.set_value(Some(glide));
        if is_new {
            self.glide_on(moved);
        }
    }

    fn glide_on(self, moved: impl Fn() + Copy + 'static) {
        request_animation_frame(move || {
            let Some(glide) = self.glide.try_get_value().flatten() else { return };
            let now = js_sys::Date::now();
            if self.move_to(glide.place(now)) {
                moved();
            }
            if glide.is_over(now) { self.glide.set_value(None) } else { self.glide_on(moved) }
        });
    }

    /// Shows another place while the area cannot scroll there by itself. Says whether it was another one.
    fn move_to(self, place: Pair) -> bool {
        let (before, place) = (self.place(), self.within(place));
        let (is_covered, is_unshifted) =
            (self.is_covered.get_untracked(), self.shift.get_untracked() == Some((0.0, 0.0)));
        if is_unshifted && (is_covered || self.has_right_room()) {
            self.scroll_to(place);
            self.known.set_value(self.scroll());
        } else {
            self.shift_to(place);
        }
        // All that is still to be done has to wait. While the wheel turns, it can be seen.
        if !is_covered {
            self.painting.cancel();
            self.rest.run(move || self.settle());
        } else {
            self.move_cover(place);
            self.painting.run(move || if is_unshifted { self.finish() } else { self.scroll_below() });
        }
        place != before
    }

    /// To be called when somebody touches the content. They want to see what happens, and not a copy from before.
    fn touched(self) {
        self.glide.try_set_value(None);
        if self.shift.try_with_untracked(Option::is_some) == Some(true) {
            self.uncover();
            self.rest.run(move || self.settle());
        }
    }

    fn show(self, place: Pair) {
        self.glide.set_value(None);
        self.known.set_value(self.scroll());
        self.shift_to(place);
        self.uncover();
        self.rest.run(move || self.settle());
    }

    /// Shifts the content until a place of it shows, or its end.
    fn shift_to(self, place: Pair) {
        let shift = shift_for(place, self.scroll(), self.size.get_untracked(), self.view.get_untracked());
        if self.shift.get_untracked() != Some(shift) {
            self.shift.set(Some(shift));
        }
        self.see();
    }

    fn see(self) {
        let place = self.place();
        if self.seen.get_untracked() != place {
            self.seen.set(place);
        }
    }

    /// What the scroll bars show, across and down, and how long they are.
    fn bars(self) -> [(Extent, f64); 2] {
        let ((width, height), view, (left, top)) = (self.size.get(), self.view.get(), self.seen.get());
        let across = Extent { all: width, shown: view.0, start: left };
        let down = Extent { all: height, shown: view.1, start: top };
        let corner = if across.is_all_shown() || down.is_all_shown() { 0.0 } else { BAR };
        [(across, view.0 - corner), (down, view.1 - corner)]
    }

    /// Puts the content back to where it belongs, without anybody noticing.
    fn settle(self) {
        // Nothing scrolls in a hidden tab. The content can wait there until somebody comes.
        let Some(shift) = self.shift.get_untracked().filter(|_| !self.is_hidden()) else { return };
        if shift == (0.0, 0.0) && self.has_right_room() {
            // It is there already.
            self.shift.set(None);
        } else if shift == (0.0, 0.0) {
            // The web view scrolls by the old room until the new one shows. The wheel must not get to it before that.
            self.room.set(self.size.get_untracked());
            self.painting.run(move || self.settle());
        } else if self.put_cover().is_some() {
            // An area that could not be scrolled before has to get ready for that first, or the copy goes along.
            // Smaller only comes at the end: if the area shrinks while it scrolls, the copy is gone for a moment.
            let size = self.size.get_untracked();
            self.room.update(|room| *room = (room.0.max(size.0), room.1.max(size.1)));
            self.painting.run(move || self.scroll_below());
        }
    }

    fn scroll_below(self) {
        if self.is_hidden() {
            return self.uncover();
        }
        if !self.is_cover_ready() {
            return self.painting.run(move || self.scroll_below());
        }
        let place = self.within(self.place());
        self.shift.set(Some((0.0, 0.0)));
        before_it_shows(move || {
            self.scroll_to(place);
            self.known.try_set_value(self.scroll());
            self.painting.run(move || self.finish());
        });
    }

    /// What the reader sees is there below the copy.
    fn finish(self) {
        self.uncover();
        self.settle();
    }

    fn put_cover(self) -> Option<()> {
        let (sheet, cover) = (self.sheet.get_untracked()?, self.cover.get_untracked()?);
        let copy: HtmlElement = sheet.clone_node_with_deep(true).ok()?.dyn_into().ok()?;
        // A copy of a field is without what was written into it.
        let fields = |of: &HtmlElement| all::<HtmlTextAreaElement>(of, "textarea");
        for (field, copy) in fields(&sheet).iter().zip(fields(&copy)) {
            copy.set_value(&field.value());
        }
        let place = self.place();
        put(&copy, place);
        cover.replace_children_with_node_1(&copy);
        self.copied.set_value(place);
        self.is_covered.set(true);
        Some(())
    }

    /// Shows another place in the copy.
    fn move_cover(self, place: Pair) {
        let (copied, view) = (self.copied.get_value(), self.view.get_untracked());
        let is_near = (place.0 - copied.0).abs() < view.0 / 2.0 && (place.1 - copied.1).abs() < view.1 / 2.0;
        let copy = self.cover.get_untracked().and_then(|cover| cover.first_element_child()?.dyn_into().ok());
        match copy {
            Some(copy) if is_near => put(&copy, place),
            // What comes now is not in the copy.
            _ => before_it_shows(move || {
                if self.is_covered.try_get_untracked() == Some(true) {
                    self.put_cover();
                }
            }),
        }
    }

    fn is_cover_ready(self) -> bool {
        let pictures = self.cover.get_untracked().map(|cover| all::<HtmlImageElement>(&cover, "img"));
        pictures.is_none_or(|pictures| pictures.iter().all(HtmlImageElement::complete))
    }

    fn uncover(self) {
        self.painting.cancel();
        if self.is_covered.try_get_untracked() == Some(true) {
            self.is_covered.set(false);
            if let Some(cover) = self.cover.get_untracked() {
                cover.replace_children_with_node_0();
            }
        }
    }

    fn has_right_room(self) -> bool {
        self.room.get_untracked() == self.size.get_untracked()
    }

    fn within(self, place: Pair) -> Pair {
        within(place, self.size.get_untracked(), self.view.get_untracked())
    }

    fn is_hidden(self) -> bool {
        self.area.try_get_untracked().flatten().is_none_or(|area| area.client_height() == 0)
    }

    fn scroll(self) -> Pair {
        let area = self.area.try_get_untracked().flatten();
        area.map_or((0.0, 0.0), |area| (f64::from(area.scroll_left()), f64::from(area.scroll_top())))
    }

    fn scroll_to(self, place: Pair) {
        if let Some(area) = self.area.try_get_untracked().flatten() {
            area.set_scroll_left(place.0.round() as i32);
            area.set_scroll_top(place.1.round() as i32);
            self.see();
        }
    }
}

/// All elements of a kind inside another one.
fn all<T: JsCast>(element: &HtmlElement, selector: &str) -> Vec<T> {
    let Ok(found) = element.query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|index| found.item(index)?.dyn_into().ok()).collect()
}

/// Moves a copy, so that a place of it is in the upper left corner.
fn put(copy: &HtmlElement, place: Pair) {
    let style = copy.style();
    let _ = style.set_property("left", &format!("{}px", 0.0 - place.0));
    let _ = style.set_property("top", &format!("{}px", 0.0 - place.1));
}

/// How far the content has to be from where it belongs to show a place in an area that is scrolled to somewhere else.
/// Past the ends of the content there is nothing to show.
fn shift_for(place: Pair, scroll: Pair, size: Pair, view: Pair) -> Pair {
    let place = within(place, size, view);
    (scroll.0 - place.0, scroll.1 - place.1)
}

/// The place that an area can really scroll to: a whole number of pixels, and not past the ends.
fn within(place: Pair, size: Pair, view: Pair) -> Pair {
    let one = |place: f64, size: f64, view: f64| place.round().min((size - view).round()).max(0.0);
    (one(place.0, size.0, view.0), one(place.1, size.1, view.1))
}

/// Around a scrolling area, with its scroll bars.
#[component]
pub fn StageFrame(
    stage: Stage,
    /// Asks for another place.
    go: Callback<Pair>,
    children: Children,
) -> impl IntoView {
    let bars = Memo::new(move |_| stage.bars());
    let extent = move |of: usize| Signal::derive(move || bars.get()[of].0);
    let length = move |of: usize| Signal::derive(move || bars.get()[of].1);
    let turn = move |event: ev::WheelEvent| {
        event.prevent_default();
        let (place, by) = (stage.place(), turned_by(&event));
        go.run(stage.within((place.0 + by.0, place.1 + by.1)));
    };
    view! {
        <div class="stage-frame">
            {children()}
            <div class="stage-bars" on:wheel=turn>
                <ScrollBar
                    extent=extent(1)
                    length=length(1)
                    go=Callback::new(move |top| go.run((stage.place().0, top)))
                />
                <ScrollBar
                    is_across=true
                    extent=extent(0)
                    length=length(0)
                    go=Callback::new(move |left| go.run((left, stage.place().1)))
                />
            </div>
        </div>
    }
}

/// What is in a scrolling area. The children are placed from the upper left corner of the content.
#[component]
pub fn OnStage(stage: Stage, children: Children) -> impl IntoView {
    let size = |(width, height): Pair| format!("width: {width}px; height: {height}px");
    let sheet = move || {
        let own = size(stage.size.get());
        // Small content has the whole view, which may be smaller than the room at the moment.
        let Some((left, top)) = stage.shift.get() else { return own };
        let (width, height) = stage.view.get();
        format!("{own}; left: {left}px; top: {top}px; min-width: {width}px; min-height: {height}px")
    };
    let is_covered = move || stage.is_covered.get();
    // Whoever drags has the pointer for themselves, so the window has to listen.
    let handles = [
        window_event_listener(ev::pointerdown, move |_| stage.touched()),
        window_event_listener(ev::pointermove, move |event| {
            if event.buttons() != 0 {
                stage.touched()
            }
        }),
        window_event_listener(ev::keydown, move |_| stage.touched()),
    ];
    on_cleanup(move || handles.into_iter().for_each(|handle| handle.remove()));
    view! {
        <div
            class="stage-room"
            class:shifted=move || stage.shift.with(Option::is_some)
            style=move || size(stage.room.get())
        >
            <div class="stage-sheet" node_ref=stage.sheet style=sheet>{children()}</div>
            <div
                class="stage-cover"
                class:up=is_covered
                aria-hidden="true"
                inert=true
                node_ref=stage.cover
                style=move || is_covered().then(|| size(stage.view.get()))
            ></div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_one_that_the_area_can_scroll_to() {
        let (size, view) = ((2_000.0, 9_000.5), (1_200.0, 800.0));
        assert_eq!(within((10.4, 300.6), size, view), (10.0, 301.0));
        assert_eq!(within((-30.0, -5.0), size, view), (0.0, 0.0));
        assert_eq!(within((900.0, 9_000.0), size, view), (800.0, 8_201.0));
        assert_eq!(within((40.0, 40.0), (500.0, 300.0), view), (0.0, 0.0), "all of it shows");
    }

    #[test]
    fn nobody_scrolls_out_of_content_that_has_just_become_smaller() {
        // The area still has the room of the size before, and is scrolled far down in it.
        let (size, view, shift) = ((900.0, 2_000.0), (1_200.0, 800.0), (300.0, 7_000.0));
        let after = |scroll: Pair| shift_for((scroll.0 - shift.0, scroll.1 - shift.1), scroll, size, view);
        assert_eq!(after((300.0, 7_500.0)), shift, "in the middle, it scrolls as always");
        assert_eq!(after((300.0, 9_000.0)), (300.0, 7_800.0), "the last page goes along");
        assert_eq!(after((300.0, 6_000.0)), (300.0, 6_000.0), "so does the first one");
        assert_eq!(after((0.0, 7_500.0)), (0.0, 7_000.0), "nothing is next to the pages either");
    }
}
