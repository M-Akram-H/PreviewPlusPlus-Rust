//! Saves turned and cropped pictures (Swift: WorkspaceSessionController+ImageEditing.swift).

use super::PictureDocument;
use crate::{api::Result, browser};
use leptos::{prelude::*, task::spawn_local};
use model::{
    file::file_name,
    picture::{Crop, PictureEdit, PictureSaved, PictureState},
    session::Zoom,
};

const TURN: &str = "Rotate Image";
const CROP: &str = "Crop Image";

/// A change to the file, and how the view was turned before and after it.
#[derive(Clone, Copy)]
struct Step {
    name: &'static str,
    before: u8,
    after: u8,
}

/// What can be undone and redone. The file's contents are kept by the server.
#[derive(Clone, Default)]
pub struct Steps {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

impl PictureDocument {
    /// Where the picture comes from. Another version has another address, which makes the browser ask for it.
    pub(super) fn address(self, version: usize) -> String {
        self.path.with(|path| format!("{}&v={version}", self.project.file_url(path)))
    }

    /// Finds out which version of the file this is, and shows it if that is a new one.
    pub(super) fn refresh(self) {
        let path = self.path.get_untracked();
        spawn_local(async move {
            let state = self.project.picture_state(&path).await.ok();
            let known = self.state.try_get_untracked().flatten().map(|state| state.version);
            if known.is_none() || known != state.as_ref().map(|state| state.version.clone()) {
                self.version.try_update(|version| *version += usize::from(known.is_some() || state.is_none()));
            }
            self.state.try_set(state);
        });
    }

    /// Drawings consist of commands instead of pixels.
    pub fn can_change(self) -> bool {
        self.state.with(Option::is_some) && !self.path.with(|path| path.to_lowercase().ends_with(".svg"))
    }

    /// Whether the picture is shown turned from how its file has it.
    pub fn is_turned(self) -> bool {
        self.turns.get() != 0
    }

    pub fn switch_cropping(self) {
        self.crop.set(Crop::WHOLE);
        self.is_cropping.update(|is_cropping| *is_cropping = !*is_cropping);
        if self.is_cropping.get_untracked() {
            // The whole picture has to be in view to drag across it.
            self.set_zoom(Zoom::FitPage);
        }
    }

    /// Writes the picture as it is shown, turned and cut to a part of it.
    pub fn save(self, crop: Option<Crop>) {
        let Some(PictureState { version: base, .. }) = self.state.get_untracked() else { return };
        if self.is_busy.get_value() {
            return;
        }
        self.is_busy.set_value(true);
        self.is_cropping.set(false);
        let (path, before) = (self.path.get_untracked(), self.turns.get_untracked());
        spawn_local(async move {
            let edit = PictureEdit { base, turns: before, crop };
            match self.project.edit_picture(&path, &edit).await {
                Ok(PictureSaved::InPlace(state)) => {
                    // It may have been turned further meanwhile.
                    let now = self.turns.try_get_untracked().unwrap_or(before);
                    let after = (now + 4 - before) % 4;
                    self.show(state, Some(after)).await;
                    let name = if crop.is_some() { CROP } else { TURN };
                    self.steps.try_update_value(|steps| {
                        steps.redo.clear();
                        steps.undo.push(Step { name, before, after });
                    });
                    self.app.tell(if crop.is_some() { "Cropped. Ctrl+Z brings the rest back." } else { "Saved" });
                }
                Ok(PictureSaved::AsCopy(copy)) => {
                    self.app.open(&copy);
                    self.app.tell(format!("Saved as {}. The original is unchanged.", file_name(&copy)));
                }
                Err(error) => self.fail(&path, &error.message),
            }
            self.is_busy.try_set_value(false);
        });
    }

    pub fn undo(self) {
        self.step(true);
    }

    pub fn redo(self) {
        self.step(false);
    }

    fn step(self, is_undo: bool) {
        let Some(PictureState { version, can_undo, can_redo }) = self.state.get_untracked() else { return };
        if self.is_busy.get_value() || !(if is_undo { can_undo } else { can_redo }) {
            return;
        }
        self.is_busy.set_value(true);
        let path = self.path.get_untracked();
        spawn_local(async move {
            let answer: Result<PictureState> = if is_undo {
                self.project.undo_picture(&path, &version).await
            } else {
                self.project.redo_picture(&path, &version).await
            };
            match answer {
                Ok(state) => {
                    let step = self.steps.try_update_value(|Steps { undo, redo }| {
                        let (from, to) = if is_undo { (undo, redo) } else { (redo, undo) };
                        let step = from.pop();
                        to.extend(step);
                        step
                    });
                    let step = step.flatten();
                    self.show(state, step.map(|step| if is_undo { step.before } else { step.after })).await;
                    let (done, name) =
                        (if is_undo { "Undid" } else { "Redid" }, step.map_or("Change", |step| step.name));
                    self.app.tell(format!("{done} {name}"));
                }
                Err(error) => self.fail(&path, &error.message),
            }
            self.is_busy.try_set_value(false);
        });
    }

    /// Shows the new file only once it is there. The old picture would be seen turned back for a moment otherwise.
    async fn show(self, state: PictureState, turns: Option<u8>) {
        let Some(version) = self.version.try_get_untracked().map(|version| version + 1) else { return };
        let size = browser::picture_size(&untrack(|| self.address(version))).await;
        self.state.try_set(Some(state));
        self.version.try_set(version);
        if let Some(size) = size {
            self.natural.try_set(size);
        }
        if let Some(turns) = turns {
            self.app.update_view(self.pane, |view| view.turns = turns);
        }
    }

    fn fail(self, path: &str, reason: &str) {
        self.app.fail(format!("Could not change {}. {reason}", file_name(path)));
        if self.path.try_get_untracked().is_some() {
            self.refresh();
        }
    }
}
