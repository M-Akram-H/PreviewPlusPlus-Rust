//! Tells every open window what happens.
//!
//! Over a WebSocket, because each window stays connected for as long as it is open. A browser keeps only six
//! ordinary connections to one server, for all windows together: with six windows, nothing else would load.

use super::Shared;
use crate::windows::Connection;
use axum::{
    extract::{
        Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::Response,
};
use futures_util::{Stream, StreamExt};
use model::event::ServerEvent;
use serde::Deserialize;
use std::{pin::pin, time::Duration};
use tokio_stream::wrappers::BroadcastStream;
use uuid::Uuid;

/// Between two signs of life. Without them, a computer that went to sleep would count as listening.
const PULSE: Duration = Duration::from_secs(15);

#[derive(Deserialize)]
pub struct From {
    window: Option<Uuid>,
}

/// The line on which a window hears [`ServerEvent`]s.
pub async fn listen(State(app): Shared, Query(from): Query<From>, upgrade: WebSocketUpgrade) -> Response {
    let connection = from.window.map(|window| Connection::new(app.clone(), window));
    let (waiting, events) = app.listen();
    // Read after listening has begun, so that no change falls in between.
    let update = app.config.updater.state().map(|update| ServerEvent::UpdateChanged { update: Some(update) });
    let floating = app.floating.all();
    let floating = (!floating.is_empty()).then_some(ServerEvent::FloatingChanged { all: floating });
    let recording =
        app.recordings.state().map(|recording| ServerEvent::RecordingChanged { recording: Some(recording) });
    // A window that fell behind misses events, and catches up with the next one.
    let events = BroadcastStream::new(events).filter_map(async |event| event.ok());
    let first = recording.into_iter().chain(waiting).chain(update).chain(floating);
    let events = futures_util::stream::iter(first).chain(events);
    upgrade.on_upgrade(async move |window| {
        tell(window, events).await;
        // The window counts as open until here.
        drop(connection);
    })
}

/// Returns when the window is gone.
async fn tell(mut window: WebSocket, events: impl Stream<Item = ServerEvent>) {
    let mut events = pin!(events);
    let mut pulse = tokio::time::interval(PULSE);
    loop {
        let message = tokio::select! {
            event = events.next() => match event {
                Some(event) => Message::Text(serde_json::to_string(&event).unwrap_or_default().into()),
                None => return,
            },
            _ = pulse.tick() => Message::Ping(Default::default()),
            heard = window.recv() => match heard {
                Some(Ok(_)) => continue,
                Some(Err(_)) | None => return,
            },
        };
        if window.send(message).await.is_err() {
            return;
        }
    }
}
