//! Sound that is being recorded into a note.

use crate::file::file_name;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// What every window shows of the recording.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recording {
    /// The window that listens to the microphone.
    pub window: Uuid,
    /// The absolute path of the note.
    pub note: String,
    /// How long it is by now.
    pub milliseconds: u64,
    pub is_paused: bool,
}

impl Recording {
    pub fn note_name(&self) -> &str {
        file_name(&self.note)
    }
}

/// Where a new recording goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewRecording {
    pub window: Uuid,
    pub workspace: Uuid,
    /// The note, as the workspace knows it.
    pub path: String,
    /// The name of the file. Only the window knows what time it is where the user is.
    pub name: String,
}

/// What another window than the recording one wants from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordingWish {
    Pause,
    Resume,
    Stop,
}

/// `4:05`, or `1:02:09` after an hour (Swift: RecordingTranscript.time).
pub fn clock(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_is_as_short_as_possible() {
        assert_eq!([0, 9_999, 65_000, 3_729_000].map(clock), ["0:00", "0:09", "1:05", "1:02:09"]);
    }
}
