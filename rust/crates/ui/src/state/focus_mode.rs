//! Focus Mode: the window shows nothing but its document. Tabs, islands and the window's buttons come from the edges
//! (Swift: `setFocusMode` in WorkspaceSessionController.swift).
//!
//! It is saved with the tabs of a workspace, but a window keeps its own when it goes on to another one.

use super::App;
use crate::commands::Command;
use leptos::prelude::*;
use model::session::Session;
use std::time::Duration;

/// Long enough to read how to leave.
const TOLD_FOR: Duration = Duration::from_secs(4);

impl App {
    pub fn is_focus_mode(self) -> bool {
        self.focus_mode.get()
    }

    /// In full screen it would change nothing that can be seen, and a window that has just opened has nothing to show.
    pub fn may_change_focus_mode(self) -> bool {
        !self.is_full_screen() && self.countdown.with(Option::is_none)
    }

    pub fn set_focus_mode(self, is_on: bool) {
        if untrack(|| self.is_focus_mode()) == is_on || is_on && self.countdown.with_untracked(Option::is_some) {
            return;
        }
        self.hold_notes();
        self.session.update(|session| session.focus_mode = is_on);
        let message = untrack(|| focus_message(Command::ToggleFocusMode.shown_shortcut(self)));
        if is_on {
            self.tell_for(message, TOLD_FOR);
        } else if self.notice.with_untracked(|notice| notice.as_ref().is_some_and(|notice| notice.text == message)) {
            self.notice.set(None);
        }
    }

    /// Whether the window has shown nothing yet. What it shows first says whether it begins in Focus Mode.
    pub(super) fn is_unused(self) -> bool {
        self.workspace.with_untracked(Option::is_none) && !self.is_solo_start.get_untracked()
    }

    /// The window goes on with other tabs, in the mode it has.
    pub(super) fn keeping_focus_mode(self, session: Session) -> Session {
        Session { focus_mode: self.session.with_untracked(|session| session.focus_mode), ..session }
    }
}

fn focus_message(keys: Option<String>) -> String {
    let leave = keys.map(|keys| format!(", or press {keys} to leave")).unwrap_or_default();
    format!("Focus Mode is on. Point at the top edge for your tabs{leave}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_to_leave() {
        let keys = Command::ToggleFocusMode.keys().map(|keys| keys.label());
        assert_eq!(
            focus_message(keys),
            "Focus Mode is on. Point at the top edge for your tabs, or press Alt+Shift+B to leave."
        );
    }
}
