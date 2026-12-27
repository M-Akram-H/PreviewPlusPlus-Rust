//! The bar and the list of tabs that come down from the top of a window in full screen
//! (Swift: WorkspaceWindowView+FullScreen.swift).

use super::opening::{Zones, use_opening};
use crate::{
    shell::{
        main_menu::MainMenu,
        pills::{Controls, NavigationPill},
        tabs::TabAdders,
        workspaces::WorkspacePill,
    },
    sidebar::OpenTabs,
    state::use_app,
};
use leptos::prelude::*;

/// The bar is as high as `--header` says, and the pointer calls it from anywhere in there. The list hangs below it.
const ZONES: Zones = Zones { opens: 34, stays: 34, parts: Some(".full-screen-navigation"), opens_when_pressed: true };

#[component]
pub fn FullScreenBar() -> impl IntoView {
    let app = use_app();
    let is_open = use_opening(ZONES);
    let is_empty = Memo::new(move |_| app.session.with(|session| session.tabs.is_empty()));
    view! {
        <Show when=move || is_open.get()>
            <div class="full-screen-navigation">
                <div class="full-bar">
                    <MainMenu />
                    <WorkspacePill />
                    <span class="pill-line"></span>
                    <TabAdders />
                    <span class="space"></span>
                    <NavigationPill />
                    <div class="full-controls compact"><Controls /></div>
                </div>
                <Show when=move || !is_empty.get()>
                    <div class="full-tabs island"><OpenTabs /></div>
                </Show>
            </div>
        </Show>
    }
}
