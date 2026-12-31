//! Sound that is recorded into a note. There is one recording for the whole app, as there is one microphone, so a
//! lecture goes on while its note or tab is closed.
//!
//! A window listens to the microphone, packs the sound and sends it in small pieces. They go to the end of a file in
//! the app's own folder right away, so nothing is lost if the app ends before the recording does. In the end the file
//! goes to where the attachments of the note are, and the note shows it in its last line.
//!
//! Swift: NoteRecorder.swift

mod kept;
mod ogg;

use crate::{
    App,
    error::{AppError, Result},
};
use kept::{Destination, Kept};
use library::{LibraryError, create_folder, path_text};
use model::{
    app::ErrorCode,
    event::ServerEvent,
    file::{below, file_name, parent_of},
    recording::{NewRecording, Recording, RecordingWish},
};
use ogg::OggOpus;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};
use uuid::Uuid;

/// A change of the note at the same moment is tried again.
const ATTEMPTS: usize = 5;

pub struct Recordings {
    folder: PathBuf,
    now: Mutex<Option<Running>>,
}

struct Running {
    window: Uuid,
    kept: Kept,
    sound: OggOpus<fs::File>,
    /// The number of the last piece that came.
    piece: usize,
    is_paused: bool,
}

impl Running {
    fn state(&self) -> Recording {
        Recording {
            window: self.window,
            note: self.kept.destination.note.clone(),
            milliseconds: self.sound.milliseconds(),
            is_paused: self.is_paused,
        }
    }
}

impl Recordings {
    pub fn new(data: &Path) -> Self {
        Self { folder: data.join("recordings"), now: Mutex::default() }
    }

    fn now(&self) -> MutexGuard<'_, Option<Running>> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn state(&self) -> Option<Recording> {
        self.now().as_ref().map(Running::state)
    }

    /// Adds a piece of sound: packets, each with its size in front. A piece that comes again after a broken connection
    /// is known already.
    pub fn add(&self, window: Uuid, piece: usize, sound: &[u8]) -> Result<()> {
        let mut now = self.now();
        let running = now.as_mut().filter(|running| running.window == window).ok_or_else(not_recording)?;
        if piece <= running.piece {
            return Ok(());
        }
        let packets = packets(sound).ok_or_else(|| AppError::new(ErrorCode::Invalid, "This is no sound."))?;
        running.sound.write(&packets).map_err(LibraryError::from)?;
        running.piece = piece;
        Ok(())
    }

    /// Whether this window listens to the microphone.
    fn belongs_to(&self, window: Uuid) -> bool {
        self.now().as_ref().is_some_and(|running| running.window == window)
    }
}

fn not_recording() -> AppError {
    AppError::new(ErrorCode::NotFound, "Nothing is being recorded.")
}

fn packets(mut sound: &[u8]) -> Option<Vec<&[u8]>> {
    let mut packets = Vec::new();
    while let Some((size, rest)) = sound.split_first_chunk::<2>() {
        let (packet, rest) = rest.split_at_checked(usize::from(u16::from_le_bytes(*size)))?;
        packets.push(packet);
        sound = rest;
    }
    sound.is_empty().then_some(packets)
}

impl App {
    pub(crate) fn start_recording(&self, new: &NewRecording) -> Result<()> {
        let project = self.projects.get(&self.store, new.workspace)?;
        let note = path_text(project.folder.existing(&new.path)?);
        library::check_name(&new.name)?;
        let mut now = self.recordings.now();
        if now.is_some() {
            return Err(AppError::new(ErrorCode::Invalid, "Something is being recorded already."));
        }
        let destination = Destination { note, workspace: new.workspace };
        let begin = || {
            let (kept, file) = Kept::create(&self.recordings.folder, &format!("{}.ogg", new.name), destination)?;
            let sound = OggOpus::new(file)?;
            Ok::<_, std::io::Error>(Running { window: new.window, kept, sound, piece: 0, is_paused: false })
        };
        *now = Some(begin().map_err(LibraryError::from)?);
        drop(now);
        self.recording_changed();
        Ok(())
    }

    /// The window has stopped listening for a while, or goes on.
    pub(crate) fn pause_recording(&self, window: Uuid, is_paused: bool) -> Result<()> {
        let mut now = self.recordings.now();
        now.as_mut().filter(|running| running.window == window).ok_or_else(not_recording)?.is_paused = is_paused;
        drop(now);
        self.recording_changed();
        Ok(())
    }

    /// Another window wants something from the recording. If the one that records is gone, only stopping makes sense.
    pub(crate) fn wish_for_recording(&self, wish: RecordingWish) -> Result<()> {
        let window = self.recordings.state().ok_or_else(not_recording)?.window;
        if self.windows.is_listening(window) {
            self.announce(ServerEvent::RecordingWanted { window, wish });
        } else {
            self.end_recording();
        }
        Ok(())
    }

    /// Ends the recording and puts it into its note. Without one, nothing happens.
    pub fn end_recording(&self) {
        let Some(running) = self.recordings.now().take() else { return };
        self.recording_changed();
        if let Err(error) = running.sound.finish() {
            tracing::warn!("The end of the recording is missing: {error}");
        }
        self.put_away(&running.kept);
    }

    /// Nobody listens to the microphone any more once its window is closed.
    pub(crate) fn end_recording_of(&self, window: Uuid) {
        if self.recordings.belongs_to(window) {
            self.end_recording();
        }
    }

