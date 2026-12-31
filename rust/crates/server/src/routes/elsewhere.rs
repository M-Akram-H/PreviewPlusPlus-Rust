//! Files on their way to other apps and back: the clipboard, the file manager, "Open With". And
//! files anywhere on the computer.
//!
//! Swift: FileOperationHelpers.swift

use super::{At, Shared, blocking, in_project, notes::pattern};
use crate::{
    App, documents,
    error::{AppError, Result},
};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use library::{Folder, paste, path_text, places_in, search_places};
use model::{
    app::ErrorCode,
    file::{OtherApp, Pasted},
    quick_open::FoundFile,
    search::{SearchRequest, SearchResults},
};
use serde::Deserialize;
use std::path::PathBuf;
use uuid::Uuid;

fn existing(folder: &Folder, paths: &[String]) -> Result<Vec<PathBuf>> {
    Ok(paths.iter().map(|path| folder.existing(path)).collect::<library::Result<_>>()?)
}

pub async fn reveal(State(app): Shared, Path(id): Path<Uuid>, Json(paths): Json<Vec<String>>) -> Result<()> {
    in_project(app, id, move |app, project| {
        app.config.host.reveal(&existing(&project.folder, &paths)?);
        Ok(())
    })
    .await
}

pub async fn show_info(State(app): Shared, Path(id): Path<Uuid>, Json(paths): Json<Vec<String>>) -> Result<()> {
    in_project(app, id, move |app, project| {
        app.config.host.show_info(&existing(&project.folder, &paths)?);
        Ok(())
    })
    .await
}

pub async fn copy(State(app): Shared, Path(id): Path<Uuid>, Json(paths): Json<Vec<String>>) -> Result<()> {
    in_project(app, id, move |app, project| {
        app.config.host.copy_files(existing(&project.folder, &paths)?);
        Ok(())
    })
    .await
}

/// Whether there are files on the clipboard.
pub async fn has_copied(State(app): Shared) -> Result<Json<bool>> {
    blocking(move || Ok(Json(!app.config.host.copied_files().is_empty()))).await
}

/// Puts copies of the files on the clipboard into a folder.
pub async fn paste_into(State(app): Shared, Path(id): Path<Uuid>, Query(folder): Query<At>) -> Result<Json<Pasted>> {
    in_project(app, id, move |app, project| {
        let copies = copy_in(&project.folder, app.config.host.copied_files(), &folder.path);
        project.touch();
        Ok(Json(copies))
    })
    .await
}

/// Puts copies of files and folders from anywhere on the computer into a folder. The user has just chosen
/// them in a dialog of the system, or dragged them out of a Pod.
pub async fn import(
    State(app): Shared,
    Path(id): Path<Uuid>,
    Query(folder): Query<At>,
    Json(sources): Json<Vec<PathBuf>>,
) -> Result<Json<Pasted>> {
    in_project(app, id, move |app, project| {
        let is_here = |source: &PathBuf| project.folder.existing(&path_text(source)).is_ok();
        if !app.config.host.is_available() && !sources.iter().all(is_here) {
            // Such a server only gives out the files in its own folder.
            return Err(AppError::new(ErrorCode::Forbidden, "Only the desktop app can reach other folders."));
        }
        let copies = copy_in(&project.folder, sources, &folder.path);
        project.touch();
        Ok(Json(copies))
    })
    .await
}

fn copy_in(folder: &Folder, sources: Vec<PathBuf>, destination: &str) -> Pasted {
    let mut copies = Pasted::default();
    for source in sources {
        match paste(folder, &source, destination) {
            Ok(path) => copies.paths.push(path),
            Err(error) => {
                let name = source.file_name().unwrap_or_default().to_string_lossy().into_owned();
                copies.failures.push((name, error.to_string()));
            }
        }
    }
    copies
}

pub async fn apps(State(app): Shared, Path(id): Path<Uuid>, Query(at): Query<At>) -> Result<Json<Vec<OtherApp>>> {
    in_project(app, id, move |app, project| Ok(Json(app.config.host.apps_for(&project.folder.existing(&at.path)?))))
        .await
}

#[derive(Deserialize)]
pub struct With {
    path: String,
    app: String,
}

pub async fn open_with(State(app): Shared, Path(id): Path<Uuid>, Query(with): Query<With>) -> Result<()> {
    in_project(app, id, move |app, project| {
        app.config.host.open_with(&project.folder.existing(&with.path)?, &with.app);
        Ok(())
    })
    .await
}

pub async fn open_terminal(State(app): Shared, Path(id): Path<Uuid>, Query(at): Query<At>) -> Result<()> {
    in_project(app, id, move |app, project| {
        app.config.host.open_terminal(&project.folder.existing(&at.path)?);
        Ok(())
    })
    .await
}

#[derive(Deserialize)]
pub struct Name {
    query: String,
}

/// Finds files by their names, wherever they are.
pub async fn search_computer(State(app): Shared, Query(name): Query<Name>) -> Result<Json<Vec<FoundFile>>> {
    blocking(move || {
        let kinds = app.store.settings()?.search_kinds;
        Ok(Json(search_places(&places(&app), &name.query, &kinds)))
    })
    .await
}

/// One step of a search in all files on this computer.
pub async fn search_words(State(app): Shared, Json(search): Json<SearchRequest>) -> Result<Json<SearchResults>> {
    blocking(move || {
        let Some(pattern) = pattern(&search.query, search.options)? else {
            return Ok(Json(SearchResults::default()));
        };
        let kinds = search
            .kind
            .map_or_else(|| app.store.settings().map(|settings| settings.search_kinds), |kind| Ok(vec![kind]))?;
        Ok(Json(documents::search_computer(&app.documents, &places(&app), &kinds, &pattern, &search)))
    })
    .await
}

/// Where a container has its documents, or else where people have theirs.
fn places(app: &App) -> Vec<PathBuf> {
    if let Some(documents) = &app.config.documents {
        return vec![documents.clone()];
    }
    let Some(home) = dirs::home_dir() else { return Vec::new() };
    let first = [dirs::document_dir(), dirs::desktop_dir(), dirs::download_dir()].into_iter().flatten().collect();
    let skipped = [dirs::picture_dir(), dirs::audio_dir(), dirs::video_dir(), dirs::public_dir(), dirs::template_dir()];
    places_in(&home, first, &skipped.into_iter().flatten().collect::<Vec<_>>())
}
