//! A text that cannot be saved before the user has decided something. Until then the app keeps it, so that a crash
//! cannot take it. Whoever opens the note again finds the words and the same choice.

use super::document::{NoteDocument, Status, Trouble};
use leptos::{prelude::*, task::spawn_local};
use model::file::file_name;

impl NoteDocument {
    /// Keeps the text for as long as it is stuck.
    pub(super) fn keep_stuck_words(self) {
        Effect::new(move || {
            let path = self.path.get();
            match self.status.get() {
                Status::Stuck(Trouble { is_written: true, .. }) => {
                    self.text.track();
                    self.json.raw.track();
                    // The first time there is nothing to wait for.
                    if self.kept_for.with_value(Option::is_none) {
                        self.keep(path);
                    } else {
                        self.keep_pause.run(move || self.keep(path));
                    }
                }
                Status::Saved => self.let_words_go(),
                _ => {}
            }
        });
    }

    fn keep(self, path: String) {
        if self.kept_for.with_value(|known| known.as_ref() != Some(&path)) {
            // The file has another name now.
            self.let_words_go();
            self.kept_for.set_value(Some(path.clone()));
        }
        let (project, window, words) = (self.project, self.app.window, self.source());
        spawn_local(async move {
            // The user knows already that they are not saved.
            let _ = project.keep_words(&path, window, &words).await;
        });
    }

    /// The words are where they belong, or nobody wants them any more.
    pub fn let_words_go(self) {
        self.keep_pause.cancel();
        let Some(path) = self.kept_for.try_update_value(Option::take).flatten() else { return };
        spawn_local(async move {
            // The next time the note would ask once more, which is not worth a message.
            let _ = self.project.let_words_go(&path).await;
        });
    }

    /// What was kept of this note, if there is something.
    pub(super) async fn words_of_last_time(self, path: &str) -> Option<String> {
        if self.app.is_floating() {
            return None;
        }
        // From another window they come with the tab.
        let brought = self.luggage.try_update_value(|luggage| luggage.as_mut()?.words.take()).flatten();
        if brought.is_some() {
            return brought;
        }
        self.project.kept_words(path, self.app.window).await.ok().flatten()
    }

    /// Shows them instead of the file, with a choice between the two. `is_there` says whether there is a file.
    pub(super) fn bring_back(self, words: String, is_there: bool) {
        self.kept_for.set_value(Some(self.path.get_untracked()));
        if is_there && words == self.source() {
            return self.let_words_go();
        }
        let Some(text) = self.take_in(words) else { return };
        self.text.set(text);
        self.replaced.update(|count| *count += 1);
        let name = self.path.with_untracked(|path| file_name(path).to_owned());
        let text = if is_there {
            format!("Your last changes to {name} are not in the file yet.")
        } else {
            "The original file was moved or deleted.".to_owned()
        };
        self.status.set(Status::Stuck(Trouble { text, needs_choice: true, is_written: true }));
    }
}
