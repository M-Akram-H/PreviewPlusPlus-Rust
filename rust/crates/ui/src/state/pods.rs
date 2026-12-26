//! Pods: folders from elsewhere that the workspace can search and link into.
//!
//! Swift: WorkspaceSessionController+Pods.swift

use super::{App, Question, Side};
use crate::{api, steering::show_chosen_file};
use leptos::{prelude::*, task::spawn_local};
use model::{
    file::{below, file_name},
    pod::{NewPod, Pod},
    session::SidebarPanel,
};
use uuid::Uuid;

impl App {
    /// Whether this window shows a workspace that can have Pods.
    pub fn can_add_pod(self) -> bool {
        self.current_workspace().is_some_and(|place| place.takes_pods())
    }

    /// The Pod of this workspace whose folder this is.
    pub fn pod_at(self, folder: &str) -> Option<Pod> {
        untrack(|| self.current_workspace())?.pod_at(folder).cloned()
    }

    /// The Pod that a file is in, also if it is one of another workspace.
    pub fn pod_with(self, path: &str) -> Option<Pod> {
        let here = self.workspace.get_untracked();
        self.workspaces.with_untracked(|all| {
            let own = all.iter().filter(|place| Some(place.id) == here);
            own.chain(all).find_map(|place| place.pod_with(path)).cloned()
        })
    }

    /// Without the folders of Pods. They belong to the user, so nothing here renames, moves or deletes them.
    pub fn without_pods(self, paths: Vec<String>) -> Vec<String> {
        let place = untrack(|| self.current_workspace());
        paths.into_iter().filter(|path| place.as_ref().is_none_or(|place| place.pod_at(path).is_none())).collect()
    }

    /// Whether files must not be put into this folder, because it is part of a Pod. The user is told.
    pub fn is_closed_to_files(self, folder: &str) -> bool {
        let pod = untrack(|| self.current_workspace())
            .and_then(|place| place.pods.into_iter().find(|pod| below(folder, &pod.folder).is_some()));
        if let Some(pod) = &pod {
            self.tell(format!(
                "Preview++ doesn’t move files into Pods. Use your file manager to add files to “{}”.",
                pod.name
            ));
        }
        pod.is_some()
    }

    /// A file from a Pod that was dropped on a folder of the workspace. Its original stays where it is.
    pub fn copy_out_of_pod(self, path: String, folder: String) {
        spawn_local(self.import(vec![path], folder));
    }

    /// Asks for a folder, then for trust in it. `replaces` is the Pod that gets it in place of its own.
    pub fn choose_pod_folder(self, replaces: Option<String>) {
        let Some(place) = untrack(|| self.current_workspace()) else { return };
        let title = match &replaces {
            Some(name) => format!("Choose the folder for the Pod “{name}”"),
            None => format!("Choose a folder outside “{}” to add as a Pod", place.name),
        };
        self.choose_folder(&title, move |folder| {
            let new = NewPod { folder, replaces: replaces.clone(), is_trusted: false };
            let name = place.name.clone();
            spawn_local(async move { self.ask_for_trust(place.id, &name, new).await });
        });
    }

    async fn ask_for_trust(self, workspace: Uuid, name: &str, new: NewPod) {
        // The server knows whether the folder will do.
        let folder = match api::add_pod(workspace, &new).await {
            Ok(pod) => pod.folder,
            Err(error) => {
                return self.explain(format!("Could Not Use “{}”", file_name(&new.folder)), error.message);
            }
        };
        let action = if new.replaces.is_some() { "Change Folder" } else { "Add Pod" };
        let question = Question::new("Make sure you trust the content in this folder", action, move || {
            let new = NewPod { is_trusted: true, ..new.clone() };
            spawn_local(async move { self.keep_pod(workspace, new).await });
        });
        let folder = model::address::native(&folder);
        self.ask(question.text(format!(
            "{folder}\n\n“{name}” will be able to search this folder, open its files, and link to them."
        )));
    }

    async fn keep_pod(self, workspace: Uuid, new: NewPod) {
        match api::add_pod(workspace, &new).await {
            Ok(pod) => {
                let said = match new.replaces {
                    Some(name) => format!("Changed the folder for “{name}”"),
                    None => format!("Added the Pod “{}”", pod.name),
                };
                self.refresh_workspaces().await;
                self.reveal_pod(workspace, pod).await;
                self.tell(said);
            }
            Err(error) => self.report(error),
        }
    }

    pub fn remove_pod(self, name: String) {
        let Some(place) = untrack(|| self.current_workspace()) else { return };
        spawn_local(async move {
            if let Err(error) = api::remove_pod(place.id, &name).await {
                return self.report(error);
            }
            if let Some(pod) = place.pods.iter().find(|pod| pod.name == name) {
                self.chosen_removed(&pod.folder);
            }
            self.refresh_workspaces().await;
            self.refresh_tree().await;
            self.tell(format!("Removed the Pod “{name}”. Its files were not deleted."));
        });
    }

    /// Shows a Pod in the list of its workspace, opened.
    pub async fn reveal_pod(self, workspace: Uuid, pod: Pod) {
        self.enter(workspace).await;
        if self.workspace.get_untracked() != Some(workspace) {
            return;
        }
        self.refresh_tree().await;
        self.open_island(Side::Left, true);
        self.session.update(|session| {
            session.sidebar.panel = SidebarPanel::Files;
            // It may have no file with the tag that was chosen.
            session.sidebar.tag_filter = None;
            session.sidebar.set_folders(std::slice::from_ref(&pod.folder), true);
        });
        self.choose_files(vec![pod.folder]);
        show_chosen_file();
    }
}
