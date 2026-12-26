//! What can be done with entries of the list: going there, and taking them along as quotes.

use super::{ListedFile, Shown};
use crate::{
    browser,
    state::{App, Jump},
};
use leptos::{prelude::*, task::spawn_local};
use model::{citation::Source, file::file_name, highlights::Highlight, search::Place};
use std::collections::HashSet;

impl App {
    /// Goes to the page or the mark, in the tab of the file if it has one.
    pub fn open_highlight(self, file: &ListedFile, highlight: &Highlight) {
        let path = file.file.path.clone();
        let jump = match (highlight.place, highlight.mark) {
            (Place::Chapter(chapter), Some(id)) => Jump::Mark { chapter, id },
            (place, _) => Jump::Place(place),
        };
        let is_open = self
            .session
            .with_untracked(|session| session.tabs.iter().flat_map(|tab| &tab.panes).any(|pane| pane.path == path));
        if is_open {
            return self.open_at(&path, Some(jump));
        }
        spawn_local(async move {
            // The list can be older than the disk.
            self.refresh_tree().await;
            let is_there =
                self.tree.with_untracked(|tree| tree.iter().flat_map(|node| node.files()).any(|f| f.path == path));
            // A window without a workspace has no tree.
            let is_added = || untrack(|| self.current_workspace()).is_some_and(|place| place.files.contains(&path));
            if is_there || self.tree.with_untracked(Vec::is_empty) && is_added() {
                self.open_at(&path, Some(jump));
            } else {
                self.tell(format!("“{}” was moved or is no longer part of this list", file_name(&path)));
            }
        });
    }

    /// Copies entries with their sources: the ones with these ids, or all of them. Those of PDFs that forbid it are
    /// left out, and the user is told.
    pub fn copy_highlights(self, shown: &[Shown], ids: Option<&HashSet<String>>) {
        let (mut quotes, mut left_out) = (Vec::new(), 0);
        for file in shown {
            let chosen = file.entries().filter(|entry| ids.is_none_or(|ids| ids.contains(&entry.id)));
            let listed = &file.file.file;
            if !listed.can_copy {
                left_out += chosen.count();
                continue;
            }
            let cited = self.cited(&listed.path);
            quotes.extend(chosen.map(|entry| {
                Source::new(&cited, Some(entry.place)).in_chapter(entry.chapter.as_deref()).quote(&entry.excerpt)
            }));
        }
        if !quotes.is_empty() {
            browser::copy_text(&quotes.join("\n\n"));
        }
        self.tell(match (quotes.len(), left_out) {
            (_, 0) => "Copied as Markdown".to_owned(),
            (0, _) => "Nothing copied. PDFs that don’t allow copying are left out.".to_owned(),
            (count, _) => {
                format!("Copied {count} as Markdown. Left out {left_out} from PDFs that don’t allow copying.")
            }
        });
    }
}
