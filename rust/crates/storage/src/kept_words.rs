//! Words that are in no file yet: a text that cannot be saved before the user has decided something, or one that is
//! still being written on a page. They are kept here in case the app ends before that.

use crate::{Result, Store};
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;

/// What was kept for a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptWords {
    /// The window that they were written in.
    pub window: Uuid,
    /// Whatever the interface needs to bring them back.
    pub content: String,
}

impl Store {
    /// `path` is the one in the workspace. The document itself may be gone.
    pub fn kept_words(&self, workspace: Uuid, path: &str) -> Result<Option<KeptWords>> {
        let sql = "SELECT window, content FROM kept_words WHERE workspace_id = ?1 AND path = ?2";
        let read = |row: &rusqlite::Row<'_>| Ok((row.get::<_, String>(0)?, row.get(1)?));
        let kept = self.connection().query_row(sql, params![workspace.to_string(), path], read).optional()?;
        Ok(kept.map(|(window, content)| KeptWords { window: window.parse().unwrap_or_default(), content }))
    }

    /// Takes the place of what was kept for this document before.
    pub fn keep_words(&self, workspace: Uuid, path: &str, kept: &KeptWords) -> Result<()> {
        self.connection().execute(
            "INSERT INTO kept_words (workspace_id, path, window, content) SELECT id, ?2, ?3, ?4 FROM workspaces
             WHERE id = ?1
             ON CONFLICT (workspace_id, path) DO UPDATE SET window = excluded.window, content = excluded.content",
            params![workspace.to_string(), path, kept.window.to_string(), kept.content],
        )?;
        Ok(())
    }

    /// They are in a file now, or nobody wants them.
    pub fn let_words_go(&self, workspace: Uuid, path: &str) -> Result<()> {
        let sql = "DELETE FROM kept_words WHERE workspace_id = ?1 AND path = ?2";
        self.connection().execute(sql, params![workspace.to_string(), path])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::workspace::{Workspace, WorkspaceColor};

    #[test]
    fn words_stay_until_they_are_let_go() {
        let store = Store::in_memory().unwrap();
        let place = Workspace::folder("Algebra", "/a", WorkspaceColor::Sage);
        store.save_workspace(&place).unwrap();
        let kept = |content: &str| KeptWords { window: Uuid::new_v4(), content: content.into() };
        let (first, second) = (kept("one"), kept("two"));
        store.keep_words(place.id, "a.md", &first).unwrap();
        store.keep_words(place.id, "a.md", &second).unwrap();
        store.keep_words(place.id, "b.md", &first).unwrap();
        assert_eq!(store.kept_words(place.id, "a.md").unwrap(), Some(second));
        store.let_words_go(place.id, "a.md").unwrap();
        assert_eq!(store.kept_words(place.id, "a.md").unwrap(), None);
        assert_eq!(store.kept_words(place.id, "b.md").unwrap(), Some(first.clone()));

        store.delete_workspace(place.id).unwrap();
        assert_eq!(store.kept_words(place.id, "b.md").unwrap(), None);
        store.keep_words(place.id, "b.md", &first).unwrap();
        assert_eq!(store.kept_words(place.id, "b.md").unwrap(), None, "the workspace is gone");
    }
}
