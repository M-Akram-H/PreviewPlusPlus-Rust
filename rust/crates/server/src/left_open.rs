//! Going on after a crash, or after the computer went off.
//!
//! The database knows which windows of the desktop app are open. Closing one takes it off that list, so what is still
//! there at the next start was left behind. The first window then asks whether to bring it back.

use crate::{App, error::Result};
use model::{
    event::ServerEvent,
    file::file_name,
    window::LeftWindow,
    workspace::{Workspace, WorkspaceKind},
};
use uuid::Uuid;

impl App {
    /// Has the first window ask, if there is something to ask for.
    pub fn offer_to_continue(&self) {
        match self.left_open() {
            Ok(windows) if windows.is_empty() => {}
            Ok(windows) => self.deliver(ServerEvent::LeftOpen { windows }),
            Err(error) => tracing::warn!("The windows of the last time will not come back: {error:?}"),
        }
    }

    /// All windows are closed, as they should be.
    pub fn ended_well(&self) {
        self.end_recording();
        if let Err(error) = self.store.windows_gone() {
            tracing::warn!("The app will ask for its windows the next time: {error}");
        }
    }

    /// The one that was in front comes last.
    fn left_open(&self) -> Result<Vec<LeftWindow>> {
        let mut windows = Vec::new();
        for place in self.store.left_behind()? {
            if let Some(workspace) = self.store.workspace(place)?
                && self.has_content(&workspace)?
            {
                windows.push(LeftWindow { place, title: self.title_of_left(&workspace)? });
            }
        }
        Ok(windows)
    }

    /// Nobody remembers a window as "Solo", but by the document that was in view.
    fn title_of_left(&self, workspace: &Workspace) -> Result<String> {
        if workspace.kind != WorkspaceKind::Solo || workspace.has_folder() {
            return self.title(workspace);
        }
        let session = self.store.session(workspace.id)?.unwrap_or_default();
        let others = session.tabs.len().saturating_sub(1);
        Ok(match session.focused() {
            Some(pane) if others > 0 => format!("{} +{others}", file_name(&pane.path)),
            Some(pane) => file_name(&pane.path).to_owned(),
            None => self.title(workspace)?,
        })
    }

    /// The user wants to start fresh. "Reopen Closed Window" still leads back.
    pub(crate) fn put_away_left_open(&self) -> Result<()> {
        let places = self.store.left_behind()?;
        self.store.forget_left_behind()?;
        for place in places.into_iter().filter(|place| self.windows.showing(*place).is_none()) {
            self.remember_closed(place)?;
        }
        Ok(())
    }

    /// Only the desktop app has windows that can come back. A browser takes care of its own tabs.
    pub(crate) fn note_window(&self, window: Uuid, place: Option<Uuid>) -> Result<()> {
        if self.config.host.is_available() {
            self.store.window_shows(window, place)?;
        }
        Ok(())
    }

    pub(crate) fn note_closed(&self, window: Uuid) {
        if let Err(error) = self.store.window_gone(window) {
            tracing::warn!("The app will ask for a closed window the next time: {error}");
        }
    }
}
