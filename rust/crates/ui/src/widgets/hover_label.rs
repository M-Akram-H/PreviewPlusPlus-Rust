//! The name and the keys of an icon button, readable at a glance (Swift: ChromeButton.swift, HoverLabel).
//!
//! `named` says what a button is called. `HoverLabels` is there once and shows that when the pointer rests on one.

use crate::browser::Debounce;
use leptos::{
    attr::{Attribute, custom::custom_attribute},
    ev, html,
    prelude::*,
};
use std::time::Duration;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, PointerEvent};

/// How long the pointer rests on a button before its name shows, so passing over the buttons shows nothing.
const DELAY: Duration = Duration::from_millis(1500);
const GAP: f64 = 6.0;
const MARGIN: f64 = 8.0;
/// Rows with more in them hold something else than buttons.
const MOST_BUTTONS: u32 = 12;

/// For a button with only an icon. It also needs an `aria-label`, and no `title`.
pub fn named(
    name: impl Fn() -> Option<String> + Clone + Send + Sync + 'static,
    keys: impl Fn() -> Option<String> + Clone + Send + Sync + 'static,
    detail: impl Fn() -> Option<String> + Clone + Send + Sync + 'static,
) -> impl Attribute + Clone {
    // Whoever does not see the label hears it.
    let spoken = {
        let (name, keys, detail) = (name.clone(), keys.clone(), detail.clone());
        move || {
            name()?;
            let parts: Vec<_> = [keys(), detail()].into_iter().flatten().collect();
            (!parts.is_empty()).then(|| parts.join(". "))
        }
    };
    (
        custom_attribute("data-name", name),
        custom_attribute("data-keys", keys),
        custom_attribute("data-detail", detail),
        custom_attribute("aria-description", spoken),
    )
}

#[derive(Clone)]
struct Label {
    name: String,
    keys: Option<String>,
    detail: Option<String>,
    button: Area,
}

#[derive(Clone, Copy, Debug)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Area {
    fn of(element: &Element) -> Self {
        let place = element.get_bounding_client_rect();
        Self { left: place.left(), top: place.top(), right: place.right(), bottom: place.bottom() }
    }

    fn contains(self, (x, y): (f64, f64)) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }
}

#[component]
pub fn HoverLabels() -> impl IntoView {
    let label = RwSignal::new(None::<Label>);
    let over = StoredValue::new_local(None::<HtmlElement>);
    let rest = Debounce::new(0);
    let hide = move || {
        rest.cancel();
        if label.with_untracked(Option::is_some) {
            label.set(None);
        }
    };
    let show = move || {
        let button = over.get_value().filter(|button| button.is_connected());
        label.set(button.and_then(|button| {
            let text = |name| button.get_attribute(name).filter(|text| !text.is_empty());
            let button = Area::of(&button);
            Some(Label { name: text("data-name")?, keys: text("data-keys"), detail: text("data-detail"), button })
        }));
    };
    let moved = move |event: PointerEvent| {
        let button = button_under(&event);
        if over.with_value(|over| *over == button) {
            return;
        }
        hide();
        if button.is_some() {
            rest.run_after(DELAY, show);
        }
        over.set_value(button);
    };
    let left = move |event: PointerEvent| {
        if event.related_target().is_none() {
            hide();
            over.set_value(None);
        }
    };
    let listeners = [
        window_event_listener(ev::pointermove, moved),
        window_event_listener(ev::pointerout, left),
        // A click often opens something right where the label is. It comes back when the pointer does.
        window_event_listener(ev::pointerdown, move |_| hide()),
        window_event_listener(ev::keydown, move |_| hide()),
        window_event_listener(ev::blur, move |_| hide()),
    ];
    on_cleanup(move || listeners.into_iter().for_each(WindowListenerHandle::remove));
    move || label.get().map(|label| view! { <Shown label /> })
}

#[component]
fn Shown(label: Label) -> impl IntoView {
    let node = NodeRef::<html::Div>::new();
    let Label { name, keys, detail, button } = label;
    // Its size is known only once it is on the page.
    Effect::new(move || {
        let Some(label) = node.get() else { return };
        let window = document()
            .document_element()
            .map_or((0.0, 0.0), |page| (f64::from(page.client_width()), f64::from(page.client_height())));
        let size = (f64::from(label.offset_width()), f64::from(label.offset_height()));
        let (x, y) = origin(size, button, window);
        let _ = label.set_attribute("style", &format!("left: {x}px; top: {y}px; visibility: visible"));
    });
    view! {
        <div class="hover-label" node_ref=node aria-hidden="true">
            <div>
                <strong>{name}</strong>
                {keys.map(|keys| view! { <span>{keys}</span> })}
            </div>
            {detail.map(|detail| view! { <p>{detail}</p> })}
        </div>
    }
}

fn button_under(event: &PointerEvent) -> Option<HtmlElement> {
    if event.pointer_type() == "touch" {
        return None;
    }
    let target: Element = event.target()?.dyn_into().ok()?;
    if let Some(button) = target.closest("[data-name]").ok()? {
        return button.dyn_into().ok();
    }
    // Dimmed buttons are named too, but browsers disagree on whether they notice the pointer. So the styles let it
    // through to the bar that holds them.
    let buttons = target.children();
    let pointer = (f64::from(event.client_x()), f64::from(event.client_y()));
    let is_named = |button: &Element| {
        button.matches("[data-name]:disabled").unwrap_or_default() && Area::of(button).contains(pointer)
    };
    let count = Some(buttons.length()).filter(|count| *count <= MOST_BUTTONS)?;
    (0..count).filter_map(|index| buttons.item(index)).find(is_named)?.dyn_into().ok()
}

/// Under the button, or above it at the bottom of the window, and always inside the window.
fn origin((width, height): (f64, f64), button: Area, window: (f64, f64)) -> (f64, f64) {
    let below = button.bottom + GAP;
    let fits = below + height + MARGIN <= window.1;
    let middle = (button.left + button.right) / 2.0;
    let x = (middle - width / 2.0).min(window.0 - MARGIN - width).max(MARGIN);
    (x, if fits { below } else { button.top - GAP - height })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: WindowPanelsTests.testButtonNameStaysInTheWindowAndOffItsButton
    #[test]
    fn a_name_stays_in_the_window_and_off_its_button() {
        let (window, label) = ((600.0, 400.0), (200.0, 30.0));
        for (left, top) in [(0.0, 0.0), (572.0, 0.0), (300.0, 40.0), (572.0, 376.0)] {
            let button = Area { left, top, right: left + 28.0, bottom: top + 24.0 };
            let (x, y) = origin(label, button, window);
            assert!(x >= 0.0 && x + label.0 <= window.0 && y >= 0.0 && y + label.1 <= window.1, "{button:?}");
            assert!(y >= button.bottom || y + label.1 <= button.top, "{button:?}");
        }
    }
}
