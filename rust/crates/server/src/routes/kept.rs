//! Words that are in no file yet, kept in case the app ends before that.

use super::{At, Shared, blocking};
use crate::error::Result;
use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;
use storage::KeptWords;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct Writer {
    path: String,
    window: Uuid,
}

/// What was kept for a document. While another window still has the words, they belong to that one.
pub async fn find(
    State(app): Shared,
    Path(id): Path<Uuid>,
    Query(writer): Query<Writer>,
) -> Result<Json<Option<String>>> {
    blocking(move || {
        let kept = app.store.kept_words(id, &writer.path)?;
        let is_free = |kept: &KeptWords| kept.window == writer.window || !app.windows.is_listening(kept.window);
        Ok(Json(kept.filter(is_free).map(|kept| kept.content)))
    })
    .await
}

pub async fn keep(
    State(app): Shared,
    Path(id): Path<Uuid>,
    Query(writer): Query<Writer>,
    Json(content): Json<String>,
) -> Result<()> {
    blocking(move || {
        app.known(id)?;
        Ok(app.store.keep_words(id, &writer.path, &KeptWords { window: writer.window, content })?)
    })
    .await
}

pub async fn let_go(State(app): Shared, Path(id): Path<Uuid>, Query(at): Query<At>) -> Result<()> {
    blocking(move || Ok(app.store.let_words_go(id, &at.path)?)).await
}
