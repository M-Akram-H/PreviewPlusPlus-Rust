//! Links that follow a file to its new name. The server changes them. Here is what happens around that.
//!
//! Swift: AppCoordinator+LinkUpdates.swift

use super::{
    App,
    holds::{Hold, Stake},
};
use leptos::prelude::*;
use model::link::LinkUpdate;

/// How many files are getting another name right now, and what became of the links so far.
pub(super) type Relinked = (usize, LinkUpdate);

/// One file that is getting another name. Several can go somewhere together, which ends in one message.
#[must_use]
pub(super) struct Relinking {
    app: App,
    _hold: Hold,
}

impl App {
    /// To be called before a file gets another name. What was typed last goes to the disk first, where the links in it
    /// are found.
    pub(super) async fn begin_relinking(self) -> Relinking {
        self.relinked.update_value(|(running, _)| *running += 1);
        let relinking = Relinking { app: self, _hold: self.hold(Stake::Work, "Links are still being updated.") };
        self.save_all_notes().await;
        relinking
    }
}

impl Relinking {
    pub fn done(self, update: LinkUpdate) {
        self.app.relinked.update_value(|(_, all)| all.add(update));
    }
}

impl Drop for Relinking {
    fn drop(&mut self) {
        let finished = self.app.relinked.try_update_value(|(running, all)| {
            *running = running.saturating_sub(1);
            (*running == 0).then(|| std::mem::take(all))
        });
        let Some(update) = finished.flatten() else { return };
        if let Some(message) = update.message() {
            if update.failed.is_empty() { self.app.tell(message) } else { self.app.fail(message) }
        }
    }
}
