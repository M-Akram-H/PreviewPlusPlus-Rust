//! All commands and shortcuts, to look through and to run (Swift: ShortcutGuideView.swift).

mod catalog;

use super::palette::{PaletteEmpty, PaletteFrame, Scope, show_nearest};
use crate::{
    commands::Command,
    state::{App, use_app},
    widgets::{Glyph, Icon, Keycaps},
};
use catalog::{Entry, entries, sections};
use leptos::{html, prelude::*};

#[component]
pub fn Shortcuts() -> impl IntoView {
    let app = use_app();
    let query = RwSignal::new(String::new());
    let selected = RwSignal::new(None::<usize>);
    let list = NodeRef::<html::Ul>::new();
    let all = untrack(|| entries(app));
    let found = Memo::new(move |_| query.with(|query| sections(&all, query)));
    let count = Memo::new(move |_| found.with(|found| found.iter().map(|(_, entries)| entries.len()).sum::<usize>()));
    Effect::new(move || {
        query.track();
        selected.set(None);
    });
    // Without a selection, the first press takes the first or the last row.
    let step = move |by: isize| {
        let Some(last) = count.get_untracked().checked_sub(1) else { return };
        let next = match selected.get_untracked() {
            Some(index) => index.saturating_add_signed(by).min(last),
            None if by > 0 => 0,
            None => last,
        };
        selected.set(Some(next));
        // Headings are rows of the list as well.
        let headings = found.with_untracked(|found| {
            let mut before = 0;
            found.iter().take_while(|(_, entries)| (before <= next).then(|| before += entries.len()).is_some()).count()
        });
        show_nearest(list, next + headings);
    };
    let submit = move |_| {
        // While browsing, Enter runs only what was chosen with the arrow keys.
        let index =
            selected.get_untracked().or_else(|| query.with_untracked(|query| (!query.trim().is_empty()).then_some(0)));
        let entry = found.with_untracked(|found| found.iter().flat_map(|(_, entries)| entries).nth(index?).cloned());
        run(app, entry.and_then(|entry| entry.command));
    };
    let row = move |index: usize, entry: Entry| {
        let command = entry.command;
        let place = entry.keys.is_empty().then_some(entry.section);
        let keys = entry.keys.into_iter().enumerate().map(|(index, keys)| {
            view! {
                {(index > 0).then_some("/")}
                <Keycaps keys />
            }
        });
        view! {
            <li
                class="choice shortcut"
                class:selected=move || selected.get() == Some(index)
                class:runs=command.is_some()
                on:click=move |_| run(app, command)
            >
                <Icon glyph=glyph(entry.section) />
                <span class="choice-text"><strong>{entry.title}</strong></span>
                <span class="choice-hint">{place}{keys.collect_view()}</span>
            </li>
        }
    };
    let rows = move || {
        let mut index = 0;
        let section = |(title, entries): (&'static str, Vec<Entry>)| {
            let rows = entries.into_iter().map(|entry| {
                index += 1;
                row(index - 1, entry)
            });
            view! {
                <li class="palette-heading">{title}</li>
                {rows.collect_view()}
            }
        };
        found.get().into_iter().map(section).collect_view()
    };
    view! {
        <PaletteFrame
            scope=Signal::stored(Scope { glyph: Glyph::Keyboard, name: "Shortcuts".into(), ..Default::default() })
            placeholder="Search commands and shortcuts".to_owned()
            query
            step
            submit
            footer=|| view! {
                <span class="palette-hint"><Keycaps keys=vec!["↑↓".to_owned()] />"Browse"</span>
                <span class="palette-hint"><Keycaps keys=vec!["↩".to_owned()] />"Run"</span>
            }
        >
            <Show
                when=move || { count.get() > 0 }
                fallback=|| view! { <PaletteEmpty text="No matching commands." /> }
            >
                <ul class="palette-list" node_ref=list>{rows}</ul>
            </Show>
        </PaletteFrame>
    }
}

/// Closes the list and does it. Keys that views handle themselves do nothing here.
fn run(app: App, command: Option<Command>) {
    let Some(command) = command else { return };
    app.close_overlay();
    // The document has the keyboard again after that.
    let run = move || {
        if untrack(|| command.is_available(app)) {
            command.run(app);
        } else {
            app.tell(format!("“{}” isn’t available here.", command.title()));
        }
    };
    set_timeout(run, std::time::Duration::ZERO);
}

fn glyph(section: &str) -> Glyph {
    match section {
        "File" => Glyph::Document,
        "Edit" | "Find Options" => Glyph::Search,
        "View" | "PDF Reading" | "EPUB Reading" => Glyph::Rectangle,
        "PDF Tools" => Glyph::PenTip,
        "Markdown" => Glyph::List,
        "Panes" | "Sidebar" => Glyph::Sidebar,
        "Tabs and Navigation" | "Window" => Glyph::Stack,
        "Quick Open" => Glyph::Folder,
        "Graph" => Glyph::Graph,
        "Vim" => Glyph::TextCursor,
        _ => Glyph::Keyboard,
    }
}
