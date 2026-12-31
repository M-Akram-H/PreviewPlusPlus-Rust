//! The pill in the lower left corner: the page, the zoom and the tool in hand.
//!
//! Swift: WorkspaceWindowView+PDFControls.swift

use super::viewer::Viewer;
use crate::{
    browser,
    commands::Command,
    widgets::{Glyph, Icon},
};
use leptos::{ev, html, prelude::*};

#[component]
pub fn PagePill(viewer: Viewer) -> impl IntoView {
    let page = Memo::new(move |_| viewer.page());
    let count = Memo::new(move |_| viewer.document.page_count());
    // A click on "Page 3 of 12", or the menu, turns the number into a field for another one.
    let is_editing = viewer.is_choosing_page;
    let field = NodeRef::<html::Input>::new();
    Effect::new(move || {
        if let Some(field) = field.get() {
            browser::take_keyboard(field.into(), |_| {});
        }
    });
    let end = move || is_editing.set(false);
    let on_key = move |event: ev::KeyboardEvent| {
        match event.key().as_str() {
            "Enter" if viewer.go_to_named(&event_target_value(&event)) => end(),
            "Enter" => {}
            "Escape" => end(),
            _ => return event.stop_propagation(),
        }
        event.prevent_default();
        event.stop_propagation();
    };
    let app = viewer.app;
    let help = move || {
        let keys = untrack(|| Command::GoToPage.shown_shortcut(app)).unwrap_or_default();
        format!("Go to Page… ({keys})")
    };
    let is_bookmarked = Memo::new(move |_| viewer.is_bookmarked(page.get()));
    let bookmark_title = move || if is_bookmarked.get() { "Remove Bookmark" } else { "Bookmark This Page" };
    let bookmark_help = move || {
        let keys = untrack(|| Command::ToggleBookmark.shown_shortcut(app)).unwrap_or_default();
        format!("{} ({keys})", bookmark_title())
    };
    let percent = move || format!("• {:.0}%", viewer.zoom_factor() * 100.0);
    view! {
        <Show when=move || { count.get() > 0 }>
            <div class="pill status-pill start">
                <button type="button" aria-label="Previous Page" title="Previous Page" disabled=move || page.get() == 0 on:click=move |_| viewer.step_page(-1)>
                    <Icon glyph=Glyph::Back />
                </button>
                <span class="page-number" title=help on:click=move |_| is_editing.set(true)>
                    "Page "
                    <Show when=move || is_editing.get() fallback=move || page.get() + 1>
                        <input
                            type="text"
                            aria-label="Page number"
                            node_ref=field
                            on:keydown=on_key
                            on:blur=move |_| is_editing.set(false)
                        />
                    </Show>
                    {move || format!(" of {}", count.get())}
                </span>
                <button type="button" aria-label="Next Page" title="Next Page" disabled=move || { page.get() + 1 >= count.get() } on:click=move |_| viewer.step_page(1)>
                    <Icon glyph=Glyph::Forward />
                </button>
                <Show when=move || !viewer.document.is_read_only()>
                    <button
                        type="button"
                        aria-label=bookmark_title
                        title=bookmark_help
                        aria-pressed=move || is_bookmarked.get().to_string()
                        on:click=move |_| viewer.toggle_bookmark(page.get_untracked())
                    >
                        <Icon glyph=Signal::derive(move || {
                            if is_bookmarked.get() { Glyph::BookmarkFilled } else { Glyph::Bookmark }
                        }) />
                    </button>
                </Show>
                <span>{percent}</span>
                {move || viewer.tool.get().map(|tool| view! {
                    <span class="tool-dot" style:background=move || viewer.tool_color().map(|color| viewer.shown(color))></span>
                    <span class="tool-name">{format!("• {}", tool.hint())}</span>
                    <span class="tool-keys">{if tool.has_color() { "• Esc exit • Alt+↑/↓ color" } else { "• Esc exit" }}</span>
                })}
            </div>
        </Show>
    }
}
