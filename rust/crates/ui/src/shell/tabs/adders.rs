use crate::{
    commands::Command,
    state::use_app,
    widgets::{Glyph, Icon, named},
};
use leptos::prelude::*;

/// The buttons behind the last tab. The one for a new group waits for the pointer, which the
/// styles look after.
#[component]
pub fn TabAdders() -> impl IntoView {
    let app = use_app();
    let open = Command::QuickOpen;
    let is_empty = move || app.session.with(|session| session.tabs.is_empty());
    view! {
        <div class="tab-adders" class:alone=is_empty>
            <button
                type="button"
                class="round-button"
                aria-label="Open File in New Tab"
                disabled=move || !open.is_available(app)
                on:click=move |_| open.run(app)
                {..named(
                    || Some("Search & Open Workspace File".to_owned()),
                    move || open.shown_shortcut(app),
                    || None,
                )}
            >
                <Icon glyph=Glyph::Plus />
            </button>
            <Show when=move || app.current_group().is_none()>
                <button type="button" class="round-button new-group" aria-label="New Group" on:click=move |_| app.new_group() {..named(|| Some("New Group".to_owned()), || None, || None)}>
                    <Icon glyph=Glyph::Group />
                </button>
            </Show>
        </div>
    }
}
