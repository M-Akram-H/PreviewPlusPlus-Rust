//! What a note takes along to another window: what can be undone, the cursor, the place on the page, and words that are
//! in no file (Swift: `takeTabState` in WorkspaceSessionController+TabTransfer.swift, which hands on the whole editor).

use super::{Editor, Selected, history::History};
use crate::{browser, notes::position::top};
use leptos::prelude::*;
use model::moving::Luggage;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The text they belong to, the cursor, and what can be undone.
type Steps = (u64, Selected, History);

/// What can be undone fits to one text only. This is enough to know it by.
fn mark_of(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl Editor {
    pub fn pack(self) -> Luggage {
        let document = self.document;
        let (mark, selected) = (mark_of(&document.written()), self.selected.get_value());
        Luggage {
            words: untrack(|| document.is_unsaved()).then(|| document.source()),
            // The tab may be one behind.
            top: self.host.get_untracked().and_then(|host| browser::as_if_shown(&host, || top(self))),
            steps: self.history.with_untracked(|history| serde_json::to_string(&(mark, selected, history)).ok()),
            ..Default::default()
        }
    }

    /// Goes on as in the other window. Returns whether the note comes from one.
    pub(super) fn unpack(self) -> bool {
        let Some(luggage) = self.document.luggage.try_update_value(Option::take).flatten() else { return false };
        let steps = luggage.steps.and_then(|steps| serde_json::from_str::<Steps>(&steps).ok());
        if let Some((mark, selected, history)) = steps
            && mark == mark_of(&self.document.written())
        {
            self.selected.set_value(selected);
            self.history.set(history);
        }
        luggage.top.into_iter().for_each(|top| self.arrive_at(top));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::editing::Change;
    use rtf::{Runs, Style};
    use std::sync::Arc;

    #[test]
    fn steps_can_be_taken_back_in_another_window() {
        let mut history = History::default();
        let look = |bold| Runs::uniform(Arc::new(Style { bold, ..Style::new() }), 3);
        let change = Change { range: 0..3, text: "nöw".into(), selection: 4..4 };
        history.record("old text", &change, Some((look(false), look(true))), 0..3, false);
        let selected = Selected { anchor: 4, focus: 1 };
        let packed = serde_json::to_string(&(mark_of("nöw text"), selected, &history)).unwrap();
        let (mark, there, mut known): Steps = serde_json::from_str(&packed).unwrap();
        assert_eq!((mark, there, &known), (mark_of("nöw text"), selected, &history));
        assert_ne!(mark, mark_of("new text"), "somebody has changed the file");
        let (change, look_before) = known.undo().unwrap();
        assert_eq!((change.text.as_str(), change.range), ("old", 0..4));
        assert_eq!(look_before, Some(look(false)));
    }
}
