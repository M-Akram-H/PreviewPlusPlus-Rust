//! The strip of open documents (Swift: TopTabBarView.swift, SplitTabMenuItems.swift).

mod adders;
mod dragging;
mod in_sight;
mod menu;
mod strip_menu;
mod tab;

pub use adders::TabAdders;
pub use dragging::{DropPreview, provide_tab_drag, use_tab_drag};
pub use menu::TabMenu;

use super::{frame::WindowButtons, main_menu::MainMenu, workspaces::WorkspacePill};
use crate::{
    browser,
    commands::{Command, CommandButton},
    state::{Side, use_app},
    widgets::{Glyph, PopupAt},
};
use leptos::{ev, html, prelude::*};
use model::session::SidebarPanel;
use strip_menu::StripMenu;
use tab::TabView;
use uuid::Uuid;

#[component]
pub fn TabBar() -> impl IntoView {
    let app = use_app();
    let drag = use_tab_drag();
    let tabs = Memo::new(move |_| drag.tabs());
    let arrival = Memo::new(move |_| drag.arrival_line());
    // In Focus Mode, islands lie below the strip and have no room in the window, so everything stays in here.
    let is_left_open = Memo::new(move |_| app.is_island_in_layout(Side::Left));
    let is_right_open = Memo::new(move |_| app.is_island_in_layout(Side::Right));
    let overflows = use_overflow(drag.strip, tabs);
    in_sight::keep_open_tab_in_sight(drag);
    let has_list = move || app.settings.with(|settings| settings.views.is_visible(SidebarPanel::Tabs));
    let wheel = move |event: ev::WheelEvent| {
        // A wheel that only turns up and down pushes the strip sideways.
        if let Some(strip) = drag.strip.get_untracked().filter(|_| event.delta_x() == 0.0) {
            strip.set_scroll_left(strip.scroll_left() + event.delta_y() as i32);
        }
    };
    // A tab at the edge is pressed first, and scrolls once the button is up again.
    let click = move |event: ev::MouseEvent| {
        let pressed = browser::closest(event.target(), "[data-tab]").and_then(|tab| tab.get_attribute("data-tab"));
        let open = app.session.with_untracked(|session| session.active_tab);
        if pressed.is_some_and(|pressed| pressed.parse().ok() == open) {
            in_sight::show_open_tab(app, drag, true);
        }
    };
    let menu = PopupAt::new(None);
    let context_menu = move |event: ev::MouseEvent| {
        event.prevent_default();
        menu.set(Some(browser::pointer(&event)));
    };
    view! {
        <div class="tab-bar">
            <Show when=move || !is_left_open.get()>
                <div class="tab-bar-start">
                    <MainMenu />
                    <CommandButton command=Command::ToggleLeftIsland glyph=Glyph::Sidebar title="Show Folder Pane" />
                    <WorkspacePill />
                    <span class="pill-line"></span>
                </div>
            </Show>
            <div
                class="tabs"
                class:lifting=move || drag.is_active()
                class:settling=move || drag.is_settling()
                class:outside=move || drag.is_outside()
                node_ref=drag.strip
                on:wheel=wheel
                on:click=click
            >
                <div class="tab-line" role="tablist" aria-label="Open documents">
                    <For each=move || tabs.get() key=|id| *id let(id)>
                        <TabView id />
                    </For>
                </div>
                <TabAdders />
                {move || arrival.get().map(|left| view! {
                    <span class="tab-arrival" style:left=format!("{left}px") aria-hidden="true"></span>
                })}
            </div>
            <div class="tab-bar-end" on:contextmenu=context_menu>
                <span class="space"></span>
                <Show when=move || overflows.get() && has_list()>
                    <CommandButton command=Command::Space(SidebarPanel::Tabs) glyph=Glyph::Stack title="Show all tabs in the left pane" />
                </Show>
                <Show when=move || !is_right_open.get()>
                    <CommandButton command=Command::ToggleRightIsland glyph=Glyph::SidebarRight title="Show Right Island" />
                    <WindowButtons />
                </Show>
            </div>
            <StripMenu at=menu />
        </div>
    }
}

/// Whether there are more tabs than the strip can show at once.
fn use_overflow(strip: NodeRef<html::Div>, tabs: Memo<Vec<Uuid>>) -> RwSignal<bool> {
    let overflows = RwSignal::new(false);
    let size = browser::use_size(strip);
    Effect::new(move || {
        size.track();
        tabs.track();
        // Once the tabs have their new widths.
        request_animation_frame(move || {
            if let Some(strip) = strip.try_get_untracked().flatten() {
                overflows.try_set(strip.scroll_width() > strip.client_width() + 1);
            }
        });
    });
    overflows
}
