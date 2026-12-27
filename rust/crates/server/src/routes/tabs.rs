//! Tabs that go from one window to another.

use super::{Shared, blocking};
use crate::error::{AppError, Result};
use axum::{
    Json,
    extract::{Path, State},
};
use model::{
    app::ErrorCode,
    event::ServerEvent,
    moving::{Arrival, OtherWindow, TabMove, TabMoved, TabWish, WindowPoint},
};
use uuid::Uuid;

/// Answers when it is clear what has become of the tab.
pub async fn bring(State(app): Shared, Json(moved): Json<TabMove>) -> Result<Json<TabMoved>> {
    app.move_tab(moved).await.map(Json)
}

/// Only the window that has a tab can pack its things.
pub async fn wanted(State(app): Shared, Json(wish): Json<TabWish>) {
    app.announce(ServerEvent::TabWanted(wish));
}

/// Where the tab can go, for the menu of a window.
pub async fn other_windows(State(app): Shared, Path(window): Path<Uuid>) -> Result<Json<Vec<OtherWindow>>> {
    blocking(move || app.other_windows(window).map(Json)).await
}

pub async fn arriving(State(app): Shared, Path(ticket): Path<Uuid>) -> Result<Json<Arrival>> {
    let gone = || AppError::new(ErrorCode::NotFound, "That tab is not on its way any more.");
    app.arriving_tab(ticket).map(Json).ok_or_else(gone)
}

pub async fn answer(State(app): Shared, Path((ticket, window)): Path<(Uuid, Uuid)>, Json(moved): Json<TabMoved>) {
    app.tab_answered(ticket, window, moved);
}

pub async fn claim(State(app): Shared, Path(ticket): Path<Uuid>, Json(at): Json<WindowPoint>) {
    app.claim_tab(ticket, at);
}

pub async fn held(State(app): Shared, Json(from): Json<Uuid>) -> Json<bool> {
    Json(app.tab_held(from).await)
}

pub async fn let_go(State(app): Shared) {
    app.tab_let_go();
}
