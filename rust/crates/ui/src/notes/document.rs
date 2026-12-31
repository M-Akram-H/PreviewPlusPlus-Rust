//! The text of a note, and its way to the disk and back.

use super::{envelope::Envelope, json::Json, rich::Rich};
use crate::{
    api::Project,
    browser::{Debounce, on_leave},
    state::{App, Stake},
};
use leptos::{prelude::*, task::spawn_local};
use model::{
    app::ErrorCode,
    document::{DocumentKind, FileVersion},
    file::{SaveText, file_name},
    markdown::{RenderRequest, RenderedNote},
    moving::Luggage,
    session::MarkdownMode,
};
use rtf::Runs;
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use uuid::Uuid;

/// In milliseconds, for short notes and for those that somebody reads.
const RENDER_PAUSE: u64 = 120;
const NOT_RICH: &str = "The file is damaged, or it is not rich text.";

#[derive(Clone, Copy)]
pub struct NoteDocument {
    pub app: App,
    pub pane: Uuid,
    pub kind: DocumentKind,
    pub project: Project,
    pub path: Memo<String>,
    /// The settings can fix it to light or dark, whatever the window is.
    pub is_dark: Memo<bool>,
    /// What the editor shows. Not all files are that and nothing else, see [`Self::source`].
    pub text: RwSignal<String>,
    /// How rich text looks.
    pub rich: Rich,
    /// What the file has besides its text.
    pub envelope: RwSignal<Envelope>,
    /// The file behind indented JSON.
    pub json: Json,
    /// Where the user is writing. `None` while they are not.
    pub cursor: RwSignal<Option<usize>>,
    /// Counts how often the text was replaced from outside the editor.
    pub replaced: RwSignal<u32>,
    /// What was there before that, if it can be undone.
    before: StoredValue<Option<(String, Runs)>>,
    pub status: RwSignal<Status>,
    /// What it takes along from another window.
    pub(super) luggage: StoredValue<Option<Luggage>>,
    /// The path that the app keeps a stuck text for, if it does.
    pub(super) kept_for: StoredValue<Option<String>>,
    pub(super) keep_pause: Debounce,
    pub rendered: RwSignal<RenderedNote>,
    save_pause: Debounce,
    /// Somebody has asked to save, and waits to hear that it is done.
    tells_saved: StoredValue<bool>,
    render_pause: Debounce,
    /// Shared with the task that saves, which may outlive the view.
    outbox: StoredValue<Arc<Mutex<Outbox>>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Loading,
    Saved,
    Unsaved,
    /// The text cannot go where it belongs.
    Stuck(Trouble),
    Unreadable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    /// A sentence for the user.
    pub text: String,
    /// The file on disk is gone, or neither what was loaded nor what is being written.
    pub needs_choice: bool,
    /// Whether the user wrote something that is in no file.
    pub is_written: bool,
}

impl Status {
    /// Whether the user wrote something that is in no file.
    pub fn is_unsaved(&self) -> bool {
        matches!(self, Self::Unsaved | Self::Stuck(Trouble { is_written: true, .. }))
    }
}

#[derive(Default)]
struct Outbox {
    /// The version the next save replaces. `None` until the file has been loaded.
    base: Option<FileVersion>,
    /// The newest text that has not been sent.
    waiting: Option<String>,
    is_working: bool,
}

