//! The app as a whole.

use super::{Shared, blocking};
use crate::{
    Access,
    error::{AppError, Result},
};
use axum::{
    Json,
    extract::{Query, State},
};
use model::{
    app::{Capabilities, ErrorCode},
    event::ServerEvent,
    settings::Settings,
};
use serde::Deserialize;
use uuid::Uuid;

pub async fn capabilities(State(app): Shared) -> Result<Json<Capabilities>> {
    blocking(move || {
        Ok(Json(Capabilities {
            native_dialogs: app.config.host.is_available(),
            terminal: app.config.host.is_available(),
            ocr: ocr::is_available(),
            in_menu: app.config.host.is_in_menu(),
            draws_slowly: app.config.host.draws_slowly(),
            password: matches!(app.config.access, Access::Password(_)),
            last_workspace: app.store.last_used_workspace()?,
        }))
    })
    .await
}

/// Puts the app into the system's menu, or takes it out.
pub async fn put_in_menu(State(app): Shared, Json(is_wanted): Json<bool>) -> Result<()> {
    blocking(move || {
        app.config.host.put_in_menu(is_wanted).map_err(|error| {
            AppError::new(ErrorCode::Internal, format!("The system's menu could not be changed: {error}"))
        })
    })
    .await
}

pub async fn settings(State(app): Shared) -> Result<Json<Settings>> {
    blocking(move || Ok(Json(app.store.settings()?))).await
}

#[derive(Deserialize)]
pub struct From {
    window: Option<Uuid>,
}

pub async fn save_settings(State(app): Shared, Query(from): Query<From>, Json(settings): Json<Settings>) -> Result<()> {
    blocking(move || {
        app.store.save_settings(&settings)?;
        app.announce(ServerEvent::SettingsChanged { window: from.window.unwrap_or_default() });
        Ok(())
    })
    .await
}
