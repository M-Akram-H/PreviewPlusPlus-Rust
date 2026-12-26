//! "Import Files…" and "Import Folder…": copies from anywhere on the computer, put into the workspace.
//!
//! In a browser the files come from the user's computer, and a folder as a whole cannot.

use super::{App, Stake};
use crate::{api, browser};
use leptos::{prelude::*, task::spawn_local};
use model::{document::DocumentKind, file::Pasted};

impl App {
    /// Whether there is a folder to put them into.
    pub fn can_import(self) -> bool {
        self.home().is_some_and(|home| home.has_folder())
    }

    pub fn import_files(self, folder: String) {
        if !untrack(|| self.is_desktop()) {
            let into = folder.clone();
            // An empty list of endings lets the user choose any file.
            return browser::choose_files("", move |files| {
                self.upload(into, files, move |paths| {
                    self.show_copies(&folder, "Import", Pasted { paths, ..Default::default() });
                });
            });
        }
        spawn_local(async move {
            match api::pick_files("Import files", None).await {
                Ok(files) => self.import(files, folder).await,
                Err(error) => self.report(error),
            }
        });
    }

    pub fn import_folder(self, folder: String) {
        spawn_local(async move {
            match api::pick_folder("Import a folder", None).await {
                Ok(chosen) => self.import(chosen.into_iter().collect(), folder).await,
                Err(error) => self.report(error),
            }
        });
    }

    pub(super) async fn import(self, sources: Vec<String>, folder: String) {
        let Some(project) = untrack(|| self.project()).filter(|_| !sources.is_empty()) else { return };
        // Large ones take a while.
        let _hold = self.hold(Stake::Work, "Files are still being copied.");
        let copying = self.show("Copying into the workspace…".into(), false);
        let copies = project.import(&sources, &folder).await;
        self.dismiss(copying);
        self.refresh_tree().await;
        match copies {
            Ok(copies) => self.show_copies(&folder, "Import", copies),
            Err(error) => self.report(error),
        }
    }

    /// Selects copies that have arrived in a folder, and says which ones did not. `what` was done with them.
    pub(super) fn show_copies(self, folder: &str, what: &str, copies: Pasted) {
        for (name, reason) in copies.failures {
            self.explain(format!("Could Not {what} “{name}”"), reason);
        }
        if copies.paths.is_empty() {
            return;
        }
        self.show_folder(folder);
        // The list of a group only has what was put on it.
        if let Some(group) = untrack(|| self.current_group()) {
            let documents = copies.paths.iter().filter(|path| DocumentKind::detect(path).is_some());
            documents.for_each(|path| self.put_on_list(group.id, path.clone()));
        }
        self.choose_files(copies.paths);
    }
}