impl NoteDocument {
    pub fn open(app: App, project: Project, pane: Uuid, kind: DocumentKind, path: Memo<String>) -> Self {
        let document = Self {
            app,
            pane,
            kind,
            project,
            path,
            is_dark: Memo::new(move |_| app.is_document_dark(kind)),
            text: RwSignal::new(String::new()),
            rich: Rich::new(),
            envelope: RwSignal::default(),
            json: Json::new(kind),
            cursor: RwSignal::new(None),
            replaced: RwSignal::new(0),
            before: StoredValue::new(None),
            status: RwSignal::new(Status::Loading),
            luggage: StoredValue::new(app.take_luggage(pane)),
            kept_for: StoredValue::new(None),
            keep_pause: Debounce::saving(500),
            rendered: RwSignal::new(RenderedNote::default()),
            save_pause: Debounce::saving(500),
            tells_saved: StoredValue::new(false),
            render_pause: Debounce::new(RENDER_PAUSE),
            outbox: StoredValue::new(Arc::default()),
        };
        document.load();
        document.keep_rendered();
        document.keep_stuck_words();
        Effect::new(move || {
            let is_changed = app.changed.with(|paths| path.with_untracked(|path| paths.contains(path)));
            if is_changed && document.status.get_untracked() == Status::Saved {
                document.load();
            }
        });
        let save_the_rest = move || {
            if document.status.get_untracked() == Status::Unsaved {
                document.save();
            }
        };
        on_leave(move || {
            save_the_rest();
            document.status.with_untracked(Status::is_unsaved)
        });
        on_cleanup(save_the_rest);
        app.hold_while(move || {
            let name = path.with(|path| file_name(path).to_owned());
            match document.status.get() {
                Status::Stuck(Trouble { text, is_written: true, .. }) => Some((Stake::Decision, text)),
                Status::Unsaved => Some((Stake::Words, format!("“{name}” is not saved yet."))),
                _ => None,
            }
        });
        document
    }

    pub fn mode(self) -> MarkdownMode {
        self.app
            .pane(self.pane)
            .filter(|_| self.kind == DocumentKind::Markdown)
            .map(|pane| pane.view.markdown_mode)
            .unwrap_or_default()
    }

    /// Whether this is the note at `path`, with all its words.
    pub fn is_at(self, path: &str) -> bool {
        self.path.with_untracked(|own| own == path) && self.is_loaded()
    }

    /// Whether the disk does not have the latest words yet.
    pub fn is_unsaved(self) -> bool {
        self.status.with(Status::is_unsaved)
    }

    /// Whether the text can be changed right now.
    pub fn is_writable(self) -> bool {
        self.mode() == MarkdownMode::Edit
            && !self.app.is_floating()
            && self.rich.lock.with(Option::is_none)
            && !self.json.is_spread()
    }

    /// Takes the text from the disk, unless it is what the editor already has.
    pub fn load(self) {
        self.read(false);
    }

    /// Takes the text from the disk, whatever the editor has.
    pub(super) fn load_anew(self) {
        self.read(true);
    }

    fn read(self, is_forced: bool) {
        let path = self.path.get_untracked();
        spawn_local(async move {
            let is_first = !self.is_loaded();
            let kept = async { if is_first { self.words_of_last_time(&path).await } else { None } };
            let (result, kept) = futures_util::join!(self.project.text(&path), kept);
            let Some(outbox) = self.outbox.try_get_value() else { return };
            match result {
                Ok(file) => {
                    if !is_forced && !is_first && self.status.get_untracked() == Status::Unsaved {
                        // Somebody has gone on writing. Saving that finds out whether it fits to the file.
                        return;
                    }
                    let mut outbox = outbox.lock().unwrap_or_else(PoisonError::into_inner);
                    if outbox.base.replace(file.version.clone()) != Some(file.version) || is_forced {
                        if !self.exchange(file.text) {
                            outbox.base = None;
                            return self.status.set(Status::Unreadable(NOT_RICH.to_owned()));
                        }
                        outbox.waiting = None;
                    }
                    self.status.set(Status::Saved);
                    kept.into_iter().for_each(|words| self.bring_back(words, true));
                }
                Err(error) if error.code == ErrorCode::NotFound && kept.is_some() => {
                    kept.into_iter().for_each(|words| self.bring_back(words, false));
                }
                // What was read before is still there.
                Err(error) if error.code == ErrorCode::NotFound && self.is_loaded() => {
                    let text = "The original file was moved or deleted.".to_owned();
                    let is_written = self.status.with_untracked(Status::is_unsaved);
                    self.status.set(Status::Stuck(Trouble { text, needs_choice: true, is_written }));
                }
                Err(error) => self.status.set(Status::Unreadable(error.message)),
            }
        });
    }

