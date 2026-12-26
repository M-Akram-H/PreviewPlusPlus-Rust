//! A mark that was clicked, with its colour and its note (Swift: annotationEditorCard in EPUBReaderView.swift).

use super::{BookDocument, marks::glyph};
use crate::{
    browser::Debounce,
    widgets::{Glyph, Icon, IconButton},
};
use leptos::{ev, html, prelude::*};
use model::{book::BookMark, pdf::InkColor};
use uuid::Uuid;

#[component]
pub fn MarkCard(document: BookDocument) -> impl IntoView {
    // The card stays while the mark changes, and with it what is being written.
    let open = Memo::new(move |_| {
        let id = document.editing.get()?;
        document.marks.with(|marks| marks.iter().any(|mark| mark.id == id)).then_some(id)
    });
    move || open.get().map(|id| view! { <Card document id /> })
}

#[component]
fn Card(document: BookDocument, id: Uuid) -> impl IntoView {
    let mark = move || document.marks.with(|marks| marks.iter().find(|mark| mark.id == id).cloned());
    let Some(BookMark { kind, quote, note, .. }) = untrack(mark) else { return ().into_any() };
    let color = Memo::new(move |_| mark().map(|mark| mark.color));
    let draft = RwSignal::new(note.unwrap_or_default());
    let field = NodeRef::<html::Textarea>::new();
    Effect::new(move || {
        if let Some(field) = field.get() {
            request_animation_frame(move || drop(field.focus()));
        }
    });
    let written = move || {
        let note = draft.get_untracked().trim().to_owned();
        (!note.is_empty()).then_some(note)
    };
    // What is being written survives a crash. Undoing takes back the whole note, so it only hears of the end.
    let (pause, is_typed) = (Debounce::saving(500), StoredValue::new(false));
    let on_input = move |event| {
        draft.set(event_target_value(&event));
        is_typed.set_value(true);
        pause.run(move || document.save_note(id, written()));
    };
    let keep = move || {
        if is_typed.get_value() {
            document.save_note(id, written());
        }
        document.change_mark(id, |mark| mark.note = written());
    };
    let close = move || {
        keep();
        document.editing.set(None);
    };
    // Another mark or chapter takes the place of this card without losing what was written.
    on_cleanup(keep);
    let on_key = move |event: ev::KeyboardEvent| {
        if event.key() == "Escape" || event.key() == "Enter" && !event.shift_key() {
            event.prevent_default();
            event.stop_propagation();
            close();
        }
    };
    let dot = move |ink: InkColor| {
        view! {
            <button
                type="button"
                class="color-dot"
                class:active=move || color.get() == Some(ink)
                style:background=ink.css()
                title=ink.label()
                aria-label=ink.label()
                on:click=move |_| document.change_mark(id, |mark| mark.color = ink)
            ></button>
        }
    };
    let quote = quote.trim().to_owned();
    view! {
        <div class="mark-card" role="dialog" aria-label=kind.label() on:keydown=on_key>
            <header>
                <Icon glyph=glyph(kind) />
                <b>{kind.label()}</b>
                {kind.has_color().then(|| view! { <span class="color-dots">{InkColor::TOOLS.map(dot).collect_view()}</span> })}
                <IconButton glyph=Glyph::Trash label="Delete" press=move |_| document.delete_mark(id) />
            </header>
            {(!quote.is_empty()).then(|| view! { <p>{format!("“{quote}”")}</p> })}
            <textarea
                rows="2"
                aria-label="Note"
                placeholder="Add a note…"
                node_ref=field
                prop:value=draft
                on:input=on_input
            ></textarea>
            <footer><button type="button" class="primary" on:click=move |_| close()>"Close"</button></footer>
        </div>
    }
    .into_any()
}
