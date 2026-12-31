//! Chooses the part of a picture to keep (Swift: ImageCropOverlay in ImageCropView.swift, the bar in
//! ImageViewerView.swift).

use super::{PictureDocument, document::turned};
use crate::browser;
use leptos::{ev, prelude::*};
use model::{
    pdf::{Point, Rect},
    picture::{Crop, CropPart},
};
use web_sys::Element;

/// How far around the picture a drag may begin. The style sheet has the same number.
const AROUND: f64 = 12.0;

/// Lies over the picture while it is being cropped.
#[component]
pub fn CropLayer(picture: PictureDocument) -> impl IntoView {
    let drag = StoredValue::new(None::<(CropPart, Point, Crop)>);
    let at = |event: &ev::PointerEvent| {
        let (x, y) = browser::pointer_in(&event_target_layer(event), event);
        Point { x: x - AROUND, y: y - AROUND }
    };
    let press = move |event: ev::PointerEvent| {
        if event.button() != 0 {
            return;
        }
        event.prevent_default();
        let _ = event_target_layer(&event).set_pointer_capture(event.pointer_id());
        let (from, crop) = (at(&event), picture.crop.get_untracked());
        drag.set_value(Some((crop.part_at(from, picture.shown.get_untracked()), from, crop)));
    };
    let pull = move |event: ev::PointerEvent| {
        if let Some((part, from, before)) = drag.get_value() {
            picture.crop.set(before.dragged(part, from, at(&event), picture.shown.get_untracked()));
        }
    };
    let frame = Memo::new(move |_| {
        let ((width, height), Crop(crop)) = (picture.shown.get(), picture.crop.get());
        Rect { x: crop.x * width, y: crop.y * height, width: crop.width * width, height: crop.height * height }
    });
    let shade = move || {
        let ((width, height), Rect { x, y, width: wide, height: high }) = (picture.shown.get(), frame.get());
        format!("M0 0h{width}v{height}h-{width}zM{x} {y}h{wide}v{high}h-{wide}z")
    };
    let line = move |class: &'static str| {
        view! {
            <rect
                class=class
                x=move || frame.get().x
                y=move || frame.get().y
                width=move || frame.get().width
                height=move || frame.get().height
            />
        }
    };
    let grips = [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 0.5), (1.0, 0.5), (0.0, 1.0), (0.5, 1.0), (1.0, 1.0)];
    let grip = move |(across, down): (f64, f64)| {
        view! {
            <circle
                r="5"
                cx=move || frame.with(|frame| frame.x + across * frame.width)
                cy=move || frame.with(|frame| frame.y + down * frame.height)
            />
        }
    };
    view! {
        <div
            class="picture-crop"
            role="img"
            aria-label="Crop area. Drag over the picture to choose the part to keep."
            on:pointerdown=press
            on:pointermove=pull
            on:pointerup=move |_| drag.set_value(None)
            on:pointercancel=move |_| drag.set_value(None)
        >
            <svg>
                <path class="shade" fill-rule="evenodd" d=shade />
                {line("edge")}
                {line("line")}
                {grips.map(grip).collect_view()}
            </svg>
        </div>
    }
}

fn event_target_layer(event: &ev::PointerEvent) -> Element {
    // The shapes inside do not take part.
    event_target(event)
}

/// Below the picture: what to do, how large the result is, and the way out.
#[component]
pub fn CropBar(picture: PictureDocument) -> impl IntoView {
    let is_whole = move || picture.crop.get().is_whole();
    let crop = move || {
        if !picture.crop.get_untracked().is_whole() {
            picture.save(Some(picture.crop.get_untracked()));
        }
    };
    let text = move || {
        if is_whole() {
            return "Drag over the part to keep".to_owned();
        }
        let (width, height) = turned(picture.natural.get(), picture.turns.get());
        let (_, _, width, height) = picture.crop.get().pixels((width as u32, height as u32));
        format!("{width} × {height} px")
    };
    browser::on_window_key(move |event| {
        let is_here = untrack(|| picture.app.is_focused(picture.pane) && picture.app.overlay.with(Option::is_none));
        if !is_here || event.default_prevented() || browser::is_editable(event.target()) {
            return;
        }
        match event.key().as_str() {
            "Escape" => picture.switch_cropping(),
            // A button with the keyboard is pressed instead.
            "Enter" if browser::closest(event.target(), "button").is_none() => crop(),
            _ => return,
        }
        event.prevent_default();
    });
    view! {
        <div class="floating-bar crop-bar">
            <button type="button" on:click=move |_| picture.switch_cropping()>"Cancel"</button>
            <span aria-live="polite">{text}</span>
            <button type="button" class="primary" disabled=is_whole on:click=move |_| crop()>"Crop"</button>
        </div>
    }
}
