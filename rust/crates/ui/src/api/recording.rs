//! Sound that is recorded into a note.

use super::{
    Result,
    request::{post, put, send, upload},
};
use gloo_net::http::Method;
use js_sys::{Array, Uint8Array};
use model::recording::{NewRecording, RecordingWish};
use uuid::Uuid;
use web_sys::Blob;

pub async fn start_recording(new: &NewRecording) -> Result<()> {
    post("/api/recording", new).await
}

/// The first piece is number 1.
pub async fn add_sound(window: Uuid, piece: usize, sound: &[u8]) -> Result<()> {
    let parts = Array::of1(&Uint8Array::from(sound));
    let blob = Blob::new_with_u8_array_sequence(&parts).unwrap_or_else(|_| unreachable!("a list of bytes is a blob"));
    upload(&format!("/api/recording/sound?window={window}&piece={piece}"), &blob).await
}

pub async fn pause_recording(window: Uuid, is_paused: bool) -> Result<()> {
    put(&format!("/api/recording/pause?window={window}&is_paused={is_paused}"), &()).await
}

/// Asks the window that records.
pub async fn wish_for_recording(wish: RecordingWish) -> Result<()> {
    post("/api/recording/wish", &wish).await
}

/// The server puts it into its note.
pub async fn end_recording() -> Result<()> {
    send(Method::DELETE, "/api/recording", &()).await
}
