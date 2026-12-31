//! What is being recorded, at the lower edge of every window, so Stop is always at hand
//! (Swift: RecordingBar.swift).

use crate::{
    commands::Command,
    state::use_app,
    widgets::{Glyph, IconButton},
};
use leptos::prelude::*;
use model::recording::{RecordingWish, clock};
use std::time::Duration;

#[component]
pub fn RecordingBar() -> impl IntoView {
    let app = use_app();
    let is_running = Memo::new(move |_| app.recorder.is_running());
    // Above the terminal, whose last line is the one being typed on.
    let bottom = move || if app.is_bottom_terminal_visible() { app.terminal_height() + 24.0 } else { 16.0 };
    view! {
        <Show when=move || is_running.get()>
            <aside
                class="recording-bar"
                aria-label="Recording"
                style:bottom=move || format!("{}px", bottom())
                // The cursor stays in the note, so that one can go on writing.
                on:mousedown=|event| event.prevent_default()
            >
                <Running />
            </aside>
        </Show>
    }
}

#[component]
fn Running() -> impl IntoView {
    let app = use_app();
    let is_paused = Memo::new(move |_| app.recorder.is_paused());
    let time = RwSignal::new(String::new());
    let show_time = move || {
        let now = clock(untrack(|| app.recorder.length()));
        if time.with_untracked(|shown| *shown != now) {
            time.set(now);
        }
    };
    Effect::new(move || {
        is_paused.track();
        show_time();
    });
    if let Ok(ticking) = set_interval_with_handle(show_time, Duration::from_millis(250)) {
        on_cleanup(move || ticking.clear());
    }
    let note = move || app.recorder.note().map(|note| format!("Recording into “{note}”"));
    let state = move || if is_paused.get() { "Recording paused" } else { "Recording" };
    let stop = Command::RecordAudio.keys().map_or(String::new(), |keys| format!(" ({})", keys.label()));
    view! {
        <span class="recording-dot" class:paused=is_paused></span>
        <span class="recording-time" role="timer" aria-label=state title=note>{time}</span>
        <IconButton
            glyph=Signal::derive(move || if is_paused.get() { Glyph::Play } else { Glyph::Pause })
            label=Signal::derive(move || if is_paused.get() { "Resume" } else { "Pause" }.to_owned())
            press=move |_| app.wish_for_recording(
                if is_paused.get_untracked() { RecordingWish::Resume } else { RecordingWish::Pause },
            )
        />
        <button
            type="button"
            class="recording-stop"
            title=format!("Stop and add to the note{stop}")
            on:click=move |_| app.wish_for_recording(RecordingWish::Stop)
        >
            "Stop"
        </button>
    }
}
