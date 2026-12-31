//! "Tags": every tag of the workspace, and the notes that have it.

use super::{Folding, Hint, rows::MentionRows};
use crate::{
    state::{use_answers, use_app},
    widgets::{Glyph, Icon},
};
use leptos::prelude::*;
use model::{link::TagCount, settings::NoteList};

#[component]
pub fn Tags() -> impl IntoView {
    let app = use_app();
    let tags =
        use_answers(move || app.project().map(|_| ()), |project, ()| async move { Ok(project.names().await?.tags) });
    let open = RwSignal::new(None::<String>);
    let row = move |tag: TagCount| {
        let name = StoredValue::new(tag.name.clone());
        let is_open = Memo::new(move |_| open.with(|open| open.as_deref() == Some(&name.get_value())));
        let hint = format!("Show the notes tagged #{}", tag.name);
        let toggle = move |_| open.set(if is_open.get_untracked() { None } else { Some(name.get_value()) });
        view! {
            <li>
                <button
                    type="button"
                    class="link-row"
                    title=hint
                    aria-expanded=move || is_open.get().to_string()
                    on:click=toggle
                >
                    <Icon glyph=Glyph::Hash />
                    <span>{tag.name}</span>
                    <small>{tag.count}</small>
                </button>
                <Show when=move || is_open.get()><Notes tag=name.get_value() /></Show>
            </li>
        }
    };
    view! {
        <Folding title="TAGS" list=NoteList::Tags count=Signal::derive(move || Some(tags.with(Vec::len)))>
            <ul class="mentions">{move || tags.get().into_iter().map(row).collect_view()}</ul>
            <Hint when=Signal::derive(move || tags.with(Vec::is_empty)) text="Write #tag in a note to find it here." />
        </Folding>
    }
}

#[component]
fn Notes(tag: String) -> impl IntoView {
    let mentions = use_answers(move || Some(tag.clone()), |project, tag| async move { project.tagged(&tag).await });
    view! { <div class="tagged-notes"><MentionRows mentions /></div> }
}
