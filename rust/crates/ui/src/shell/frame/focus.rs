//! The tabs and pills that slide in from the top of a window in Focus Mode (Swift: FocusBarView in
//! WorkspaceWindowView+FullScreen.swift).
//!
//! They are those of any other window and lie above the document, which never moves for them.

use super::opening::{Zones, use_opening};
use crate::{
    shell::{
        pills::Pills,
        tabs::{TabBar, use_tab_drag},
    },
    state::use_app,
};
use leptos::prelude::*;

/// It stays open over all of its height, which is that of the strip and the pills with the gap above.
/// `24-window-frame.css` keeps what floats at the top of a document clear of where it opens.
const ZONES: Zones = Zones { opens: 25, stays: 80, parts: None, opens_when_pressed: false };

#[component]
pub fn FocusBar() -> impl IntoView {
    let app = use_app();
    let drag = use_tab_drag();
    let is_open = use_opening(ZONES);
    // A tab that is dragged away still needs the strip it came from.
    let shows = Memo::new(move |_| is_open.get() || drag.is_active());
    let is_empty = Memo::new(move |_| app.session.with(|session| session.tabs.is_empty()));
    view! {
        <Show when=move || shows.get()>
            <div class="focus-bar">
                <div class="focus-strip"><TabBar /></div>
                <Show when=move || !is_empty.get()>
                    <div class="focus-pills"><Pills /></div>
                </Show>
            </div>
        </Show>
    }
}
