//! Today's note, and notes to make others from.
//!
//! Swift: WorkspaceSessionController+NewNotes.swift

use super::App;
use crate::{
    api::Project,
    notes::{Moment, template},
};
use leptos::{prelude::*, task::spawn_local};
use model::{
    app::ErrorCode,
    document::DocumentKind,
    file::{FileNode, FileOperation, file_name, join},
    settings::NoteSettings,
};

impl App {
    /// Whether there is a folder for new notes.
    pub fn keeps_notes(self) -> bool {
        self.home().is_some_and(|home| home.has_folder())
    }

    /// "Open Today’s Daily Note". The first time in a day, it is made from the template in the settings.
    pub fn open_daily_note(self) {
        let place =
            untrack(|| self.project().filter(|_| self.keeps_notes()).map(|project| (project, self.top_folder())));
        let Some((project, top)) = place else { return self.tell("Open a workspace to keep daily notes.") };
        let (settings, now) = (self.settings.with_untracked(|settings| settings.notes.clone()), Moment::now());
        let Some(name) = template::daily_note(&settings, &now) else {
            return self.tell("The daily notes folder has to be inside this workspace.");
        };
        let path = join(&top, &name);
        spawn_local(async move {
            match project.text(&path).await {
                Ok(_) => return self.open(&path),
                Err(error) if error.code != ErrorCode::NotFound => return self.report(error),
                Err(_) => {}
            }
            let text = self.daily_text(project, &top, &settings).await;
            let text = text.map(|text| template::fill(&text, &template::title_of(&name), &now)).unwrap_or_default();
            self.operate(FileOperation::WriteNote { parent: top, name, text }, move |path| {
                path.into_iter().for_each(|path| self.open(&path));
            });
        });
    }

    async fn daily_text(self, project: Project, top: &str, settings: &NoteSettings) -> Option<String> {
        if settings.daily_template.trim().is_empty() {
            return None;
        }
        let file = match template::daily_template(settings) {
            Some(path) => project.text(&join(top, &path)).await.ok(),
            None => None,
        };
        if file.is_none() {
            let (wanted, folder) = (settings.daily_template.trim(), settings.templates_folder.trim());
            self.fail(format!("The template “{wanted}” was not found in “{folder}”."));
        }
        file.map(|file| file.text)
    }

    /// The notes in the templates folder.
    pub fn templates(self) -> Vec<String> {
        let notes = self.tree.with(|tree| {
            let files = tree.iter().flat_map(FileNode::files);
            files.filter(|file| file.kind() == Some(DocumentKind::Markdown)).map(|file| file.path.clone()).collect()
        });
        self.settings.with(|settings| template::templates(notes, &settings.notes.templates_folder))
    }

    /// Puts a template where the cursor is.
    pub fn insert_template(self, path: String) {
        let Some(editor) = untrack(|| self.focused_note()) else { return };
        spawn_local(async move {
            match editor.document.project.text(&path).await {
                Ok(file) => editor.insert_template(&file.text),
                Err(error) => self.fail(format!("Could not read “{}”. {}", file_name(&path), error.message)),
            }
        });
    }
}
