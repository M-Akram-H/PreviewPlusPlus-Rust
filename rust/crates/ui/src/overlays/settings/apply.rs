//! The button below the defaults, for what is open already.

use leptos::prelude::*;
use std::time::Duration;

/// Each page has its own, which leaves the defaults of the other pages alone.
#[component]
pub fn ApplyDefaults(apply: impl Fn() + 'static) -> impl IntoView {
    let is_applied = RwSignal::new(false);
    let press = move |_| {
        apply();
        is_applied.set(true);
        set_timeout(
            move || {
                let _ = is_applied.try_set(false);
            },
            Duration::from_secs(2),
        );
    };
    view! {
        <div class="form-buttons">
            <button type="button" on:click=press>"Apply Defaults to Open Windows"</button>
            <Show when=move || is_applied.get()><small role="status">"Applied"</small></Show>
        </div>
    }
}
