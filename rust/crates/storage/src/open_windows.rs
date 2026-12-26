//! Which windows there are, for the case that the app ends without closing them.
//!
//! Closing a window takes it off the list. What is still on it when the app starts was left behind by a crash, or by a
//! computer that went off.

use crate::{Result, Store};
use rusqlite::params;
use uuid::Uuid;

impl Store {
    /// A window shows this place, and is in front of the others now.
    pub fn window_shows(&self, window: Uuid, place: Option<Uuid>) -> Result<()> {
        let place = place.map(|place| place.to_string());
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        // Whoever has a place in view again does not have to be asked about it.
        transaction.execute(
            "DELETE FROM open_windows WHERE window = ?1 OR (is_left AND workspace_id = ?2)",
            params![window.to_string(), place],
        )?;
        transaction.execute(
            "INSERT INTO open_windows (window, workspace_id) SELECT ?1, id FROM workspaces WHERE id = ?2",
            params![window.to_string(), place],
        )?;
        Ok(transaction.commit()?)
    }

    /// It was closed as it should be.
    pub fn window_gone(&self, window: Uuid) -> Result<()> {
        self.connection().execute("DELETE FROM open_windows WHERE window = ?1", [window.to_string()])?;
        Ok(())
    }

    /// All windows were closed. What the app did not get to ask about stays on the list.
    pub fn windows_gone(&self) -> Result<()> {
        self.connection().execute("DELETE FROM open_windows WHERE NOT is_left", [])?;
        Ok(())
    }

    /// At the start of the app, no window can be open.
    pub fn leave_windows_behind(&self) -> Result<()> {
        self.connection().execute("UPDATE open_windows SET is_left = 1", [])?;
        Ok(())
    }

    /// What the windows showed that were left behind. The one that was in front comes last.
    pub fn left_behind(&self) -> Result<Vec<Uuid>> {
        let sql = "SELECT workspace_id FROM open_windows WHERE is_left GROUP BY workspace_id ORDER BY MAX(number)";
        let connection = self.connection();
        let mut statement = connection.prepare(sql)?;
        let places = statement.query_map([], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(places.iter().filter_map(|id| id.parse().ok()).collect())
    }

    /// The user has decided against them.
    pub fn forget_left_behind(&self) -> Result<()> {
        self.connection().execute("DELETE FROM open_windows WHERE is_left", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::workspace::{Workspace, WorkspaceColor};

    fn store_with(count: usize) -> (Store, Vec<Uuid>) {
        let store = Store::in_memory().unwrap();
        let place = |number: usize| Workspace::folder(format!("{number}"), format!("/{number}"), WorkspaceColor::Sage);
        let places: Vec<Workspace> = (0..count).map(place).collect();
        places.iter().for_each(|place| store.save_workspace(place).unwrap());
        (store, places.iter().map(|place| place.id).collect())
    }

    #[test]
    fn only_windows_that_were_not_closed_are_left_behind() {
        let (store, places) = store_with(3);
        let windows = [(); 3].map(|()| Uuid::new_v4());
        for (window, place) in windows.iter().zip(&places) {
            store.window_shows(*window, Some(*place)).unwrap();
        }
        // The first one comes to the front again, and the second is closed.
        store.window_shows(windows[0], Some(places[0])).unwrap();
        store.window_gone(windows[1]).unwrap();
        assert!(store.left_behind().unwrap().is_empty(), "the app is still running");
        store.leave_windows_behind().unwrap();
        assert_eq!(store.left_behind().unwrap(), [places[2], places[0]]);
    }

    #[test]
    fn a_window_counts_with_what_it_showed_last() {
        let (store, places) = store_with(2);
        let (window, other) = (Uuid::new_v4(), Uuid::new_v4());
        store.window_shows(window, Some(places[0])).unwrap();
        store.window_shows(window, Some(places[1])).unwrap();
        store.window_shows(other, Some(places[1])).unwrap();
        store.leave_windows_behind().unwrap();
        assert_eq!(store.left_behind().unwrap(), [places[1]], "two windows with the same place come back as one");

        store.window_shows(other, Some(places[0])).unwrap();
        store.window_shows(other, None).unwrap();
        store.leave_windows_behind().unwrap();
        assert_eq!(store.left_behind().unwrap(), [places[1]], "an empty window has nothing to come back with");
    }

    #[test]
    fn what_nobody_answered_is_asked_again() {
        let (store, places) = store_with(3);
        store.window_shows(Uuid::new_v4(), Some(places[0])).unwrap();
        store.window_shows(Uuid::new_v4(), Some(places[1])).unwrap();
        store.leave_windows_behind().unwrap();
        store.window_shows(Uuid::new_v4(), Some(places[2])).unwrap();
        store.windows_gone().unwrap();
        assert_eq!(store.left_behind().unwrap(), [places[0], places[1]]);

        store.window_shows(Uuid::new_v4(), Some(places[0])).unwrap();
        assert_eq!(store.left_behind().unwrap(), [places[1]], "it is in view again");
        store.delete_workspace(places[1]).unwrap();
        assert!(store.left_behind().unwrap().is_empty());

        store.leave_windows_behind().unwrap();
        store.forget_left_behind().unwrap();
        assert!(store.left_behind().unwrap().is_empty());
    }
}
