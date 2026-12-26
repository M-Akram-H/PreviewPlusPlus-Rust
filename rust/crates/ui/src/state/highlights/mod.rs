//! The highlights and notes of all files (Swift: WorkspaceHighlightsModel and what follows it in
//! WorkspaceSessionController+WorkspaceHighlights.swift).
//!
//! `listed` is the list and what a search leaves of it. `using` opens and copies its entries.

mod listed;
mod using;

pub use listed::{ListedFile, Shown, matching};

use super::App;
use crate::browser::{Debounce, folded};
use leptos::{prelude::*, task::spawn_local};
use model::{document::DocumentKind, highlights::HighlightPart};
use std::{collections::HashSet, sync::Arc, time::Duration};
use uuid::Uuid;

/// It outlives the panel, so that opening that again shows the last list at once.
#[derive(Clone, Copy)]
pub struct Highlights {
    /// Whether the panel lists all files. `None` until it was open.
    is_everywhere: RwSignal<Option<bool>>,
    pub query: RwSignal<String>,
    /// The ids of the chosen entries.
    pub chosen: RwSignal<HashSet<String>>,
    pub files: RwSignal<Vec<Arc<ListedFile>>>,
    /// How many files are locked or cannot be read, and how many would have to be downloaded first.
    pub left_out: RwSignal<(usize, usize)>,
    pub is_reading: RwSignal<bool>,
    /// The workspace that the list is of, with its folder.
    scope: StoredValue<Option<(Uuid, String)>>,
    has_list: StoredValue<bool>,
    /// Which reading is the latest. The others have nothing to say any more.
    reading: StoredValue<u32>,
    pause: Debounce,
    /// Goes up when something was marked, or a PDF or book has changed.
    changes: RwSignal<u32>,
}

impl Highlights {
    pub fn new() -> Self {
        Self {
            is_everywhere: RwSignal::new(None),
            query: RwSignal::default(),
            chosen: RwSignal::default(),
            files: RwSignal::default(),
            left_out: RwSignal::default(),
            is_reading: RwSignal::default(),
            scope: StoredValue::default(),
            has_list: StoredValue::default(),
            reading: StoredValue::default(),
            pause: Debounce::new(150),
            changes: RwSignal::default(),
        }
    }

    pub fn changed(self) {
        self.changes.update(|changes| *changes += 1);
    }

    /// What was found in another workspace must not stay on screen, not even until this one has been read.
    fn start(self, scope: Option<(Uuid, String)>) -> u32 {
        if self.scope.with_value(|known| *known != scope) {
            self.scope.set_value(scope);
            self.has_list.set_value(false);
            self.files.set(Vec::new());
            self.chosen.set(HashSet::new());
            self.left_out.set((0, 0));
        }
        self.reading.update_value(|reading| *reading += 1);
        self.is_reading.set(true);
        self.reading.get_value()
    }

    /// Nobody looks at the list any more.
    fn stop(self) {
        self.pause.cancel();
        self.reading.update_value(|reading| *reading += 1);
        self.is_reading.set(false);
    }

    /// Entries that are out of sight are not chosen any more.
    pub fn choose_only(self, shown: &[Shown]) {
        let is_shown = |id: &String| shown.iter().any(|file| file.entries().any(|entry| entry.id == *id));
        if self.chosen.with_untracked(|chosen| !chosen.iter().all(is_shown)) {
            self.chosen.update(|chosen| chosen.retain(is_shown));
        }
    }

    pub fn toggle(self, id: &str) {
        self.chosen.update(|chosen| {
            if !chosen.remove(id) {
                chosen.insert(id.to_owned());
            }
        });
    }
}

impl App {
    /// Whether "Highlights & Notes" lists all files. It starts with the open one. After that, a new window starts
    /// with the last choice.
    pub fn lists_all_highlights(self) -> bool {
        self.highlights
            .is_everywhere
            .get()
            .unwrap_or_else(|| self.settings.with(|settings| settings.views.all_highlights))
    }

    /// Other windows can choose something else from now on.
    pub fn keep_highlights_choice(self) {
        self.highlights.is_everywhere.set(Some(untrack(|| self.lists_all_highlights())));
    }

    pub fn list_all_highlights(self, all: bool) {
        self.highlights.is_everywhere.set(Some(all));
        if self.settings.with_untracked(|settings| settings.views.all_highlights != all) {
            self.change_settings(|settings| settings.views.all_highlights = all);
        }
    }

    /// Reads the files, and again whenever one of them changes. That ends with the caller.
    pub fn follow_highlights(self) {
        let list = self.highlights;
        let scope = Memo::new(move |_| self.current_workspace().map(|place| (place.id, place.root)));
        Effect::new(move || {
            // Unlike notes, which are saved all the time.
            let is_marked =
                |path: &String| matches!(DocumentKind::detect(path), Some(DocumentKind::Pdf | DocumentKind::Epub));
            if self.changed.with(|paths| paths.iter().any(is_marked)) {
                list.changed();
            }
        });
        Effect::new(move || {
            list.changes.track();
            // Files that come and go, or are put on the list of a group.
            self.tree.track();
            let is_update = list.has_list.get_value() && list.scope.with_value(|known| *known == scope.get());
            let reading = list.start(scope.get());
            // An edit often brings several changes in a row.
            let pause = if is_update { 150 } else { 0 };
            list.pause.run_after(Duration::from_millis(pause), move || spawn_local(self.read_highlights(reading)));
        });
        on_cleanup(move || list.stop());
    }

    async fn read_highlights(self, reading: u32) {
        let list = self.highlights;
        let Some(project) = self.project() else { return list.is_reading.set(false) };
        let place = untrack(|| self.current_workspace());
        let shown = |path: &str| place.as_ref().map_or_else(|| path.to_owned(), |place| place.shown(path));
        let (mut found, mut left_out, mut next) = (Vec::new(), (0, 0), Some(0));
        while let Some(from) = next {
            let part = project.highlights(from).await;
            if list.reading.get_value() != reading {
                return;
            }
            let HighlightPart { files, skipped, not_here, next: rest } = match part {
                Ok(part) => part,
                Err(error) => {
                    list.is_reading.set(false);
                    return self.report(error);
                }
            };
            found.extend(files.into_iter().map(|file| Arc::new(ListedFile::new(shown(&file.path), file, folded))));
            left_out = (left_out.0 + skipped, left_out.1 + not_here);
            next = rest;
            // The list stays until the new one has caught up with it, so that nothing vanishes and comes back.
            if next.is_some() && found.len() > list.files.with_untracked(Vec::len) {
                list.files.set(found.clone());
            }
        }
        list.left_out.set(left_out);
        list.files.set(found);
        list.has_list.set_value(true);
        list.is_reading.set(false);
    }
}
