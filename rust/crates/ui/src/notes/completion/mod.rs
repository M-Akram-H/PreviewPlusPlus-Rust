//! The list of suggestions next to the cursor.
//!
//! `suggest`, `names` and `places` decide what is offered, `sources` asks the server for it, and `list` shows it.

mod list;
mod names;
mod places;
mod sources;
mod suggest;

pub use list::CompletionList;

use super::{
    editor::Editor,
    math::Sizing,
    moment::Moment,
    typing::{Typing, typing},
};
use latex::formula_at;
use leptos::{ev, prelude::*, task::spawn_local};
use model::{
    document::DocumentKind,
    file::{SaveText, file_name},
};
use names::{Link, links, tags};
use places::{Unnamed, headings, paragraphs};
use sources::Known;
use suggest::{Action, Suggestion, blocks, dates, diagrams, formulas, parts_of_diagram, words};

#[derive(Clone, Copy)]
pub struct Completion {
    suggestions: RwSignal<Vec<Suggestion>>,
    /// `None` when Enter and Tab should do what they always do.
    selected: RwSignal<Option<usize>>,
    /// Where the list appears, in window coordinates.
    position: RwSignal<(f64, f64)>,
    known: StoredValue<Known>,
}

impl Completion {
    pub fn new() -> Self {
        Self {
            suggestions: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            position: RwSignal::new((0.0, 0.0)),
            known: StoredValue::default(),
        }
    }

    /// Stays below the cursor when the text is scrolled.
    pub fn follow(self, editor: Editor) {
        if untrack(|| self.is_open()) {
            self.place(editor);
        }
    }

    fn place(self, editor: Editor) {
        let caret = editor.caret_at(editor.selection().start);
        self.position.set((caret.left, caret.bottom));
    }

    pub fn is_open(self) -> bool {
        self.suggestions.with(|suggestions| !suggestions.is_empty())
    }

    pub fn close(self) {
        self.forget();
        self.hide();
    }

    fn hide(self) {
        if self.suggestions.with_untracked(|suggestions| !suggestions.is_empty()) {
            self.suggestions.set(Vec::new());
        }
    }

    /// A click into an unfinished link goes on with it. Formulas would only be in the way.
    pub fn look_after_click(self, editor: Editor) {
        let cursor = editor.selection().start;
        let is_link = editor
            .document
            .text
            .with_untracked(|text| matches!(typing(text, cursor), Some(Typing::Link { .. } | Typing::Place { .. })));
        if is_link { self.look(editor) } else { self.close() }
    }

    /// Looks at what is being typed and offers to finish it.
    pub fn look(self, editor: Editor) {
        let selection = editor.selection();
        let is_note = editor.document.kind == DocumentKind::Markdown;
        if !is_note || !selection.is_empty() || editor.takes_commands() {
            return self.close();
        }
        let cursor = selection.start;
        // Words can be meant as they are. All others were started to find something.
        let mut selected = Some(0);
        let typing = editor.document.text.with_untracked(|text| typing(text, cursor));
        // `[[ -f x ]]` in a shell script is no link.
        let is_code = match &typing {
            Some(Typing::Link { from, .. } | Typing::Place { from, .. }) => editor.is_in_code(from - 1),
            Some(Typing::Tag { from, .. } | Typing::Block { from, .. }) => editor.is_in_code(from + 1),
            _ => false,
        };
        if typing.is_none() || is_code {
            return self.close();
        }
        let suggestions = editor.document.text.with_untracked(|text| match typing {
            Some(Typing::Link { from, query }) => {
                let (names, link) = (self.names(editor), Link { text, from, cursor });
                editor.document.app.tree.with_untracked(|tree| links(tree, names.as_ref(), &query, link))
            }
            Some(Typing::Place { from, note, query }) => {
                self.places(editor, &note, &query, Link { text, from, cursor })
            }
            Some(Typing::Tag { from, query }) => {
                self.names(editor).map(|names| tags(&names.tags, &query, from..cursor)).unwrap_or_default()
            }
            Some(Typing::Block { from, query }) => {
                let mut found = blocks(&query, from..cursor, false);
                found.extend(dates(&query, from..cursor, Moment::now));
                found.extend(diagrams(&query, from..cursor));
                found.extend(formulas(&query, from..cursor));
                found
            }
            Some(Typing::Formula { from, query }) => {
                let is_among_words = formula_at(text, cursor).is_none() && !query.starts_with('\\');
                let mut found = if is_among_words { blocks(&query, from..cursor, true) } else { Vec::new() };
                if is_among_words {
                    found.extend(dates(&query, from..cursor, Moment::now));
                }
                found.extend(formulas(&query, from..cursor));
                found
            }
            Some(Typing::Word { from, query }) => {
                let (found, is_exact) = words(&query, from..cursor);
                selected = is_exact.then_some(0);
                found
            }
            Some(Typing::Diagram { from, query }) => parts_of_diagram(text, &query, from..cursor),
            None => Vec::new(),
        });
        if suggestions.is_empty() {
            // An answer may still be on its way.
            return self.hide();
        }
        self.place(editor);
        self.selected.set(selected);
        self.suggestions.set(suggestions);
    }

