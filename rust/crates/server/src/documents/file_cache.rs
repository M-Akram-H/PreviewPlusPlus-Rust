//! What was read from files, to be used again until they change.

use super::pdf_cache::Stamp;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

pub struct FileCache<T>(Mutex<HashMap<PathBuf, (Stamp, Arc<T>)>>);

impl<T> Default for FileCache<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T> FileCache<T> {
    /// What is known about the file as it is now.
    pub fn known(&self, path: &Path) -> Option<Arc<T>> {
        let stamp = Stamp::of(path).ok()?;
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(path).filter(|(known, _)| *known == stamp).map(|(_, read)| read.clone())
    }

    /// The lock is not held while reading, so a slow file does not hold up the others.
    pub fn get(&self, path: &Path, read: impl FnOnce() -> T) -> Option<Arc<T>> {
        // Taken before reading: if the file changes meanwhile, the next call reads it again.
        let stamp = Stamp::of(path).ok()?;
        if let Some(known) = self.known(path) {
            return Some(known);
        }
        let read = Arc::new(read());
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_owned(), (stamp, read.clone()));
        Some(read)
    }
}
