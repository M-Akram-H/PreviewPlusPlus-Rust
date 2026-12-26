//! What was marked in a PDF, or how a note is built (Swift: NotesAndHighlightsSpaceView.swift).
//!
//! `everywhere` lists what was marked in all files.

mod annotations;
mod book_marks;
mod card;
mod everywhere;
mod outline;
mod tasks;

use super::{SpaceEmpty, SpaceHeader};
use crate::{
    state::{OpenDocument, use_app},
    widgets::{Glyph, Icon},
};
use annotations::Annotations;
use book_marks::BookMarks;
use everywhere::Everywhere;
use leptos::prelude::*;
use model::{document::DocumentKind, workspace::WorkspaceKind};
use outline::Outline;

/// What the button at the top is called, whatever it copies.
const COPY: &str = "Copy Highlights and Notes";

#[component]
pub fn Notes() -> impl IntoView {
    let app = use_app();
    app.keep_highlights_choice();
    let is_everywhere = Memo::new(move |_| app.lists_all_highlights());
    let everywhere = move || match app.current_workspace() {
        Some(place) if place.kind == WorkspaceKind::Group => "Group",
        Some(place) if place.has_folder() => "Workspace",
        _ => "Open Tabs",
    };
    view! {
        <div class="notes-scope" role="group" aria-label="Show highlights and notes from">
            <button
                type="button"
                class:active=move || !is_everywhere.get()
                aria-pressed=move || (!is_everywhere.get()).to_string()
                on:click=move |_| app.list_all_highlights(false)
            >
                <Icon glyph=Glyph::Document />
                "This File"
            </button>
            <button
                type="button"
                class:active=is_everywhere
                aria-pressed=move || is_everywhere.get().to_string()
                on:click=move |_| app.list_all_highlights(true)
            >
                <Icon glyph=Glyph::Stack />
                {everywhere}
            </button>
        </div>
        <Show when=move || is_everywhere.get() fallback=|| view! { <ThisFile /> }>
            <Everywhere />
        </Show>
    }
}

#[component]
fn ThisFile() -> impl IntoView {
    let app = use_app();
    move || {
        match app.focused_document() {
        Some(OpenDocument::Pdf(viewer)) => view! { <Annotations viewer /> }.into_any(),
        Some(OpenDocument::Note(editor)) if editor.document.kind == DocumentKind::Markdown => {
            view! { <Outline editor /> }.into_any()
        }
        Some(OpenDocument::Book(document)) => view! { <BookMarks document /> }.into_any(),
        Some(_) => view! {
            <SpaceHeader title="Highlights & Notes" />
            <div class="space-line"></div>
            <SpaceEmpty glyph=Glyph::Brain title="No Notes Available" text="Open a PDF, EPUB, or Markdown note to review highlights and notes." />
        }
        .into_any(),
        None => view! {
            <SpaceHeader title="Highlights & Notes" />
            <div class="space-line"></div>
            <SpaceEmpty glyph=Glyph::Brain title="Nothing Open" text="Open a PDF or Markdown note to inspect all highlights and notes." />
        }
        .into_any(),
    }
    }
}
