//! What the list has to ask the server: other names, tags, and the text of a linked note.
//!
//! The answers are kept for as long as the same thing is being typed.
//!
//! Swift: suggestionSource in WorkspaceSessionController+LinkedNotes.swift

use super::Completion;
use crate::notes::editor::Editor;
use leptos::{prelude::*, task::spawn_local};
use model::link::{LinkedNote, NoteNames};

#[derive(Clone, Default)]
pub struct Known {
    names: Answer<NoteNames>,
    /// With the name that the link has for it.
    note: (String, Answer<Option<LinkedNote>>),
}

#[derive(Clone, Default)]
enum Answer<T> {
    #[default]
    NotAsked,
    Asked,
    Here(T),
}

impl Completion {
    /// The names of the workspace, if they are here. Otherwise the list looks again when they are.
    pub(super) fn names(self, editor: Editor) -> Option<NoteNames> {
        match self.known.with_value(|known| known.names.clone()) {
            Answer::Here(names) => Some(names),
            Answer::Asked => None,
            Answer::NotAsked => {
                self.known.update_value(|known| known.names = Answer::Asked);
                spawn_local(async move {
                    // Without an answer, the files are still there to choose from.
                    let names = editor.document.project.names().await.unwrap_or_default();
                    let is_awaited = |known: &mut Known| {
                        let is_awaited = matches!(known.names, Answer::Asked);
                        known.names = if is_awaited { Answer::Here(names) } else { std::mem::take(&mut known.names) };
                        is_awaited
                    };
                    if self.known.try_update_value(is_awaited) == Some(true) {
                        self.look(editor);
                    }
                });
                None
            }
        }
    }

    /// The note that a link calls `name`, with the words that it has right now.
    pub(super) fn note(self, editor: Editor, name: &str) -> Option<LinkedNote> {
        let (known, answer) = self.known.with_value(|known| known.note.clone());
        match answer {
            Answer::Here(note) if known == name => return note.map(as_it_is_now(editor)),
            Answer::Asked if known == name => return None,
            _ => {}
        }
        let name = name.to_owned();
        self.known.update_value(|known| known.note = (name.clone(), Answer::Asked));
        spawn_local(async move {
            let from = editor.document.path.get_untracked();
            let note = editor.document.project.linked(&name, &from).await.unwrap_or_default();
            let is_awaited = |known: &mut Known| {
                let is_awaited = known.note.0 == name && matches!(known.note.1, Answer::Asked);
                if is_awaited {
                    known.note.1 = Answer::Here(note);
                }
                is_awaited
            };
            if self.known.try_update_value(is_awaited) == Some(true) {
                self.look(editor);
            }
        });
        None
    }

    pub(super) fn forget(self) {
        self.known.set_value(Known::default());
    }
}

/// The note may be open next to this one, with words that are not saved yet.
fn as_it_is_now(editor: Editor) -> impl Fn(LinkedNote) -> LinkedNote {
    move |mut note| {
        if let Some(open) = editor.document.app.note_at(&note.path) {
            note.file.text = open.document.text.get_untracked();
            note.headings = open.document.rendered.with_untracked(|rendered| rendered.headings.clone());
        }
        note
    }
}
