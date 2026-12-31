//! "Unlinked Mentions": where other notes name the open one without a link, and a button that makes it one.

use super::{Folding, Hint, is_open, path_in_front, rows::open};
use crate::{
    api::Project,
    notes::Change,
    state::{App, use_app},
};
use leptos::{prelude::*, task::spawn_local};
use model::{
    file::{SaveText, file_name, file_stem},
    link::UnlinkedMention,
    settings::NoteList,
};
use std::time::Duration;

/// Notes are saved again and again while somebody types.
const PAUSE: Duration = Duration::from_millis(500);

#[component]
pub fn UnlinkedMentions() -> impl IntoView {
    let app = use_app();
    let is_shown = is_open(app, NoteList::Unlinked);
    // Finding them reads every note, so it waits until someone looks.
    let mentions = RwSignal::new(None::<Vec<UnlinkedMention>>);
    let path = Memo::new(move |_| path_in_front(app).filter(|_| is_shown.get()));
    let times = StoredValue::new(0_u32);
    Effect::new(move |before: Option<Option<String>>| {
        app.changed.track();
        app.tree.track();
        let path = path.get();
        if before.as_ref() != Some(&path) {
            mentions.set(None);
        }
        times.update_value(|times| *times += 1);
        if let Some((project, path)) = app.project().zip(path.clone()) {
            let time = times.get_value();
            let ask = move || {
                if times.try_get_value() != Some(time) {
                    return;
                }
                spawn_local(async move {
                    let found = project.unlinked(&path).await;
                    if times.try_get_value() == Some(time) {
                        found.map_or_else(|error| app.report(error), |found| mentions.set(Some(found)));
                    }
                });
            };
            if mentions.with_untracked(Option::is_some) { set_timeout(ask, PAUSE) } else { ask() }
        }
        path
    });
    let row = move |found: UnlinkedMention| {
        let mention = found.mention.clone();
        let title = format!("Open {}:{} (Ctrl+Click for new tab)", mention.path, mention.line + 1);
        let (name, snippet) = (file_stem(&mention.path).to_owned(), mention.snippet.clone());
        let hint = format!("Turn “{}” into a link to this note", found.text);
        let link = move |_| {
            if let Some((project, target)) = untrack(|| app.project().zip(path.get())) {
                make_link(app, project, found.clone(), target);
            }
        };
        view! {
            <li class="unlinked">
                <button type="button" title=title on:click=move |event| open(app, &mention, &event)>
                    <strong>{name}</strong>
                    <span class="mention-words">{snippet}</span>
                </button>
                <button type="button" class="link-it" title=hint on:click=link>"Link"</button>
            </li>
        }
    };
    let rows = move || mentions.get().unwrap_or_default().into_iter().map(row).collect_view();
    view! {
        <Folding title="UNLINKED MENTIONS" list=NoteList::Unlinked count=Signal::derive(move || mentions.with(|found| found.as_ref().map(Vec::len)))>
            <ul class="mentions">{rows}</ul>
            <Hint when=Signal::derive(move || mentions.with(Option::is_none)) text="Looking…" />
            <Hint
                when=Signal::derive(move || mentions.with(|found| found.as_ref().is_some_and(Vec::is_empty)))
                text="No other note names this one without a link."
            />
        </Folding>
    }
}

/// Swift: link(_:to:) in WorkspaceSessionController+LinkedNotes.swift
fn make_link(app: App, project: Project, found: UnlinkedMention, target: String) {
    spawn_local(async move {
        let source = found.mention.path.clone();
        let link = match project.links_to(std::slice::from_ref(&target), &source).await {
            Ok(links) => worded(&links.join(""), &found.text, file_stem(&target)),
            Err(error) => return app.report(error),
        };
        let change = |text: &str| linking(text, &found, &link);
        let is_done = if let Some(open) = app.note_at(&source) {
            open.change_here(change)
        } else {
            let save = async || {
                let file = project.text(&source).await.ok()?;
                let change = change(&file.text)?;
                let mut text = file.text;
                text.replace_range(change.range, &change.text);
                project.save_text(&source, &SaveText { text, base: Some(file.version) }).await.ok()
            };
            save().await.is_some()
        };
        let name = file_name(&source);
        app.tell(if is_done {
            format!("Linked in “{name}”")
        } else {
            format!("“{name}” has changed. Nothing was linked.")
        });
    });
}

/// The sentence keeps reading as it was written.
fn worded(link: &str, words: &str, name: &str) -> String {
    match link.strip_prefix("[[").and_then(|link| link.strip_suffix("]]")) {
        Some(inside) if words != name => format!("[[{}|{words}]]", inside.split('|').next().unwrap_or(inside)),
        _ => link.to_owned(),
    }
}

/// `None` if the words are no longer where they were.
fn linking(text: &str, found: &UnlinkedMention, link: &str) -> Option<Change> {
    let line = match found.mention.line {
        0 => 0,
        line => text.match_indices('\n').nth(line - 1)?.0 + 1,
    };
    let range = line + found.column..line + found.column + found.text.len();
    (text.get(range.clone()) == Some(found.text.as_str())).then(|| Change::insert(range, link))
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::link::Mention;

    #[test]
    fn a_link_keeps_the_words_as_they_are() {
        assert_eq!(worded("[[Algebra]]", "Algebra", "Algebra"), "[[Algebra]]");
        assert_eq!(worded("[[Algebra]]", "algebra", "Algebra"), "[[Algebra|algebra]]");
        assert_eq!(worded("[[x/Algebra|Algebra]]", "LA", "Algebra"), "[[x/Algebra|LA]]");
        assert_eq!(worded("[Algebra](Algebra.md)", "LA", "Algebra"), "[Algebra](Algebra.md)");
    }

    #[test]
    fn nothing_is_linked_in_a_note_that_has_changed() {
        let mention = Mention { path: "a.md".into(), line: 1, snippet: String::new() };
        let found = UnlinkedMention { mention, column: 4, text: "algebra".into() };
        let change = linking("one\nthe algebra", &found, "[[A]]").unwrap();
        assert_eq!((change.range, change.text.as_str()), (8..15, "[[A]]"));
        assert!(linking("the algebra", &found, "x").is_none());
        assert!(linking("one\nan algebra", &found, "x").is_none());
    }
}
