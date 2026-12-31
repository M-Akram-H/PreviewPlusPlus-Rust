//! The window: two islands with the documents between them.
//!
//! Swift: WorkspaceWindowView.swift and Views/WorkspaceWindow/.
//!
//! * `islands` are the panels at both sides, `tabs` the strip on top, `pills` float over the document.
//! * `workspaces` is the pill with the workspace's name and the switcher below it.
//! * `floating` is the other kind of window, with one document and nothing else.
//! * `frame` stands in for the frame of the window, and for all of this in full screen and in Focus Mode.
//! * `main_menu` holds what a Mac shows in its menu bar.

mod floating;
mod frame;
mod islands;
mod main_menu;
mod notices;
mod panes;
mod pills;
mod recording_bar;
mod sign_in;
mod tabs;
mod update_strip;
mod welcome;
mod workspaces;

pub use tabs::TabMenu;

use crate::{
    browser::{hide_useless_menus, prefers_solid, use_size},
    hover::HoverCards,
    overlays::{Overlays, TabSwitcher},
    state::{App, Screen, use_app},
    terminal::{BottomTerminal, DragChip, DropHint},
    tour::TourCard,
    widgets::HoverLabels,
};
use floating::FloatingWindow;
use frame::{FocusBar, FullScreenBar, UpperEdge, use_handle};
use islands::{LeftIsland, RightIsland};
use leptos::{html, prelude::*};
use model::{app::APP_NAME, terminal::TerminalPlacement, workspace::WorkspaceColor};
use notices::Notices;
use panes::Tabs;
use pills::Pills;
use recording_bar::RecordingBar;
use sign_in::SignIn;
use tabs::{DropPreview, TabBar, provide_tab_drag};
use update_strip::UpdateStrip;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;
use welcome::{CountdownCard, Welcome};

#[component]
pub fn Root() -> impl IntoView {
    let app = App::start();
    provide_context(app);
    // Whoever uses the app in a browser expects the menu of that.
    hide_useless_menus(move || untrack(|| app.is_desktop()));
    let color = move || app.current_workspace().map_or(WorkspaceColor::Amber, |place| place.color).css();
    let prefers_solid = prefers_solid();
    Effect::new(move || {
        if let Some(root) = document().document_element() {
            let is_solid = prefers_solid.get() || app.capabilities.with(|capabilities| capabilities.draws_slowly);
            let _ = root.toggle_attribute_with_force("data-solid", is_solid);
            let _ = root.set_attribute("data-theme", if app.is_dark.get() { "dark" } else { "light" });
            // Only this one: a wave between light and dark has its measures there, too.
            let _ = root.unchecked_ref::<HtmlElement>().style().set_property("--workspace", color());
            let _ = root.toggle_attribute_with_force("data-rounded", app.has_round_corners());
        }
    });
    Effect::new(move || {
        let open = app.session.with(|session| session.focused().map(|pane| pane.title().to_owned()));
        document().set_title(&open.map_or(APP_NAME.to_owned(), |title| format!("{title} · {APP_NAME}")));
    });
    view! {
        {move || match app.screen.get() {
            Screen::Starting => view! { <div class="starting" aria-busy="true"></div> }.into_any(),
            Screen::Ready if app.is_floating() => view! { <FloatingWindow /> }.into_any(),
            Screen::Ready => view! { <Window /><UpperEdge /> }.into_any(),
        }}
        <RecordingBar />
        <Notices />
        <HoverLabels />
        <Show when=move || !app.is_floating()>
            <UpdateStrip />
        </Show>
        <SignIn />
    }
}

#[component]
fn Window() -> impl IntoView {
    let app = use_app();
    let is_empty = Memo::new(move |_| app.session.with(|session| session.tabs.is_empty()));
    let content = NodeRef::<html::Div>::new();
    let size = use_size(content);
    Effect::new(move || app.canvas_width.set(size.get().0));
    provide_tab_drag();
    use_handle();
    let is_full = Memo::new(move |_| app.is_full_screen());
    let is_focused = Memo::new(move |_| app.is_focus_mode() && !is_full.get());
    let is_bare = Memo::new(move |_| app.hides_chrome());
    view! {
        <div
            class="window"
            class:bare=is_bare
            class:full=is_full
            class:focused=is_focused
            class:phone=move || app.is_phone()
            on:dragover=move |event| app.accept_files(&event)
            on:drop=move |event| app.open_dropped(&event)
        >
            <LeftIsland />
            <div class="center">
                <main class="middle">
                    <Show when=move || !is_bare.get()>
                        <TabBar />
                    </Show>
                    <div class="content" node_ref=content>
                        <Show when=move || is_empty.get()>
                            <Welcome />
                        </Show>
                        <Show when=move || !is_empty.get() && !is_bare.get()>
                            <Pills />
                        </Show>
                        <Tabs />
                    </div>
                </main>
                <BottomTerminal />
                <DropHint placement=TerminalPlacement::Bottom />
            </div>
            <RightIsland />
            <DropHint placement=TerminalPlacement::Right />
            <Show when=move || is_full.get()>
                <FullScreenBar />
            </Show>
            <Show when=move || is_focused.get()>
                <FocusBar />
            </Show>
        </div>
        <DragChip />
        <DropPreview />
        <CountdownCard />
        <TourCard />
        <HoverCards />
        <Overlays />
        <TabSwitcher />
    }
}
