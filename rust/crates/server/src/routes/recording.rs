//! Sound for a note, from the window that listens to the microphone.

use super::{Shared, blocking};
use crate::error::Result;
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
};
use model::recording::{NewRecording, RecordingWish};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct Piece {
    window: Uuid,
    /// The first one is number 1.
    piece: usize,
}

#[derive(Deserialize)]
pub struct Pause {
    window: Uuid,
    is_paused: bool,
}

pub async fn start(State(app): Shared, Json(new): Json<NewRecording>) -> Result<()> {
    blocking(move || app.start_recording(&new)).await
}

pub async fn add(State(app): Shared, Query(at): Query<Piece>, sound: Bytes) -> Result<()> {
    blocking(move || app.recordings.add(at.window, at.piece, &sound)).await
}

pub async fn pause(State(app): Shared, Query(pause): Query<Pause>) -> Result<()> {
    app.pause_recording(pause.window, pause.is_paused)
}

/// What a button in another window asks for.
pub async fn wish(State(app): Shared, Json(wish): Json<RecordingWish>) -> Result<()> {
    blocking(move || app.wish_for_recording(wish)).await
}

pub async fn end(State(app): Shared) -> Result<()> {
    blocking(move || {
        app.end_recording();
        Ok(())
    })
    .await
}