    /// Shows another content of the file. What was there can come back with undo. Returns whether it can be read.
    fn exchange(self, file: String) -> bool {
        let before = (self.written(), self.rich.runs.get_untracked());
        let Some(text) = self.take_in(file) else { return false };
        self.before.set_value(Some(before));
        self.text.set(text);
        self.replaced.update(|count| *count += 1);
        true
    }

    /// What there is to see of a file.
    pub(super) fn take_in(self, file: String) -> Option<String> {
        if self.kind == DocumentKind::Rtf {
            return self.rich.read(&file).ok();
        }
        let (text, envelope) = Envelope::open(file);
        self.envelope.set(envelope);
        Some(if self.kind == DocumentKind::Json { self.json.read(text) } else { text })
    }

    /// What belongs into the file. `None` if the view is gone.
    fn try_source(self) -> Option<String> {
        if self.kind == DocumentKind::Rtf {
            return self.text.try_with_untracked(|text| self.rich.source(text));
        }
        let shown = if self.kind == DocumentKind::Json { self.json.raw } else { self.text };
        Some(self.envelope.try_get_untracked()?.close(shown.try_get_untracked()?))
    }

    pub(super) fn source(self) -> String {
        self.try_source().unwrap_or_default()
    }

    /// What can be edited. Of JSON that is the file, however it is shown.
    pub fn written(self) -> String {
        if self.kind == DocumentKind::Json { self.json.raw.get_untracked() } else { self.text.get_untracked() }
    }

    /// The same before the file was read again.
    pub fn take_before(self) -> Option<(String, Runs)> {
        self.before.try_update_value(Option::take).flatten()
    }

    /// Called with every keystroke.
    pub fn typed(self, text: String) {
        if self.kind == DocumentKind::Json {
            self.json.raw.set(text.clone());
        }
        self.text.set(text);
        self.changed();
    }

    /// There is something to save.
    pub(super) fn changed(self) {
        match self.status.get_untracked() {
            Status::Stuck(trouble) if trouble.needs_choice => {
                self.status.set(Status::Stuck(Trouble { is_written: true, ..trouble }));
            }
            _ => {
                self.status.set(Status::Unsaved);
                self.save_pause.run(move || self.save());
            }
        }
    }

    fn is_loaded(self) -> bool {
        let outbox = self.outbox.try_get_value();
        outbox.is_some_and(|outbox| outbox.lock().unwrap_or_else(PoisonError::into_inner).base.is_some())
    }

    /// The disk has this text now. More may have been typed in the meantime.
    pub(super) fn now_saved(self, version: FileVersion, text: &str) {
        let Some(outbox) = self.outbox.try_get_value() else { return };
        outbox.lock().unwrap_or_else(PoisonError::into_inner).base = Some(version);
        if self.source() == text {
            self.status.set(Status::Saved);
        } else {
            self.status.set(Status::Unsaved);
            self.save();
        }
    }

    /// Hands the current text to the task that saves, starting it if needed.
    pub fn save(self) {
        let outbox = self.outbox.get_value();
        let mut waiting = outbox.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.waiting = Some(self.source());
        if !waiting.is_working {
            waiting.is_working = true;
            drop(waiting);
            spawn_local(self.work(outbox, self.path.get_untracked()));
        }
    }

    /// "Save" also answers when there is nothing left to do
    /// (Swift: saveActiveDocument in WorkspaceSessionController+DocumentSaving.swift).
    pub fn save_and_tell(self) {
        if self.status.get_untracked() == Status::Saved {
            return self.app.tell("Saved");
        }
        self.tells_saved.set_value(true);
        self.save();
    }