    /// What a link can lead to within a note. Without a name, that is the note itself.
    fn places(self, editor: Editor, name: &str, query: &str, link: Link) -> Vec<Suggestion> {
        let other = if name.is_empty() { None } else { self.note(editor, name) };
        let path = other.as_ref().map(|note| note.path.as_str());
        if path.is_none() && !name.is_empty() {
            return Vec::new();
        }
        let content = other.as_ref().map_or(link.text, |note| note.file.text.as_str());
        if let Some(query) = query.strip_prefix('^') {
            return paragraphs(content, path, name, query, link);
        }
        match &other {
            Some(note) => headings(&note.headings, name, query, link),
            None => editor.document.rendered.with_untracked(|note| headings(&note.headings, name, query, link)),
        }
    }

    /// Whether the key was meant for the list.
    pub fn key(self, editor: Editor, event: &ev::KeyboardEvent) -> bool {
        let count = self.suggestions.with_untracked(Vec::len);
        if count == 0 {
            return false;
        }
        match (event.key().as_str(), self.selected.get_untracked()) {
            ("ArrowDown", selected) => self.selected.set(Some(selected.map_or(0, |index| (index + 1) % count))),
            ("ArrowUp", selected) => self.selected.set(Some((selected.unwrap_or(0) + count - 1) % count)),
            ("Enter" | "Tab", Some(index)) => self.choose(editor, index),
            ("Enter" | "Tab", None) => {
                self.close();
                return false;
            }
            ("Escape", _) => {
                event.stop_propagation();
                self.close();
            }
            _ => return false,
        }
        true
    }

    fn choose(self, editor: Editor, index: usize) {
        let chosen = self.suggestions.with_untracked(|suggestions| suggestions.get(index).cloned());
        let (x, y) = self.position.get_untracked();
        self.close();
        match chosen.map(|chosen| chosen.action) {
            Some(Action::Change(change)) => editor.apply(change),
            Some(Action::Name { change, paragraph }) => {
                editor.apply(change);
                give_name(editor, paragraph);
            }
            Some(Action::Formula { template, query }) => editor.insert_formula(&template, Some(query)),
            Some(Action::Table { environment, query }) => {
                editor.math.sizing.set(Some(Sizing { environment, query: Some(query), position: (x, y + 4.0) }));
            }
            Some(Action::Diagram { item, query }) => editor.insert_diagram(item, Some(query)),
            None => {}
        }
        // Applying it was a keystroke like any other and may have opened the list again.
        self.close();
    }
}

/// Writes the name of a paragraph into the note that it is in.
///
/// Swift: nameBlock in WorkspaceSessionController+LinkedNotes.swift
fn give_name(editor: Editor, paragraph: Unnamed) {
    let (app, project) = (editor.document.app, editor.document.project);
    let fail = move |path: &str| {
        let name = file_name(path);
        app.fail(format!("Could not mark the paragraph in “{name}”, so this link leads nowhere yet."));
    };
    if let Some(open) = app.note_at(&paragraph.path) {
        if !open.change_here(|text| paragraph.naming(text)) {
            fail(&paragraph.path);
        }
        return;
    }
    spawn_local(async move {
        let name = async || {
            let file = project.text(&paragraph.path).await.ok()?;
            // The note may have changed since the list was shown.
            let change = paragraph.naming(&file.text)?;
            let mut text = file.text;
            text.replace_range(change.range, &change.text);
            project.save_text(&paragraph.path, &SaveText { text, base: Some(file.version) }).await.ok()
        };
        if name().await.is_none() {
            fail(&paragraph.path);
        }
    });
}
