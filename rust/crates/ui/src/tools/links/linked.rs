//! "Linked Mentions": the notes that link to the open one.

use super::{Folding, Hint, path_in_front, rows::MentionRows};
use crate::state::{use_answers, use_app};
use leptos::prelude::*;
use model::settings::NoteList;

#[component]
pub fn LinkedMentions() -> impl IntoView {
    let app = use_app();
    let mentions =
        use_answers(move || path_in_front(app), |project, path| async move { project.backlinks(&path).await });
    view! {
        <Folding title="LINKED MENTIONS" list=NoteList::Linked count=Signal::derive(move || Some(mentions.with(Vec::len)))>
            <MentionRows mentions />
            <Hint when=Signal::derive(move || mentions.with(Vec::is_empty)) text="No notes in this workspace link here yet." />
        </Folding>
    }
}
