//! Changes to picture files.

use super::{At, Shared, in_project};
use crate::{documents::Direction, error::Result};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use model::{
    document::FileVersion,
    picture::{PictureEdit, PictureSaved, PictureState},
};
use uuid::Uuid;

pub async fn state(State(app): Shared, Path(id): Path<Uuid>, Query(at): Query<At>) -> Result<Json<PictureState>> {
    in_project(app, id, move |app, project| Ok(Json(app.documents.picture_state(project, &at.path)?))).await
}

pub async fn edit(
    State(app): Shared,
    Path(id): Path<Uuid>,
    Query(at): Query<At>,
    Json(edit): Json<PictureEdit>,
) -> Result<Json<PictureSaved>> {
    in_project(app, id, move |app, project| {
        let saved = app.documents.edit_picture(project, &at.path, &edit)?;
        if matches!(saved, PictureSaved::AsCopy(_)) {
            project.touch();
        }
        Ok(Json(saved))
    })
    .await
}

pub async fn undo(
    shared: Shared,
    id: Path<Uuid>,
    at: Query<At>,
    base: Json<FileVersion>,
) -> Result<Json<PictureState>> {
    step(shared, id, at, base, Direction::Undo).await
}

pub async fn redo(
    shared: Shared,
    id: Path<Uuid>,
    at: Query<At>,
    base: Json<FileVersion>,
) -> Result<Json<PictureState>> {
    step(shared, id, at, base, Direction::Redo).await
}

async fn step(
    State(app): Shared,
    Path(id): Path<Uuid>,
    Query(at): Query<At>,
    Json(base): Json<FileVersion>,
    direction: Direction,
) -> Result<Json<PictureState>> {
    in_project(app, id, move |app, project| Ok(Json(app.documents.step_picture(project, &at.path, &base, direction)?)))
        .await
}
