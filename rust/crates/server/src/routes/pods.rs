//! Adding Pods to a workspace, giving them another folder, and removing them.
//!
//! Swift: WorkspaceSessionController+Pods.swift

use super::{Shared, blocking};
use crate::{
    App,
    error::{AppError, Result},
};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use library::path_text;
use links::same_name;
use model::{
    app::ErrorCode,
    event::ServerEvent,
    file::below,
    pod::{NewPod, Pod, overlap, pod_name},
    workspace::Workspace,
};
use serde::Deserialize;
use std::path::Path as FilePath;
use uuid::Uuid;

/// Adds a Pod, or points one at its folder's new place. Before the user has said that they trust the folder, it only
/// tells what that would lead to.
pub async fn add(State(app): Shared, Path(id): Path<Uuid>, Json(new): Json<NewPod>) -> Result<Json<Pod>> {
    blocking(move || {
        let mut workspace = app.known(id)?;
        if !workspace.takes_pods() {
            return Err(AppError::new(ErrorCode::Invalid, "Only a workspace with a folder can have Pods."));
        }
        let folder = path_text(app.allowed_folder(FilePath::new(&new.folder))?.root());
        if let Some(problem) = problem(&workspace, &folder, new.replaces.as_deref()) {
            return Err(AppError::new(ErrorCode::Invalid, problem));
        }
        let pod = match &new.replaces {
            Some(name) => {
                let pod = workspace.pods.iter_mut().find(|pod| pod.name == *name).ok_or_else(gone)?;
                pod.folder = folder;
                pod.clone()
            }
            None => {
                let items = names_in(&workspace.root);
                let known = || workspace.pods.iter().map(|pod| &pod.name).chain(&items);
                let name = pod_name(&folder, |name| known().any(|other| same_name(other, name)));
                workspace.pods.push(Pod { name, folder });
                workspace.pods[workspace.pods.len() - 1].clone()
            }
        };
        if new.is_trusted {
            keep(&app, &workspace)?;
        }
        Ok(Json(pod))
    })
    .await
}

#[derive(Deserialize)]
pub struct Named {
    name: String,
}

/// Forgets a Pod. Its files stay where they are.
pub async fn remove(State(app): Shared, Path(id): Path<Uuid>, Query(pod): Query<Named>) -> Result<()> {
    blocking(move || {
        let mut workspace = app.known(id)?;
        workspace.pods.retain(|other| other.name != pod.name);
        keep(&app, &workspace)
    })
    .await
}

fn keep(app: &App, workspace: &Workspace) -> Result<()> {
    app.store.save_workspace(workspace)?;
    // Files in a Pod follow its rules in every window.
    app.projects.close_all();
    app.announce(ServerEvent::WorkspacesChanged);
    Ok(())
}

/// A file is either in the workspace or in one Pod, so that it is never listed or found twice.
fn problem(workspace: &Workspace, folder: &str, replaced: Option<&str>) -> Option<String> {
    if below(folder, &workspace.root).is_some() {
        return Some("This folder is already in the workspace.".to_owned());
    }
    if overlap(folder, &workspace.root) {
        return Some("This folder contains the workspace. Choose a folder outside it.".to_owned());
    }
    let mut others = workspace.pods.iter().filter(|pod| Some(pod.name.as_str()) != replaced);
    others.find(|pod| overlap(folder, &pod.folder)).map(|pod| format!("This folder overlaps the Pod “{}”.", pod.name))
}

fn gone() -> AppError {
    AppError::new(ErrorCode::NotFound, "That Pod no longer exists.")
}

/// Everything at the top of a folder.
fn names_in(folder: &str) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter_map(|entry| entry.file_name().into_string().ok()).collect()
}
