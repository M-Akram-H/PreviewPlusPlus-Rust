//! The rows: the name of a file, then what was marked in it.

use super::entry::{Entry, EntryMenu};
use crate::{
    state::{App, ListedFile, Shown},
    steering::use_rows,
    widgets::PopupAt,
};
use leptos::{ev, html, prelude::*};
use model::{file::file_name, highlights::Highlight, pdf::InkColor};
use std::sync::Arc;

/// Long lists grow while one scrolls down, because thousands of rows would take a while to appear.
const ROWS: usize = 200;
/// So many pixels before the end.
const EARLY: i32 = 1500;

#[derive(Clone)]
pub enum Row {
    File(Arc<ListedFile>, usize),
    Entry(Arc<ListedFile>, Highlight),
}

/// A row stays as it is while its key does.
#[derive(PartialEq, Eq, Hash)]
enum Key {
    File(String, usize),
    Entry(String, String, InkColor),
}

impl Row {
    fn key(&self) -> Key {
        match self {
            Self::File(file, count) => Key::File(file.file.path.clone(), *count),
            Self::Entry(_, entry) => Key::Entry(entry.id.clone(), entry.excerpt.clone(), entry.color),
        }
    }
}

fn rows(shown: &[Shown], most: usize) -> Vec<Row> {
    let rows = shown.iter().flat_map(|shown| {
        let entries = shown.entries().map(|entry| Row::Entry(shown.file.clone(), entry.clone()));
        [Row::File(shown.file.clone(), shown.count())].into_iter().chain(entries)
    });
    rows.take(most).collect()
}

#[component]
pub fn List(app: App, shown: Memo<Arc<Vec<Shown>>>) -> impl IntoView {
    let most = RwSignal::new(ROWS);
    let list = NodeRef::<html::Div>::new();
    use_rows(app, list);
    let grow = move |event: ev::Event| {
        let list = event_target::<web_sys::HtmlElement>(&event);
        let below = list.scroll_height() - list.scroll_top() - list.client_height();
        let all = shown.with_untracked(|shown| shown.iter().map(|file| file.count() + 1).sum::<usize>());
        if below < EARLY && most.get_untracked() < all {
            most.update(|most| *most += ROWS);
        }
    };
    let menu_at: PopupAt = RwSignal::new(None);
    let menu_of = RwSignal::new(None);
    let row = move |row: Row| match row {
        Row::File(file, count) => view! {
            <h3 class="cards-file" title=file.shown.clone()>
                <span>{file_name(&file.file.path).to_owned()}</span>
                <span class="count">{count}</span>
            </h3>
        }
        .into_any(),
        Row::Entry(file, highlight) => view! { <Entry app file highlight menu_at menu_of /> }.into_any(),
    };
    view! {
        <div class="space-scroll cards everywhere" node_ref=list on:scroll=grow>
            <For each=move || shown.with(|shown| rows(shown, most.get())) key=Row::key children=row />
        </div>
        <EntryMenu app shown at=menu_at of=menu_of />
    }
}
