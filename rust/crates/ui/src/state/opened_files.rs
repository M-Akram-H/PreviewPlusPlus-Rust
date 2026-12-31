//! What was opened last in any window, for the menu "Open Recent"
//! (Swift: AppCoordinator.recentDocuments, openRecentDocument in WorkspaceSessionController+Documents.swift).

use super::App;
use crate::{api, browser::Debounce};
use leptos::{prelude::*, task::spawn_local};
use model::{file::file_name, recent::OpenedFile};

impl App {
    /// Puts every document on the list that somebody looks at.
    pub(super) fn keep_opened_files(self) {
        let current = Memo::new(move |_| {
            let place = self.current_workspace()?;
            self.session
                .with(|session| session.focused().filter(|pane| pane.is_file()).map(|pane| place.absolute(&pane.path)))
        });
        let pause = Debounce::new(300);
        Effect::new(move || {
            let Some(path) = current.get() else { return };
            pause.run(move || {
                spawn_local(async move {
                    // Losing an entry of the list is not worth a message.
                    let _ = api::note_opened_file(&path).await;
                });
            });
        });
    }

    pub fn open_recent_file(self, file: OpenedFile) {
        if file.is_there {
            return self.open_chosen(vec![file.path]);
        }
        self.tell(format!("“{}” was moved or deleted.", file_name(&file.path)));
        self.forget_opened_files(Some(file.path));
    }

    /// Forgets one of them, or all.
    pub fn forget_opened_files(self, path: Option<String>) {
        spawn_local(async move {
            if let Err(error) = api::forget_opened_files(path.as_deref()).await {
                self.report(error);
            }
        });
    }
}
