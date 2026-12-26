//! The question whether to go on after a crash, or after the computer went off.

use super::{App, Question};
use crate::api;
use leptos::{prelude::*, task::spawn_local};
use model::window::{LeftWindow, Start};
use std::sync::Arc;
use uuid::Uuid;

/// More names than this do not help to remember what was open.
const MOST_NAMES: usize = 3;

impl App {
    /// Everything is saved where it belongs already. What is missing are the windows.
    pub(super) fn offer_to_continue(self, windows: &[LeftWindow]) {
        // The app may have been started with one of them.
        let here = self.workspace.get_untracked();
        let missing: Vec<&LeftWindow> = windows.iter().filter(|window| Some(window.place) != here).collect();
        if missing.is_empty() {
            return;
        }
        self.leave_countdown();
        let titles: Vec<&str> = missing.iter().rev().map(|window| window.title.as_str()).collect();
        let places: Vec<Uuid> = missing.iter().map(|window| window.place).collect();
        let text = format!(
            "Preview++ was not closed properly the last time. Your work is saved, and you can go on where you were: {}.",
            list(&titles)
        );
        self.ask(Question {
            text,
            refusal: "Start Fresh",
            cancelled: Some(Arc::new(move |()| self.start_fresh())),
            ..Question::new("Continue where you left off?", "Continue", move || self.continue_with(places.clone()))
        });
    }

    /// An empty window takes the first place. The others get windows of their own, and the one that was in front is
    /// there again.
    fn continue_with(self, places: Vec<Uuid>) {
        spawn_local(async move {
            self.refresh_workspaces().await;
            let mut places = places.into_iter();
            if self.workspace.get_untracked().is_none()
                && let Some(first) = places.next()
            {
                self.enter(first).await;
            }
            for place in places {
                if let Err(error) = api::open_window(Start::Place(place)).await {
                    self.report(error);
                }
            }
        });
    }

    fn start_fresh(self) {
        spawn_local(async move {
            if let Err(error) = api::put_away_left_windows().await {
                self.report(error);
            }
        });
    }
}

/// "Algebra, Notes.md and 2 more"
fn list(titles: &[&str]) -> String {
    let quoted = |titles: &[&str]| titles.iter().map(|title| format!("“{title}”")).collect::<Vec<_>>().join(", ");
    match titles {
        [first] => quoted(&[first]),
        [others @ .., last] if titles.len() <= MOST_NAMES => format!("{} and {}", quoted(others), quoted(&[last])),
        _ => {
            let (named, others) = titles.split_at(titles.len().min(MOST_NAMES));
            format!("{} and {} more", quoted(named), others.len())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_windows_are_counted() {
        assert_eq!(list(&["Algebra"]), "“Algebra”");
        assert_eq!(list(&["Algebra", "a.md +1"]), "“Algebra” and “a.md +1”");
        assert_eq!(list(&["a", "b", "c"]), "“a”, “b” and “c”");
        assert_eq!(list(&["a", "b", "c", "d", "e"]), "“a”, “b”, “c” and 2 more");
    }
}