    /// Puts recordings into their notes that a crash cut off.
    pub fn recover_recordings(&self) {
        for kept in Kept::all(&self.recordings.folder) {
            if self.recordings.now().as_ref().is_none_or(|running| running.kept.sound != kept.sound) {
                self.put_away(&kept);
            }
        }
    }

    /// A file or folder has another path now. The note of the recording may be in there.
    pub(crate) fn recording_moved(&self, from: &str, to: &str) {
        let mut now = self.recordings.now();
        let Some(running) = now.as_mut() else { return };
        let Some(rest) = below(&running.kept.destination.note, from) else { return };
        running.kept.destination.note = format!("{to}{rest}");
        if let Err(error) = running.kept.write_info() {
            tracing::warn!("After a crash, the recording would not find its note: {error}");
        }
        drop(now);
        self.recording_changed();
    }

    fn recording_changed(&self) {
        self.announce(ServerEvent::RecordingChanged { recording: self.recordings.state() });
    }

    fn put_away(&self, kept: &Kept) {
        let message = if kept.has_sound() {
            self.put_into_note(kept)
        } else {
            kept.remove();
            "Nothing was recorded.".to_owned()
        };
        self.deliver(ServerEvent::Said { window: self.windows.last_used(), message });
    }

    /// Returns what became of it. The recording must not be lost with its note.
    fn put_into_note(&self, kept: &Kept) -> String {
        let note = &kept.destination.note;
        let has_folder = Path::new(parent_of(note)).is_dir();
        let saved = if has_folder { self.save_beside(kept) } else { Err(LibraryError::NotFound.into()) };
        let (workspace_path, link) = match saved {
            Ok(saved) => saved,
            Err(error) => {
                tracing::warn!("The recording does not get to its note: {error:?}");
                return save_in_downloads(kept);
            }
        };
        let is_in_note = self.append_to_note(&kept.destination, &link);
        kept.remove();
        match is_in_note {
            Ok(()) => format!("Recording added to the end of “{}”.", file_name(note)),
            Err(error) => {
                tracing::warn!("The recording is not in its note: {error:?}");
                not_in_note(file_name(parent_of(&workspace_path)), file_name(&workspace_path))
            }
        }
    }

    /// Copies the sound to where the attachments of the note are. Returns the absolute path, and how the note shows it.
    fn save_beside(&self, kept: &Kept) -> Result<(String, String)> {
        let Destination { note, workspace } = &kept.destination;
        let place = self.store.workspace(*workspace)?.ok_or(LibraryError::NotFound)?;
        let project = self.projects.get(&self.store, *workspace)?;
        let path = place.local(note);
        let settings = self.store.settings()?.notes;
        let folder = project.attachments_of(&path, &settings);
        if project.folder.existing(&folder).is_err() {
            create_folder(&project.folder, parent_of(&folder), file_name(&folder))?;
        }
        let saved = library::paste(&project.folder, &kept.sound, &folder)?;
        project.touch();
        let link = project.with_index(|index| project.link_to(index, &saved, &path, settings.link_format))?;
        Ok((path_text(project.folder.existing(&saved)?), link))
    }

    fn append_to_note(&self, destination: &Destination, link: &str) -> Result<()> {
        let place = self.store.workspace(destination.workspace)?.ok_or(LibraryError::NotFound)?;
        let project = self.projects.get(&self.store, destination.workspace)?;
        let path = place.local(&destination.note);
        for attempt in 1.. {
            let note = library::read_text(&project.folder, &path)?;
            match library::replace_text(&project.folder, &path, &note.version, &appended(&note.text, link)) {
                Err(LibraryError::Conflict) if attempt < ATTEMPTS => {}
                saved => {
                    saved?;
                    break;
                }
            }
        }
        project.touch();
        Ok(())
    }
}

/// A recording at the end of a note, on lines of its own.
fn appended(note: &str, link: &str) -> String {
    let text = note.trim_end();
    format!("{text}{}{link}\n", if text.is_empty() { "" } else { "\n\n" })
}

fn save_in_downloads(kept: &Kept) -> String {
    let copy = |folder: PathBuf| {
        let folder = library::Folder::open(&folder)?;
        library::paste(&folder, &kept.sound, "")
    };
    match dirs::download_dir().ok_or(LibraryError::NotFound).and_then(copy) {
        Ok(name) => {
            kept.remove();
            not_in_note("Downloads", &name)
        }
        Err(error) => {
            tracing::warn!("The recording stays where it is: {error}");
            "Could not save the recording. Preview++ keeps it and tries again the next time it opens.".to_owned()
        }
    }
}

fn not_in_note(folder: &str, name: &str) -> String {
    format!("The recording could not be added to its note. It is in “{folder}” as “{name}”.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: RecordingTranscriptTests
    #[test]
    fn a_recording_stands_on_its_own_at_the_end() {
        assert_eq!(appended("", "![[a.ogg]]"), "![[a.ogg]]\n");
        assert_eq!(appended("Words \n\n\n", "![[a.ogg]]"), "Words\n\n![[a.ogg]]\n");
    }

    #[test]
    fn packets_come_with_their_sizes() {
        assert_eq!(packets(&[1, 0, 9, 2, 0, 7, 8]).unwrap(), [&[9][..], &[7, 8]]);
        assert_eq!(packets(&[]).unwrap(), Vec::<&[u8]>::new());
        assert!(packets(&[3, 0, 9]).is_none() && packets(&[1]).is_none());
    }
}
