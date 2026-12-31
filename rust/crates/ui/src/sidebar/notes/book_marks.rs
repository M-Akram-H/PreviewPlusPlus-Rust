//! What was marked in a book.

use super::{COPY, SpaceEmpty, SpaceHeader};
use crate::{
    book::{BookDocument, dot, glyph},
    browser,
    steering::use_rows,
    widgets::{Glyph, Icon, IconButton, Menu, MenuItem, MenuLine, PopupAt},
};
use leptos::{ev, prelude::*};
use model::{
    book::{BookMark, MarkKind},
    citation::Source,
    search::Place,
};

#[component]
pub fn BookMarks(document: BookDocument) -> impl IntoView {
    let app = document.app;
    let marks = Memo::new(move |_| {
        let listed = app.settings.with(|settings| settings.views.listed);
        let is_listed = |mark: &&BookMark| match mark.kind {
            MarkKind::Bookmark => listed.bookmarks,
            MarkKind::Note => listed.notes,
            _ => listed.highlights,
        };
        // Bookmarks first, as in a PDF.
        document.marks.with(|marks| {
            let (first, rest) = marks.iter().filter(is_listed).cloned().partition::<Vec<_>, _>(is_bookmark);
            first.into_iter().chain(rest).collect::<Vec<_>>()
        })
    });
    let is_empty = move || marks.with(Vec::is_empty);
    let has_quotes = move || marks.with(|marks| marks.iter().any(|mark| !is_bookmark(mark)));
    let copy_all = move |_| {
        let quotes = marks.get_untracked().into_iter().filter(|mark| !is_bookmark(mark));
        copy(document, &quotes.collect::<Vec<_>>());
    };
    let list = NodeRef::new();
    use_rows(app, list);
    view! {
        <SpaceHeader title="Highlights & Notes" count=Signal::derive(move || Some(marks.with(Vec::len)))>
            <Show when=has_quotes>
                <IconButton
                    glyph=Glyph::Copy
                    label=COPY
                    in_bar=true
                    detail=Signal::stored(Some("Copies the ones shown, with their sources".to_owned()))
                    press=copy_all
                />
            </Show>
        </SpaceHeader>
        <div class="space-line"></div>
        <Show
            when=move || !is_empty()
            fallback=|| view! {
                <SpaceEmpty
                    glyph=Glyph::Brain
                    title="No Highlights or Notes"
                    text="Bookmarks, highlights, underlines, strikethroughs, and notes in this EPUB will appear here."
                />
            }
        >
            <div class="space-scroll cards" node_ref=list>
                {move || marks.get().into_iter().map(|mark| view! { <Card document mark /> }).collect_view()}
            </div>
        </Show>
    }
}

#[component]
fn Card(document: BookDocument, mark: BookMark) -> impl IntoView {
    let menu = PopupAt::new(None);
    let BookMark { id, chapter, kind, color, .. } = mark;
    let excerpt = mark.excerpt();
    let mark = StoredValue::new(mark);
    let show = move |edits: bool| mark.with_value(|mark| document.show_mark(mark, edits));
    let context_menu = move |event: ev::MouseEvent| {
        event.prevent_default();
        menu.set(Some(browser::pointer(&event)));
    };
    view! {
        <button
            type="button"
            class="card"
            class:current=move || document.editing.get() == Some(id)
            on:click=move |_| show(false)
            on:contextmenu=context_menu
        >
            <span class="card-head">
                <span class="card-dot" style:background=dot(kind, color)></span>
                <Icon glyph=glyph(kind) />
                {kind.label()}
                <span class="count">{format!("Ch. {}", chapter + 1)}</span>
            </span>
            <span class="card-text">{excerpt}</span>
        </button>
        <Menu at=menu>
            {(kind != MarkKind::Bookmark).then(|| view! {
                <MenuItem label="Copy with Source" press=move |()| copy(document, &[mark.get_value()]) />
            })}
            <MenuItem label=format!("Jump to Chapter {}", chapter + 1) press=move |()| show(false) />
            {(kind != MarkKind::Bookmark).then(|| view! { <MenuItem label="Edit Note" press=move |()| show(true) /> })}
            <MenuLine />
            <MenuItem label=if kind == MarkKind::Bookmark { "Remove Bookmark" } else { "Delete" } danger=true press=move |()| document.delete_mark(id) />
        </Menu>
    }
}

fn is_bookmark(mark: &BookMark) -> bool {
    mark.kind == MarkKind::Bookmark
}

fn copy(document: BookDocument, marks: &[BookMark]) {
    let file = document.app.cited(&document.path.get_untracked());
    let quotes = marks.iter().map(|mark| {
        let name = document.chapter_name(mark.chapter);
        Source::new(&file, Some(Place::Chapter(mark.chapter))).in_chapter(name.as_deref()).quote(&mark.excerpt())
    });
    document.app.copy_quotes(&file, &quotes.collect::<Vec<_>>().join("\n\n"));
}
