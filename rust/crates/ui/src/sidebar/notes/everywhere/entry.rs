//! One highlight or note, and its menu.

use crate::{
    book, browser,
    state::{App, ListedFile, Shown},
    widgets::{Glyph, Icon, Menu, MenuItem, MenuLine, PopupAt},
};
use leptos::{ev, prelude::*};
use model::{
    highlights::{Highlight, HighlightKind},
    search::Place,
};
use std::{collections::HashSet, sync::Arc};

/// The entry that a menu is about.
type Of = RwSignal<Option<(Arc<ListedFile>, Highlight)>>;

#[component]
pub fn Entry(app: App, file: Arc<ListedFile>, highlight: Highlight, menu_at: PopupAt, menu_of: Of) -> impl IntoView {
    let Highlight { id, kind, place, excerpt, .. } = highlight.clone();
    let of = StoredValue::new((file, highlight));
    let is_chosen = Memo::new(move |_| app.highlights.chosen.with(|chosen| chosen.contains(&id)));
    let press = move |event: ev::MouseEvent| {
        of.with_value(|(file, highlight)| {
            if event.ctrl_key() || event.meta_key() {
                app.highlights.toggle(&highlight.id);
            } else {
                app.open_highlight(file, highlight);
            }
        });
    };
    let context_menu = move |event: ev::MouseEvent| {
        event.prevent_default();
        menu_of.set(Some(of.get_value()));
        menu_at.set(Some(browser::pointer(&event)));
    };
    let color = of.with_value(|(_, highlight)| dot(highlight));
    view! {
        <button
            type="button"
            class="card"
            class:chosen=is_chosen
            aria-pressed=move || is_chosen.get().then_some("true")
            on:click=press
            on:contextmenu=context_menu
        >
            <span class="card-head">
                <span class="card-dot" style:background=color></span>
                <Icon glyph=glyph(kind) />
                {kind.label()}
                <span class="count">{where_it_is(place)}</span>
            </span>
            <span class="card-text">{excerpt}</span>
        </button>
    }
}

/// One menu for all entries, as there can be thousands of them.
#[component]
pub fn EntryMenu(app: App, shown: Memo<Arc<Vec<Shown>>>, at: PopupAt, of: Of) -> impl IntoView {
    let chosen = move || app.highlights.chosen.get();
    let with_entry = move |act: &dyn Fn(&ListedFile, &Highlight)| {
        if let Some((file, highlight)) = of.get_untracked() {
            act(&file, &highlight);
        }
    };
    let id = move || of.with(|of| of.as_ref().map(|(_, highlight)| highlight.id.clone())).unwrap_or_default();
    let can_copy = move || of.with(|of| of.as_ref().is_some_and(|(file, _)| file.file.can_copy));
    view! {
        <Menu at>
            <MenuItem label="Open" press=move |()| with_entry(&|file, highlight| app.open_highlight(file, highlight)) />
            <MenuItem
                label=Signal::derive(move || if chosen().contains(&id()) { "Deselect" } else { "Select" }.to_owned())
                press=move |()| with_entry(&|_, highlight| app.highlights.toggle(&highlight.id))
            />
            <Show when=can_copy>
                <MenuLine />
                <MenuItem
                    label="Copy with Source"
                    press=move |()| app.copy_highlights(&shown.get_untracked(), Some(&HashSet::from([untrack(id)])))
                />
                <Show when=move || { chosen().len() > 1 && chosen().contains(&id()) }>
                    <MenuItem
                        label=format!("Copy {} Selected with Sources", untrack(chosen).len())
                        press=move |()| app.copy_highlights(&shown.get_untracked(), Some(&untrack(chosen)))
                    />
                </Show>
            </Show>
        </Menu>
    }
}

fn where_it_is(place: Place) -> String {
    match place {
        Place::Page(page) => format!("p.{}", page + 1),
        Place::Chapter(chapter) => format!("Ch. {}", chapter + 1),
        Place::Line(_) => String::new(),
    }
}

/// The colour of a highlight. In a book, lines have that of the text.
fn dot(highlight: &Highlight) -> String {
    match highlight.kind {
        HighlightKind::Bookmark => book::dot(model::book::MarkKind::Bookmark, highlight.color),
        HighlightKind::Underline if highlight.mark.is_some() => {
            book::dot(model::book::MarkKind::Underline, highlight.color)
        }
        HighlightKind::Strikethrough if highlight.mark.is_some() => {
            book::dot(model::book::MarkKind::Strikethrough, highlight.color)
        }
        _ => highlight.color.css(),
    }
}

const fn glyph(kind: HighlightKind) -> Glyph {
    match kind {
        HighlightKind::Bookmark => Glyph::BookmarkFilled,
        HighlightKind::Highlight => Glyph::Highlight,
        HighlightKind::Underline => Glyph::Underline,
        HighlightKind::Strikethrough => Glyph::Strike,
        HighlightKind::StickyNote | HighlightKind::Note => Glyph::NoteText,
        HighlightKind::TextBox => Glyph::TextBox,
    }
}
