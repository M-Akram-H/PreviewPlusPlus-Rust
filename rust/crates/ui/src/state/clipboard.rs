//! Copies of files, and other apps that open them.
//!
//! Swift: FileOperationHelpers.swift, WorkspaceSessionController+FileOps.swift

use super::{App, Draft};
use crate::{api, browser};
use leptos::{prelude::*, task::spawn_local};
use model::{
    address::native,
    citation::{CitedFile, Source},
    file::{FileNode, FileOperation, file_name},
};

impl App {
    /// Makes copies beside the originals. A single one gets its name right away.
    pub fn duplicate_files(self, paths: Vec<String>) {
        let Some(project) = self.project() else { return };
        spawn_local(async move {
            let mut copies = Vec::new();
            for path in paths {
                match project.operate(&FileOperation::Duplicate { path: path.clone() }).await {
                    Ok(result) => copies.extend(result.path),
                    Err(error) => {
                        self.explain(format!("Could Not Duplicate “{}”", file_name(&path)), error.message);
                    }
                }
            }
            self.refresh_tree().await;
            if copies.is_empty() {
                return;
            }
            self.choose_files(copies.clone());
            if let [copy] = copies.as_slice() {
                self.begin(Draft::Rename { path: copy.clone() });
            }
        });
    }

    /// Puts files on the clipboard. File managers can paste them as well.
    pub fn copy_files(self, paths: Vec<String>) {
        self.with_project(async move |project| project.copy_files(&paths).await);
    }

    /// Puts copies of the files on the clipboard into a folder.
    pub fn paste_files(self, folder: String) {
        let Some(project) = self.project() else { return };
        spawn_local(async move {
            match project.paste_files(&folder).await {
                Ok(copies) => {
                    self.refresh_tree().await;
                    self.show_copies(&folder, "Paste", copies);
                }
                Err(error) => self.report(error),
            }
        });
    }

    /// Whether there are files to paste. Known a moment after the menu has opened.
    pub fn has_copied_files(self) -> ReadSignal<bool> {
        let (has_files, found) = signal(false);
        spawn_local(async move {
            let _ = found.try_set(api::has_copied_files().await.unwrap_or(false));
        });
        has_files
    }

    /// A file as quotes name it. What is copied in a group is for the notes of its workspace as well.
    pub fn cited(self, path: &str) -> CitedFile {
        let place = untrack(|| self.home().or_else(|| self.current_workspace()));
        let path = self.path_at_home(path);
        let is_own =
            |own: &str| self.tree.with_untracked(|tree| tree.iter().flat_map(FileNode::files).any(|f| f.path == own));
        CitedFile::new(place.as_ref(), &path, is_own)
    }

    /// The path of a file in the workspace of the open group.
    fn path_at_home(self, path: &str) -> String {
        let (place, home) = untrack(|| (self.current_workspace(), self.home()));
        match (place, home) {
            (Some(place), Some(home)) if place.id != home.id => home.local(&place.absolute(path)),
            _ => path.to_owned(),
        }
    }

    /// What a file from the list becomes when it is dropped into a note. Only a link that names the Pod reaches into it.
    pub fn link_in_note(self, path: &str) -> String {
        let is_in_pod = untrack(|| self.current_workspace()).is_some_and(|place| place.pod_with(path).is_some());
        if is_in_pod { Source::new(&self.cited(path), None).quote("") } else { format!("[[{path}]]") }
    }

    /// Copies quotes from one or more files. `file` is one that has no link, if there is any.
    pub fn copy_quotes(self, file: &CitedFile, quotes: &str) {
        browser::copy_text(quotes);
        self.tell(if file.has_link() {
            "Copied as Markdown"
        } else {
            "Copied without a link. This workspace can’t link to the file."
        });
    }

    pub fn copy_paths(self, paths: &[String], is_relative: bool) {
        let Some(place) = untrack(|| self.current_workspace()) else { return };
        // Seen from a group, files are still part of the workspace.
        let home = untrack(|| self.home()).unwrap_or_else(|| place.clone());
        let write = |path: &String| {
            let absolute = place.absolute(path);
            if is_relative { home.local(&absolute) } else { native(&absolute) }
        };
        browser::copy_text(&paths.iter().map(write).collect::<Vec<_>>().join("\n"));
    }
}
