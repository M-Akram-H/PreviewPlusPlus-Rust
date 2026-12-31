//! The pages of a document, with everything that floats above them.

use super::{
    context_menu::{PageContextMenu, PageMenu},
    document::PdfDocument,
    follower::Follower,
    locked::LockedPdf,
    page::PageView,
    page_pill::PagePill,
    redaction::RedactionBar,
    sharpness::fetch_ahead,
    text_box::panel::BoxPanel,
    thumbnails::ThumbnailRail,
    tools::Tool,
    viewer::Viewer,
};
use crate::{
    browser::{self, closest},
    find::FindBar,
    state::{OpenDocument, use_app},
    widgets::{Glyph, OnStage, StageFrame, Unavailable},
};
use leptos::{ev, prelude::*};
use model::{app::ErrorCode, file::file_name};
use uuid::Uuid;

/// Clicks in here belong to whoever is writing on a page, or end the writing themselves.
const NEAR_WRITING: &str = ".pages, .box-panel, .popup, .tools, .backdrop";

#[component]
pub fn PdfView(pane: Uuid) -> impl IntoView {
    let app = use_app();
    let Some(project) = app.project() else { return ().into_any() };
    let path = Memo::new(move |known: Option<&String>| {
        // The pane disappears from the session a moment before this view does.
        app.pane(pane).map(|pane| pane.path).or(known.cloned()).unwrap_or_default()
    });
    let document = PdfDocument::open(app, project, path);
    let viewer = Viewer::new(app, pane, document);
    viewer.listen_to_keys();
    viewer.keep_finding();
    app.register(pane, OpenDocument::Pdf(viewer));
    viewer.keep_writing_safe();
    on_cleanup(move || viewer.finish());
    browser::on_leave(move || {
        viewer.finish();
        document.is_saving()
    });
    let elsewhere = window_event_listener(ev::pointerdown, move |event| {
        if viewer.editing.with_untracked(Option::is_some) && closest(event.target(), NEAR_WRITING).is_none() {
            viewer.finish_editing(true);
        }
    });
    on_cleanup(move || elsewhere.remove());

    let visible = Memo::new(move |_| viewer.visible());
    fetch_ahead(visible, move |page, scale| {
        let is_there = page < document.page_count();
        is_there.then(|| document.page_address(page, scale, viewer.has_dark_pages(), &[])).flatten()
    });
    let on_wheel = move |event: ev::WheelEvent| {
        if event.ctrl_key() || event.meta_key() {
            event.prevent_default();
            let by = browser::zoomed(&event) - 1.0;
            let at = viewer.container.get_untracked().map(|pages| browser::pointer_in(&pages, &event));
            viewer.zoom_by(untrack(|| viewer.zoom_factor()) * by, at);
        } else {
            viewer.turned(&event);
        }
    };
    let cursor = Memo::new(move |_| viewer.hover.with(|hover| hover.cursor));
    let menu = PageMenu::new();
    view! {
        <div class="pdf">
            <ThumbnailRail viewer />
            <div class="pdf-canvas">
            <FindBar find=viewer.find step=move |by| viewer.step_match(by) />
            {move || document.problem.get().map(|problem| {
                if problem.code == ErrorCode::Locked {
                    return view! { <LockedPdf document /> }.into_any();
                }
                let title = format!("Could Not Open {}", document.path.with(|path| file_name(path).to_owned()));
                view! {
                    <Unavailable glyph=Glyph::Warning title text=problem.message>
                        <button type="button" on:click=move |_| document.refresh()>"Try Again"</button>
                    </Unavailable>
                }
                .into_any()
            })}
            <StageFrame stage=viewer.stage go=Callback::new(move |place| viewer.scroll_to(place))>
                <div
                    class="pages"
                    class:drawing=move || !matches!(viewer.tool.get(), None | Some(Tool::Markup(_)))
                    style:cursor=cursor
                    tabindex="0"
                    node_ref=viewer.container
                    on:scroll=move |_| viewer.scrolled()
                    on:wheel=on_wheel
                    on:pointerdown=move |event| viewer.pointer_down(event)
                    on:mousedown=move |event| viewer.mouse_down(event)
                    on:pointermove=move |event| viewer.pointer_move(event)
                    on:pointerup=move |event| viewer.pointer_up(event)
                    on:pointercancel=move |_| { viewer.cancel_gesture(); }
                    on:pointerleave=move |_| viewer.pointer_leave()
                    on:dblclick=move |event| viewer.double_click(event)
                    on:contextmenu=move |event| menu.open(viewer, event)
                    on:dragover=move |event| event.prevent_default()
                    on:drop=move |event| viewer.drop_files(&event)
                >
                    <OnStage stage=viewer.stage>
                        <For each=move || visible.get() key=|index| *index let(index)>
                            <PageView index viewer />
                        </For>
                        <Follower viewer />
                    </OnStage>
                </div>
            </StageFrame>
            <PageContextMenu viewer menu />
            <BoxPanel viewer />
            <RedactionBar viewer />
            <Show when=move || !app.is_floating()>
                <PagePill viewer />
            </Show>
            </div>
        </div>
    }
    .into_any()
}
