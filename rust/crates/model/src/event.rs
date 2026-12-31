//! Messages the server pushes to open windows.

use crate::{
    floating::{Floating, Followed},
    moving::{TabWish, WindowPoint},
    recording::{Recording, RecordingWish},
    update::AppUpdate,
    window::LeftWindow,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    /// Files were added, removed, renamed or edited, by this app or any other program.
    FilesChanged { workspace: Uuid, paths: Vec<String> },
    /// A file or folder has another absolute path now. Everything that shows it follows.
    FileMoved { from: String, to: String },
    /// Links in these files lead to the new place of something that was moved. The paths are absolute.
    LinksChanged { files: Vec<String> },
    /// Something was marked in a book, or is no longer. Books are not changed for that, so it is no change of a file.
    BookMarksChanged,
    /// Asks one window to show a workspace or group, because it is the right one for it.
    Show { window: Uuid, place: Uuid },
    /// Asks what a new PDF in this folder should look like. Without a window, the first one does.
    NewPdf { window: Option<Uuid>, folder: String, name: String },
    /// Something that was asked for from outside did not work.
    Problem { message: String },
    /// Something is done that took its time. One window says so, or the first one if there was none.
    Said { window: Option<Uuid>, message: String },
    /// Sound is being recorded into a note, or no longer.
    RecordingChanged { recording: Option<Recording> },
    /// Asks the window that records to do this.
    RecordingWanted { window: Uuid, wish: RecordingWish },
    /// All documents that float in windows of their own.
    FloatingChanged { all: Vec<Floating> },
    /// Asks the window to open something from a floating one that belongs to it.
    Follow { window: Uuid, place: Uuid, followed: Followed },
    /// Asks the window to take in a tab from another one. It was dropped `at` a point, or goes to a certain place among
    /// the tabs.
    TabArrives { window: Uuid, ticket: Uuid, at: Option<WindowPoint>, index: Option<usize> },
    /// Asks the window `from` to send a tab to another one.
    TabWanted(TabWish),
    /// A tab was let go outside of its window. Where that is, only the window under the pointer knows.
    TabInTheAir { from: Uuid, ticket: Uuid },
    /// A tab from another window is held over this one, or no longer over any.
    TabOver { at: Option<WindowPoint> },
    /// Workspaces or groups were added, changed or removed.
    WorkspacesChanged,
    /// Another window changed the settings.
    SettingsChanged {
        /// The one that did, which knows already.
        window: Uuid,
    },
    /// "Reopen Closed Window" has something else to do, or nothing.
    ClosedWindowsChanged,
    /// Nothing means that there is no newer version to talk about.
    UpdateChanged { update: Option<AppUpdate> },
    /// The app has been started again by an update. If the versions are the same, it did not work.
    Updated { from: String, to: String },
    /// The app ended the last time without closing its windows. Asks whether these are to come back.
    LeftOpen { windows: Vec<LeftWindow> },
}
