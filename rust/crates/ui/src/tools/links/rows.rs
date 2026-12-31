//! Places in notes, under the names of the notes.
//!
//! Swift: MentionRows.swift

use crate::{
    state::{App, Jump, use_app},
    widgets::{Glyph, Icon},
};
use leptos::{ev, prelude::*};
use model::{file::file_stem, link::Mention, search::Place};

#[component]
pub fn MentionRows(#[prop(into)] mentions: Signal<Vec<Mention>>) -> impl IntoView {
    let app = use_app();
    let row = move |mention: Mention| {
        let title = format!("Open {}:{} (Ctrl+Click for new tab)", mention.path, mention.line + 1);
        let (line, snippet) = (mention.line + 1, mention.snippet.clone());
        view! {
            <button type="button" title=title on:click=move |event| open(app, &mention, &event)>
                <span class="mention-line">"L"{line}</span>
                <span class="mention-words">{snippet}</span>
            </button>
        }
    };
    let note = move |mentions: &[Mention]| {
        let path = &mentions[0].path;
        view! {
            <li>
                <div class="mention-note" title=path.clone()>
                    <Icon glyph=Glyph::Document />
                    <strong>{file_stem(path).to_owned()}</strong>
                    <span>{mentions.len()}</span>
                </div>
                {mentions.iter().cloned().map(row).collect_view()}
            </li>
        }
    };
    let notes =
        move || mentions.with(|mentions| mentions.chunk_by(|one, next| one.path == next.path).map(note).collect_view());
    view! { <ul class="mentions">{notes}</ul> }
}

pub fn open(app: App, mention: &Mention, event: &ev::MouseEvent) {
    let jump = Some(Jump::Place(Place::Line(mention.line)));
    if event.ctrl_key() || event.meta_key() {
        app.open_in_new_tab(&mention.path, jump);
    } else {
        app.open_at(&mention.path, jump);
    }
}
