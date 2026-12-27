//! What a book takes along to another window. Its place and its marks are on the server already, but not what can be
//! undone (Swift: `flushPendingEPUBStateSaves` and WorkspaceSessionController+TabTransfer.swift).

use super::{BookDocument, marks::History};
use crate::browser;
use leptos::{prelude::*, task::spawn_local};
use model::moving::Luggage;
use std::time::Duration;

impl BookDocument {
    /// Tells the server something that the next window has to know.
    pub(super) fn send(self, request: impl Future<Output = ()> + 'static) {
        self.sending.try_update_value(|count| *count += 1);
        spawn_local(async move {
            request.await;
            self.sending.try_update_value(|count| *count -= 1);
        });
    }

    pub async fn pack(self) -> Luggage {
        // The card keeps what was written in it when it closes.
        self.editing.set(None);
        browser::pause(Duration::ZERO).await;
        self.save();
        while self.sending.try_get_value().is_some_and(|count| count > 0) {
            browser::pause(Duration::from_millis(20)).await;
        }
        let steps = self.history.with_untracked(|history| serde_json::to_string(history).ok());
        Luggage { steps, ..Default::default() }
    }
}

pub(super) fn unpack(luggage: Option<Luggage>) -> History {
    luggage.and_then(|luggage| serde_json::from_str(&luggage.steps?).ok()).unwrap_or_default()
}
