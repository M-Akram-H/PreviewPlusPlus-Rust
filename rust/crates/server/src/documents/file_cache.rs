//! What was read from files, to be used again until they change.

use super::pdf_cache::Stamp;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::Instant,
};

/// The words of a few hundred books. What was not used for the longest time makes room for more.
const ROOM: usize = 64_000_000;

pub struct FileCache<T> {
    files: Mutex<HashMap<PathBuf, File<T>>>,
    /// About how many bytes it takes to remember this.
    size: fn(&T) -> usize,
    room: usize,
}

struct File<T> {
    stamp: Stamp,
    /// Empty while somebody reads it.
    read: Arc<OnceLock<Arc<T>>>,
    size: usize,
    used: Instant,
}

impl<T> FileCache<T> {
    pub fn new(size: fn(&T) -> usize) -> Self {
        Self { files: Mutex::default(), size, room: ROOM }
    }

    /// What is known about the file as it is now.
    pub fn known(&self, path: &Path) -> Option<Arc<T>> {
        let stamp = Stamp::of(path).ok()?;
        let mut files = self.files();
        let file = files.get_mut(path).filter(|file| file.stamp == stamp)?;
        file.used = Instant::now();
        file.read.get().cloned()
    }

    /// Whoever wants a file that is being read waits for that, so two searches do not both read it. A slow file
    /// does not hold up the others.
    pub fn get(&self, path: &Path, read: impl FnOnce() -> T) -> Option<Arc<T>> {
        // Taken before reading: if the file changes meanwhile, the next call reads it again.
        let stamp = Stamp::of(path).ok()?;
        let cell = self.cell(path, stamp);
        let mut is_new = false;
        let known = cell.get_or_init(|| {
            is_new = true;
            Arc::new(read())
        });
        if is_new {
            self.make_room(path, &cell, (self.size)(known));
        }
        Some(known.clone())
    }

    fn cell(&self, path: &Path, stamp: Stamp) -> Arc<OnceLock<Arc<T>>> {
        let mut files = self.files();
        if let Some(file) = files.get_mut(path).filter(|file| file.stamp == stamp) {
            file.used = Instant::now();
            return file.read.clone();
        }
        let file = File { stamp, read: Arc::default(), size: 0, used: Instant::now() };
        let cell = file.read.clone();
        files.insert(path.to_owned(), file);
        cell
    }

    fn make_room(&self, path: &Path, cell: &Arc<OnceLock<Arc<T>>>, size: usize) {
        let mut files = self.files();
        if let Some(file) = files.get_mut(path).filter(|file| Arc::ptr_eq(&file.read, cell)) {
            file.size = size;
        }
        let mut taken = files.values().map(|file| file.size).sum::<usize>();
        while taken > self.room {
            let others = files.iter().filter(|(known, file)| *known != path && file.size > 0);
            let Some(oldest) = others.min_by_key(|(_, file)| file.used).map(|(known, _)| known.clone()) else { break };
            taken -= files.remove(&oldest).map_or(0, |file| file.size);
        }
    }

    fn files(&self) -> MutexGuard<'_, HashMap<PathBuf, File<T>>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{Duration, SystemTime},
    };

    fn words(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// Swift: DocumentTextRecognitionTests.testChangedFileIsReadAgainAlsoThroughASymlink. Symlinks are followed
    /// before the cache is asked.
    #[test]
    fn a_changed_file_is_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Book.txt");
        let cache = FileCache::new(String::len);
        for (day, text) in [(1, "heron"), (2, "egret")] {
            fs::write(&path, text).unwrap();
            // Both versions are equally long, so only the date tells them apart.
            let date = SystemTime::UNIX_EPOCH + Duration::from_secs(day * 86_400);
            fs::File::options().write(true).open(&path).unwrap().set_modified(date).unwrap();
            assert_eq!(cache.known(&path), None);
            assert_eq!(cache.get(&path, || words(&path)).as_deref().map(String::as_str), Some(text));
            assert_eq!(cache.get(&path, || unreachable!()).as_deref().map(String::as_str), Some(text));
        }
    }

    #[test]
    fn what_was_used_long_ago_makes_room() {
        let folder = tempfile::tempdir().unwrap();
        let cache = FileCache { room: 10, ..FileCache::new(String::len) };
        let paths = ["a", "b", "c"].map(|name| folder.path().join(name));
        for path in &paths {
            fs::write(path, "1234").unwrap();
        }
        cache.get(&paths[0], || words(&paths[0]));
        cache.get(&paths[1], || words(&paths[1]));
        assert!(cache.known(&paths[0]).is_some());
        cache.get(&paths[2], || words(&paths[2]));
        assert_eq!(paths.each_ref().map(|path| cache.known(path).is_some()), [true, false, true]);
        // One that is too large by itself is still kept until the next one.
        fs::write(&paths[1], "123456789012").unwrap();
        cache.get(&paths[1], || words(&paths[1]));
        assert_eq!(paths.each_ref().map(|path| cache.known(path).is_some()), [false, true, false]);
    }
}
