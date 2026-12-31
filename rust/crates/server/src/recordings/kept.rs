//! A recording that is not in its note yet. The app keeps it in a folder of its own until it is.
//!
//! Beside the sound lies where it belongs, so it finds its way after a crash as well.
//!
//! Swift: RecordingFile.swift

use super::ogg::EMPTY;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use uuid::Uuid;

/// Where the recording goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Destination {
    /// The absolute path.
    pub note: String,
    pub workspace: Uuid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub sound: PathBuf,
    pub destination: Destination,
}

impl Kept {
    /// `name` is that of the sound file, which must not exist yet.
    pub fn create(folder: &Path, name: &str, destination: Destination) -> io::Result<(Self, fs::File)> {
        fs::create_dir_all(folder)?;
        let kept = Self { sound: folder.join(name), destination };
        let file = fs::File::create_new(&kept.sound)?;
        kept.write_info()?;
        Ok((kept, file))
    }

    /// The note has another name now.
    pub fn write_info(&self) -> io::Result<()> {
        fs::write(self.info(), serde_json::to_vec(&self.destination)?)
    }

    /// Whether anything was recorded.
    pub fn has_sound(&self) -> bool {
        self.sound.metadata().is_ok_and(|file| file.len() > EMPTY)
    }

    pub fn remove(&self) {
        for file in [&self.sound, &self.info()] {
            if let Err(error) = fs::remove_file(file) {
                tracing::warn!("{} stays: {error}", file.display());
            }
        }
    }

    fn info(&self) -> PathBuf {
        self.sound.with_extension("json")
    }

    /// What a crash left behind, the oldest first.
    pub fn all(folder: &Path) -> Vec<Self> {
        let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
        let sounds =
            entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|e| e == "ogg"));
        let mut all: Vec<_> = sounds
            .filter_map(|sound| {
                let info = fs::read(sound.with_extension("json")).ok()?;
                Some(Self { destination: serde_json::from_slice(&info).ok()?, sound })
            })
            .collect();
        all.sort_by(|a, b| a.sound.cmp(&b.sound));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_is_found_again_with_its_note() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().join("recordings");
        assert!(Kept::all(&folder).is_empty());
        let destination = Destination { note: "/a/Note.md".into(), workspace: Uuid::new_v4() };
        let (mut kept, _) = Kept::create(&folder, "Recording 2.ogg", destination.clone()).unwrap();
        assert!(Kept::create(&folder, "Recording 2.ogg", destination.clone()).is_err());
        let (first, _) = Kept::create(&folder, "Recording 1.ogg", destination).unwrap();
        kept.destination.note = "/a/Other.md".into();
        kept.write_info().unwrap();
        assert_eq!(Kept::all(&folder), [first.clone(), kept.clone()]);
        assert!(!kept.has_sound());
        kept.remove();
        assert_eq!(Kept::all(&folder), [first]);
    }
}
