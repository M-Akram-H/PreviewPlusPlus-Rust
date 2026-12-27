//! Hears what happens outside this window for as long as it is there, also after the server has refused that once.
//!
//! When a connection breaks, the browser comes back by itself. It gives up when it gets a refusal instead, for example
//! because the password has changed.

use super::App;
use crate::{api, browser};
use leptos::{prelude::*, task::spawn_local};
use std::time::Duration;

/// Until the next try. The server may be starting again.
const PAUSE: Duration = Duration::from_secs(2);

impl App {
    pub(super) async fn keep_listening(self) {
        loop {
            self.listen().await;
            browser::pause(PAUSE).await;
            // Waits for the password, if that is what the server wants.
            while api::capabilities().await.is_err() {
                browser::pause(PAUSE).await;
            }
            // Begins when this window listens again, so that nothing falls in between.
            spawn_local(self.catch_up());
        }
    }

    /// Finds out what has happened in the meantime.
    async fn catch_up(self) {
        if !self.is_floating() {
            // The server takes a window that does not listen for closed.
            self.tell_window();
        }
        self.workspaces_changed().await;
        futures_util::join!(
            self.refresh_settings(),
            self.refresh_tree(),
            self.refresh_recents(),
            self.refresh_closed_window()
        );
        self.changed
            .set(self.session.with_untracked(|session| session.panes().map(|pane| pane.path.clone()).collect()));
    }
}
