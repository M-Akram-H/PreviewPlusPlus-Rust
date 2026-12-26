use crate::schema;
use model::settings::Settings;
use rusqlite::{Connection, OpenFlags};
use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

pub type Result<T> = std::result::Result<T, StorageError>;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("The app's database could not be used: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("The app's database was made by a newer version of the app.")]
    TooNew,
    #[error("Saved state could not be encoded: {0}")]
    Encoding(#[from] serde_json::Error),
    #[error("The folder for the app's data could not be created: {0}")]
    Folder(#[from] std::io::Error),
}

/// Shared by all requests. Statements are short, so one connection is enough.
pub struct Store {
    connection: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let is_new = !path.exists();
        let store = Self::prepare(Connection::open(path)?)?;
        if is_new {
            // Only new users are offered the tour. Whoever updates is not interrupted.
            store.save_settings(&Settings { tour_pending: true, ..Settings::default() })?;
        }
        Ok(store)
    }

    /// Only for looking. The database keeps its version, so whatever is asked for may not be there yet.
    /// `None` if the app has never been started.
    pub fn read_only(path: &Path) -> Result<Option<Self>> {
        if !path.try_exists()? {
            return Ok(None);
        }
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        Ok(Some(Self { connection: Mutex::new(connection) }))
    }

    /// Forgets everything when dropped. For tests.
    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self> {
        // The command line may write while the server is running.
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        // What was saved is on the disk before the answer, even if the computer goes off right after it.
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        schema::migrate(&mut connection)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        // SQLite rolls back a statement that panicked, so the connection is still sound.
        self.connection.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_survives_a_power_cut() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(&folder.path().join("data.sqlite")).unwrap();
        let read =
            |name| store.connection().pragma_query_value(None, name, |row| row.get::<_, rusqlite::types::Value>(0));
        assert_eq!(read("journal_mode").unwrap(), rusqlite::types::Value::Text("wal".into()));
        assert_eq!(read("synchronous").unwrap(), rusqlite::types::Value::Integer(2), "every change is on the disk");
    }
}
