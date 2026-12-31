//! Highlights and notes from every PDF and book in the workspace, grouped by file
//! (Swift: WorkspaceHighlightsView.swift).
//!
//! `list` has the rows, `entry` is one of them.

mod entry;
mod list;

use super::{COPY, SpaceEmpty, SpaceHeader};
use crate::{
    browser::folded,
    state::{App, Shown, matching, use_app},
    widgets::{Glyph, IconButton},
};
use leptos::prelude::*;
use list::List;
use std::sync::Arc;

#[component]
pub fn Everywhere() -> impl IntoView {
    let app = use_app();
    let highlights = app.highlights;
    app.follow_highlights();
    let shown = Memo::new(move |_| {
        let words = folded(&highlights.query.get());
        let listed = app.settings.with(|settings| settings.views.listed);
        Arc::new(highlights.files.with(|files| matching(files, &words, listed)))
    });
    Effect::new(move || shown.with(|shown| highlights.choose_only(shown)));
    view! {
        <Header app shown />
        <div class="notes-search">
            <input
                type="search"
                spellcheck="false"
                placeholder="Search highlights and notes…"
                aria-label="Search highlights and notes"
                prop:value=highlights.query
                on:input=move |event| highlights.query.set(event_target_value(&event))
            />
        </div>
        <div class="space-line"></div>
        <Show when=move || shown.with(|shown| !shown.is_empty()) fallback=move || view! { <Nothing app /> }>
            <List app shown />
        </Show>
        <LeftOut app />
    }
}

#[component]
fn Header(app: App, shown: Memo<Arc<Vec<Shown>>>) -> impl IntoView {
    let highlights = app.highlights;
    let chosen = Memo::new(move |_| highlights.chosen.with(|chosen| chosen.len()));
    let count =
        Signal::derive(move || (chosen.get() == 0).then(|| shown.with(|files| files.iter().map(Shown::count).sum())));
    let can_copy = move || {
        highlights.chosen.with(|ids| {
            let ids = (!ids.is_empty()).then_some(ids);
            shown.with(|files| files.iter().any(|file| file.file.file.can_copy && file.meant(ids).next().is_some()))
        })
    };
    let detail = Signal::derive(move || {
        let text = if chosen.get() == 0 {
            "Copies the ones shown, with their sources. Ctrl-click entries to copy only those."
        } else {
            "Copies the selected ones, with their sources"
        };
        Some(text.to_owned())
    });
    let copy = move |_| {
        let ids = highlights.chosen.get_untracked();
        app.copy_highlights(&shown.get_untracked(), (!ids.is_empty()).then_some(&ids));
    };
    view! {
        <SpaceHeader title="Highlights & Notes" count>
            <Show when=move || highlights.is_reading.get()>
                <span class="spinner" role="status" aria-label="Reading files"></span>
            </Show>
            <Show when=move || { chosen.get() > 0 }>
                <span class="count">{move || format!("{} selected", chosen.get())}</span>
                <button type="button" class="notes-clear" on:click=move |_| highlights.chosen.update(|all| all.clear())>
                    "Clear"
                </button>
            </Show>
            <IconButton
                glyph=Glyph::Copy
                label=COPY
                in_bar=true
                detail
                disabled=Signal::derive(move || !can_copy())
                press=copy
            />
        </SpaceHeader>
    }
}

/// Why there is no list.
#[component]
fn Nothing(app: App) -> impl IntoView {
    let highlights = app.highlights;
    move || {
        if highlights.is_reading.get() {
            // The header already says so.
            return ().into_any();
        }
        let query = highlights.query.with(|query| query.trim().to_owned());
        let (glyph, title, text) = if highlights.files.with(Vec::is_empty) {
            (
                Glyph::Brain,
                "No Highlights or Notes".to_owned(),
                "Bookmarks, highlights, notes, and text boxes from the PDFs and EPUBs here will appear in this list.",
            )
        } else if query.is_empty() {
            (
                Glyph::Brain,
                "Highlights and Notes Are Hidden".to_owned(),
                "Choose what to show under Left Pane Contents in Settings.",
            )
        } else {
            (Glyph::Search, format!("No Results for “{query}”"), "Check the spelling or try a new search.")
        };
        view! { <SpaceEmpty glyph title text /> }.into_any()
    }
}

/// How many files are missing in the list.
#[component]
fn LeftOut(app: App) -> impl IntoView {
    let left_out = app.highlights.left_out;
    let not_here = move || match left_out.get().1 {
        0 => None,
        1 => Some("Skipped 1 file that isn’t downloaded".to_owned()),
        count => Some(format!("Skipped {count} files that aren’t downloaded")),
    };
    let skipped = move || match left_out.get().0 {
        0 => None,
        1 => Some("Skipped 1 locked or unreadable file".to_owned()),
        count => Some(format!("Skipped {count} locked or unreadable files")),
    };
    view! {
        <Show when=move || left_out.get() != (0, 0)>
            <div class="space-line"></div>
            <div class="notes-left-out">
                {move || not_here().map(|text| view! { <p>{text}</p> })}
                {move || skipped().map(|text| view! { <p>{text}</p> })}
            </div>
        </Show>
    }
}
