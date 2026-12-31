//! What is around a note: who links to it, where its links lead, who names it without a link, and all tags.
//!
//! Swift: NoteLinksView.swift, MentionRows.swift

mod linked;
mod outgoing;
mod rows;
mod tags;
mod unlinked;

use crate::{
    state::{App, use_app},
    widgets::{Glyph, Icon},
};
use leptos::prelude::*;
use linked::LinkedMentions;
use model::settings::NoteList;
use outgoing::OutgoingLinks;
use tags::Tags;
use unlinked::UnlinkedMentions;

#[component]
pub fn NoteLinks() -> impl IntoView {
    view! {
        <LinkedMentions />
        <OutgoingLinks />
        <UnlinkedMentions />
        <Tags />
    }
}

/// A list that folds away behind its title. The settings remember which ones are open.
#[component]
fn Folding(
    title: &'static str,
    list: NoteList,
    /// `None` until somebody looks.
    #[prop(into)]
    count: Signal<Option<usize>>,
    children: ChildrenFn,
) -> impl IntoView {
    let app = use_app();
    let is_open = is_open(app, list);
    let arrow = Signal::derive(move || if is_open.get() { Glyph::ChevronDown } else { Glyph::ChevronRight });
    let toggle = move |_| {
        let was_open = is_open.get_untracked();
        app.change_settings(|settings| {
            settings.views.open_lists.retain(|open| *open != list);
            if !was_open {
                settings.views.open_lists.push(list);
            }
        });
    };
    view! {
        <section class="tool-section">
            <button type="button" class="mentions-head" aria-expanded=move || is_open.get().to_string() on:click=toggle>
                <Icon glyph=arrow />
                {title}
                {move || count.get().map(|count| view! { <span>{count}</span> })}
            </button>
            <Show when=move || is_open.get()>{children()}</Show>
        </section>
    }
}

fn is_open(app: App, list: NoteList) -> Memo<bool> {
    Memo::new(move |_| app.settings.with(|settings| settings.views.open_lists.contains(&list)))
}

/// The note in front.
fn path_in_front(app: App) -> Option<String> {
    app.session.with(|session| session.focused().map(|pane| pane.path.clone())).filter(|path| !path.is_empty())
}

#[component]
fn Hint(#[prop(into)] when: Signal<bool>, text: &'static str) -> impl IntoView {
    view! { <Show when=move || when.get()><p class="tool-hint">{text}</p></Show> }
}
