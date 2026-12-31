//! Everything the app's menus offer.
//!
//! One table drives the menus, the shortcuts, the Tools panel, the command list and the guide,
//! so they cannot disagree. Names and shortcuts are those of the macOS app
//! (Swift: PreviewCommands.swift, ShortcutGuideView.swift).
//!
//! * `titles` names the commands, `shortcuts` gives them keys.
//! * `availability` tells when they make sense, `run` does what they say.
//! * `menus` arranges them.

mod availability;
mod keys;
mod menus;
mod run;
mod shortcuts;
mod tag_menu;
mod titles;
mod view;

pub use keys::Keys;
pub use menus::{MENUS, MenuEntry};
pub use tag_menu::TagMenu;
pub use view::{CommandButton, CommandItem, FloatItem};

use crate::{
    api,
    browser::{is_editable, on_window_key},
    notes::Signs,
    pdf::Tool,
    state::{App, Overlay, Screen},
};
use leptos::prelude::*;
use model::{
    ask::AskSite,
    document::StatusTag,
    pdf::PageStyle,
    session::{PdfLayout, SidebarPanel},
    terminal::TerminalPlacement,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    // File
    NewWindow,
    NewSoloWindow,
    NewDocument,
    NewNote,
    /// Opens the note of this day, or makes it.
    DailyNote,
    OpenFile,
    OpenWorkspace,
    /// Copies files from anywhere into the workspace.
    ImportFiles,
    ImportFolder,
    QuickOpen,
    /// The last tab, or the last window if that was closed later.
    ReopenClosed,
    NewGroup,
    ExitGroup,
    Save,
    /// Closes the window once there are no tabs left.
    CloseTab,
    SaveAs,
    ExportPdf,
    ConvertToMarkdown,
    Print,
    Settings,
    CheckForUpdates,
    SignOut,
    // Edit
    Undo,
    Redo,
    Find,
    /// The same, with a second row to replace what is found.
    FindAndReplace,
    FindInWorkspace,
    FindNext,
    FindPrevious,
    // Panes
    /// Hides everything but the document.
    ToggleFocusMode,
    ToggleLeftIsland,
    ToggleRightIsland,
    /// Shows the tools in the right island, or closes it when they are there.
    ToggleTools,
    ToggleTerminal(TerminalPlacement),
    DockTerminal(TerminalPlacement),
    NewTerminalTab,
    /// Lifts the document into a small window that floats, or closes that.
    PictureInPicture,
    Thumbnails,
    Space(SidebarPanel),
    GraphView,
    SplitPane,
    CloseSplitPane,
    // View
    ToggleFullScreen,
    DarkPages,
    ZoomIn,
    ZoomOut,
    FitWidth,
    FitWidthAlias,
    FitHeight,
    FitHeightAlias,
    ActualSize,
    ContentWidth,
    PreviousViewMode,
    NextViewMode,
    ViewMode(PdfLayout),
    Back,
    Forward,
    Tab(u8),
    PreviousTab,
    NextTab,
    /// The tab switcher, and the way back in it. Not in a menu, because it stays while the keys are held.
    SwitchTab,
    SwitchTabBack,
    MoveTabLeft,
    MoveTabRight,
    /// The number of the page becomes a field for another one.
    GoToPage,
    PreviousPage,
    NextPage,
    RotateLeft,
    RotateRight,
    CropPicture,
    Tag(StatusTag),
    DisarmTool,
    /// Asks a chat site about the document.
    Ask(AskSite),
    // PDF Tools
    CopyWithSource,
    Arm(Tool),
    ImportSignature,
    RotatePictureLeft,
    RotatePictureRight,
    ToggleBookmark,
    ExportFlattened,
    ExportRedacted,
    RecognizeText,
    AddPage(PageStyle),
    SlideInPages,
    MergePdf,
    DeletePage,
    // Markdown
    ToggleReadOnly,
    AutoFormat,
    Bold,
    Italic,
    InlineCode,
    /// Puts signs around the selected words.
    PutAround(Signs),
    CodeBlock,
    Checklist,
    InsertTable,
    InsertLink,
    MoveToNewNote,
    /// The heading above the cursor.
    ToggleFold,
    FoldAll,
    PresentSlides,
    RecordAudio,
    UnfoldAll,
    FormulaLibrary,
    DiagramLibrary,
    // Rich text
    Underline,
    ShowFonts,
    TextColor,
    // Help
    Shortcuts,
    Tour,
}

impl Command {
    /// Every command that is in a menu, then those that only have keys.
    pub fn all() -> impl Iterator<Item = Self> {
        let entries = MENUS.iter().flat_map(|menu| menu.entries).flat_map(MenuEntry::commands).copied();
        entries.chain([Self::SwitchTab, Self::SwitchTabBack]).chain((1..=9).map(Self::Tab))
    }

    /// Whether a text field with the cursor in it knows better what to do with the keys.
    const fn yields_to_text(self) -> bool {
        matches!(
            self,
            Self::Undo | Self::Redo | Self::Back | Self::Forward | Self::PreviousPage | Self::NextPage | Self::Save
        )
    }

    /// Whether it makes sense while a palette or dialog is open.
    const fn works_above(self) -> bool {
        matches!(self, Self::QuickOpen | Self::FindInWorkspace | Self::Settings | Self::Shortcuts)
    }
}

/// The few keys of a window that floats.
fn floating_key(app: App, event: &web_sys::KeyboardEvent) {
    const ZOOM: [Command; 3] = [Command::ZoomIn, Command::ZoomOut, Command::FitWidth];
    if Keys::plain("Escape").matches(event) || Command::CloseTab.is_pressed(event) {
        app.close_floating();
    } else if Command::PictureInPicture.is_pressed(event) {
        app.return_to_tab();
    } else if let Some(zoom) = ZOOM.into_iter().find(|command| command.is_pressed(event)) {
        zoom.run(app);
    } else {
        return;
    }
    event.prevent_default();
}

pub fn listen(app: App) {
    on_window_key(move |event| {
        let is_ready = app.screen.get_untracked() == Screen::Ready && !untrack(api::needs_password);
        if !is_ready || event.default_prevented() {
            return;
        }
        if app.is_floating() {
            return floating_key(app, &event);
        }
        if app.switcher_key(&event) || app.steer(&event) {
            return event.prevent_default();
        }
        let Some(command) = Command::all().find(|command| command.is_pressed(&event)) else { return };
        let overlay = app.overlay.get_untracked();
        // Browsers do this by themselves, and better.
        if command == Command::ToggleFullScreen && !untrack(|| app.is_desktop()) {
            return;
        }
        let is_blocked = overlay.is_some() && !command.works_above();
        let is_text = is_editable(event.target()) && command.yields_to_text() && command != Command::Save;
        if is_blocked || is_text || !untrack(|| command.is_available(app)) {
            return;
        }
        event.prevent_default();
        if matches!(command, Command::SwitchTab | Command::SwitchTabBack) {
            return app.step_switcher(command == Command::SwitchTabBack, &event);
        }
        // Pressing the shortcut of an open palette closes it again.
        match (command, overlay) {
            (Command::QuickOpen, Some(Overlay::QuickOpen { .. })) | (Command::Shortcuts, Some(Overlay::Shortcuts)) => {
                app.close_overlay();
            }
            _ => command.run(app),
        }
    });
}
