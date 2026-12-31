//! Changing the files of the workspace.

use super::{App, holds::Stake};
use crate::{api, browser};
use leptos::{prelude::*, task::spawn_local};
use model::{
    document::StatusTag,
    embed::opens_elsewhere,
    file::{FileEntry, FileNode, FileOperation, below, file_name},
};

impl App {
    /// Where new files of this window go: "" is the folder of the open workspace. A group uses
    /// that of its workspace.
    pub fn top_folder(self) -> String {
        self.current_group().and_then(|_| self.home()).map(|home| home.root).unwrap_or_default()
    }

    pub async fn refresh_tree(self) {
        let Some(project) = self.project().filter(|_| !self.is_floating()) else { return };
        match project.tree().await {
            Ok(tree) if self.project() == Some(project) => {
                if self.tree.with_untracked(|known| *known != tree) {
                    self.tree.set(tree);
                }
            }
            Ok(_) => {}
            Err(error) => self.report(error),
        }
    }

    /// Runs an operation, then `done` with the path the file has now.
    pub fn operate(self, operation: FileOperation, done: impl FnOnce(Option<String>) + 'static) {
        let Some(project) = self.project() else { return };
        spawn_local(async move {
            let renamed = match &operation {
                FileOperation::Rename { path, .. } | FileOperation::Move { path, .. } => Some(path.clone()),
                _ => None,
            };
            let links = match renamed {
                Some(_) => Some(self.begin_relinking().await),
                None => None,
            };
            match project.operate(&operation).await {
                Ok(result) => {
                    if let Some(path) = renamed {
                        self.follow_file(&path, result.path.as_deref().unwrap_or(&path));
                    }
                    links.into_iter().for_each(|links| links.done(result.links.clone()));
                    self.refresh_tree().await;
                    done(result.path);
                }
                Err(error) => self.report(error),
            }
        });
    }

    /// Tabs and the chosen files stay with a file that has another name now.
    fn follow_file(self, from: &str, to: &str) {
        self.session.update(|session| session.renamed(from, to));
        self.chosen_renamed(from, to);
    }

    /// Shows files in the system's file manager.
    pub fn reveal(self, paths: Vec<String>) {
        self.with_project(async move |project| project.reveal(&paths).await);
    }

    /// Opens a file that the app has no view for: documents, sound and video in the app that belongs to them. All others
    /// are only shown in the file manager, because a link in a note from someone else must never start a program.
    ///
    /// Swift: openOutsidePreview in WorkspaceSessionController+LinkedNotes.swift
    pub fn open_elsewhere(self, path: &str) {
        let Some(project) = self.project() else { return };
        if !untrack(|| self.is_desktop()) {
            return browser::download(&project.download_url(path));
        }
        let path = path.to_owned();
        self.with_project(async move |project| {
            let apps = if opens_elsewhere(&path) { project.apps(&path).await? } else { Vec::new() };
            if let Some(app) = apps.first() {
                return project.open_with(&path, &app.id).await;
            }
            project.reveal(std::slice::from_ref(&path)).await?;
            self.tell(format!("Showing “{}” in the file manager.", file_name(&path)));
            Ok(())
        });
    }

    pub fn show_info(self, paths: Vec<String>) {
        self.with_project(async move |project| project.show_info(&paths).await);
    }

    pub fn open_with_app(self, path: String, app: String) {
        self.with_project(async move |project| project.open_with(&path, &app).await);
    }

    /// Opens a folder in the user's terminal.
    pub fn open_system_terminal(self, folder: String) {
        self.with_project(async move |project| project.open_terminal(&folder).await);
    }

    /// Asks the server for something without a result.
    pub(super) fn with_project(self, ask: impl AsyncFnOnce(api::Project) -> api::Result<()> + 'static) {
        let Some(project) = self.project() else { return };
        spawn_local(async move {
            if let Err(error) = ask(project).await {
                self.report(error);
            }
        });
    }

    /// Shows a file in the file manager, wherever it is.
    pub fn reveal_anywhere(self, path: String) {
        spawn_local(async move {
            if let Err(error) = api::reveal(&path).await {
                self.report(error);
            }
        });
    }

    /// The tag of a file, as the tree knows it.
    pub fn tag_of(self, path: &str) -> Option<StatusTag> {
        fn find(nodes: &[FileNode], path: &str) -> Option<StatusTag> {
            nodes.iter().find_map(|node| match &node.entry {
                FileEntry::Folder { children } => below(path, &node.path).and_then(|_| find(children, path)),
                _ => (node.path == path).then(|| node.tag())?,
            })
        }
        self.tree.with(|tree| find(tree, path))
    }

    pub fn set_tag(self, path: String, tag: Option<StatusTag>) {
        let Some(project) = self.project() else { return };
        spawn_local(async move {
            let links = self.begin_relinking().await;
            match project.set_tag(&path, tag).await {
                Ok(result) => {
                    self.follow_file(&path, result.path.as_deref().unwrap_or(&path));
                    links.done(result.links);
                    self.refresh_tree().await;
                }
                Err(error) => self.report(error),
            }
        });
    }

    /// Copies files from the user's computer into the workspace, then runs `done` with their paths.
    pub fn upload(self, folder: String, files: Vec<web_sys::File>, done: impl FnOnce(Vec<String>) + 'static) {
        let Some(project) = self.project() else { return };
        let hold = self.hold(Stake::Work, "Files are still being copied.");
        spawn_local(async move {
            let _hold = hold;
            let mut paths = Vec::new();
            for file in files {
                match project.upload(&folder, &file.name(), &file).await {
                    Ok(result) => paths.extend(result.path),
                    Err(error) => self.report(error),
                }
            }
            self.refresh_tree().await;
            done(paths);
        });
    }
}