    async fn work(self, outbox: Arc<Mutex<Outbox>>, path: String) {
        let _hold = self.app.hold(Stake::Words, format!("“{}” is still being saved.", file_name(&path)));
        let next = || {
            let mut outbox = outbox.lock().unwrap_or_else(PoisonError::into_inner);
            let job = outbox.base.clone().zip(outbox.waiting.take());
            outbox.is_working = job.is_some();
            job
        };
        while let Some((base, text)) = next() {
            match self.project.save_text(&path, &SaveText { text: text.clone(), base: Some(base) }).await {
                Ok(saved) => {
                    // More may have been typed while this was on its way.
                    let is_newest = self.try_source() == Some(text);
                    if saved.text.is_some() && !is_newest {
                        // The app has changed links that these words do not know yet. The next save still says which
                        // version they were made for, so it changes them there as well.
                        continue;
                    }
                    outbox.lock().unwrap_or_else(PoisonError::into_inner).base = Some(saved.version);
                    if is_newest {
                        saved.text.map(|text| self.exchange(text));
                        self.status.set(Status::Saved);
                        if self.tells_saved.try_update_value(std::mem::take) == Some(true) {
                            self.app.tell("Saved");
                        }
                    }
                }
                Err(error) => {
                    self.tells_saved.try_set_value(false);
                    outbox.lock().unwrap_or_else(PoisonError::into_inner).is_working = false;
                    // The view may be gone by now.
                    if self.status.try_get_untracked().is_some() {
                        self.not_saved(error);
                    } else {
                        // Then the words wait for the next time that somebody opens the note.
                        let _ = self.project.keep_words(&path, self.app.window, &text).await;
                        self.app.report(error);
                    }
                    return;
                }
            }
        }
    }

    fn keep_rendered(self) {
        if self.kind != DocumentKind::Markdown {
            return;
        }
        Effect::new(move || {
            self.path.track();
            let length = self.text.with(String::len);
            // Links may lead somewhere now, or no longer.
            self.app.tree.track();
            // So may line breaks and HTML mean something else.
            self.app.settings_saved.track();
            let is_awaited = untrack(|| self.mode()) == MarkdownMode::Read
                || self.rendered.with_untracked(|note| note.html.is_empty());
            self.render_pause.run_after(pause_for(length, is_awaited), move || self.render());
        });
        Effect::new(move || {
            // The page shows the words of other notes as well.
            let is_shown = |path: &String| {
                self.rendered.with_untracked(|note| {
                    let is_it = note.links.iter().any(|link| link.path.as_ref() == Some(path));
                    is_it && note.html.contains("class=\"note-embed\"")
                })
            };
            if self.app.changed.with(|paths| paths.iter().any(is_shown)) {
                self.render_pause.run_after(Duration::from_millis(RENDER_PAUSE), move || self.render());
            }
        });
        Effect::new(move || {
            if self.mode() == MarkdownMode::Read && self.render_pause.is_waiting() {
                self.render_pause.run_after(Duration::ZERO, move || self.render());
            }
        });
    }

    fn render(self) {
        let request =
            RenderRequest { path: self.path.get_untracked(), text: self.text.get_untracked(), is_block: false };
        spawn_local(async move {
            let result = self.project.render(&request).await;
            if self.text.try_with_untracked(|text| *text == request.text) != Some(true) {
                return;
            }
            match result {
                Ok(rendered) => self.rendered.set(rendered),
                Err(error) => self.app.report(error),
            }
        });
    }
}

/// How long to wait for the next key before the page of a note is made. Nobody sees that page while they write, only
/// the list of headings needs it. Making a whole book of it with every key would take the time from the keys.
fn pause_for(length: usize, is_awaited: bool) -> Duration {
    let written = (length as u64 / 200).clamp(RENDER_PAUSE, 1_000);
    Duration::from_millis(if is_awaited { RENDER_PAUSE } else { written })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_long_notes_wait_for_a_pause_in_writing() {
        let milliseconds = |length, is_awaited| pause_for(length, is_awaited).as_millis();
        assert_eq!(milliseconds(5_000, false), 120);
        assert_eq!(milliseconds(190_000, false), 950);
        assert_eq!(milliseconds(90_000_000, false), 1_000);
        assert_eq!(milliseconds(190_000, true), 120, "who reads doesn't wait");
    }
}
