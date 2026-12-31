//! What was opened last in any window, for the menu "Open Recent"
//! (Swift: noteRecentDocument in AppCoordinator.swift).

use crate::{Result, Store};

/// As many as macOS shows.
const MOST: u32 = 10;

impl Store {
    /// The paths, the last one first.
    pub fn opened_files(&self) -> Result<Vec<String>> {
        let connection = self.connection();
        let mut statement = connection.prepare("SELECT path FROM opened_files ORDER BY position DESC")?;
        let paths = statement.query_map([], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(paths)
    }

    pub fn note_opened_file(&self, path: &str) -> Result<()> {
        let connection = self.connection();
        connection.execute(
            "INSERT OR REPLACE INTO opened_files (path, position)
             SELECT ?1, COALESCE(MAX(position), 0) + 1 FROM opened_files",
            [path],
        )?;
        connection.execute(
            "DELETE FROM opened_files WHERE path NOT IN (SELECT path FROM opened_files ORDER BY position DESC LIMIT ?1)",
            [MOST],
        )?;
        Ok(())
    }

    /// Forgets one of them, or all.
    pub fn forget_opened_files(&self, path: Option<&str>) -> Result<()> {
        self.connection().execute("DELETE FROM opened_files WHERE path = COALESCE(?1, path)", [path])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: AppCoordinatorTests.testRecentDocumentsKeepTheNewestFirst
    #[test]
    fn the_last_ten_are_kept_with_the_newest_first() {
        let store = Store::in_memory().unwrap();
        for number in 0..12 {
            store.note_opened_file(&format!("/{number}.md")).unwrap();
        }
        store.note_opened_file("/5.md").unwrap();
        let known = store.opened_files().unwrap();
        assert_eq!(
            (known.len(), known[0].as_str(), known[1].as_str(), known[9].as_str()),
            (10, "/5.md", "/11.md", "/2.md")
        );
        store.follow_move("/11.md", "/new.md").unwrap();
        store.forget_opened_files(Some("/5.md")).unwrap();
        assert_eq!((store.opened_files().unwrap().len(), store.opened_files().unwrap()[0].as_str()), (9, "/new.md"));
        store.forget_opened_files(None).unwrap();
        assert!(store.opened_files().unwrap().is_empty());
    }
}
