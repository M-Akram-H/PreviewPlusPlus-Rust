//! Preferences that apply to every workspace (Swift: AppSettings.swift).

mod appearance;
mod notes;
mod views;

pub use appearance::DocumentAppearance;
pub use notes::{AttachmentFolder, DAILY_FORMAT, LineNumbers, LinkFormat, NoteFont, NoteSettings};
pub use views::{Listed, NoteList, OpenZoom, ViewSettings};

use crate::{
    ask::AskSite, book::BookLook, document::DocumentKind, floating::FloatingSize, pdf::TextBoxSettings,
    terminal::TerminalSettings,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub notes: NoteSettings,
    pub views: ViewSettings,
    pub terminal: TerminalSettings,
    /// How books look that have no look of their own.
    pub book_look: BookLook,
    /// How large the last Picture in Picture was, for each kind of document.
    pub floating: HashMap<DocumentKind, FloatingSize>,
    /// The formats that Quick Open and the search look for.
    pub search_kinds: Vec<DocumentKind>,
    /// Whether new windows offer the workspaces for a few seconds, and ask where files from other
    /// programs belong. Otherwise they are Solo windows at once.
    pub offer_workspaces: bool,
    /// Workspaces in the menu that opens with a right click on the app's icon.
    pub icon_workspaces: Vec<Uuid>,
    /// Asks GitHub once a day whether there is a newer version of the app.
    pub check_for_updates: bool,
    /// Lets the graphics card draw what it can. Without one, or without this, the processor does.
    pub graphics_card: bool,
    pub ask_enabled: bool,
    /// The chat site Ask opens. `None` until one has been chosen.
    pub ask_site: Option<AskSite>,
    /// Width of the freehand pen, in points.
    pub brush_size: f64,
    pub eraser_mode: EraserMode,
    /// Width of the eraser when it rubs out parts, in points.
    pub eraser_size: f64,
    /// What text boxes look like.
    pub text_box: TextBoxSettings,
    /// Whether a new user has not been through the tour yet, nor skipped it.
    pub tour_pending: bool,
}

impl Settings {
    pub const DEFAULT_SEARCH_KINDS: [DocumentKind; 4] =
        [DocumentKind::Pdf, DocumentKind::Markdown, DocumentKind::Code, DocumentKind::Epub];

    /// Ask starts switched off. Its button shows until a first choice is made, then the switch decides.
    pub const fn shows_ask(&self) -> bool {
        self.ask_enabled || self.ask_site.is_none()
    }

    pub fn choose_ask_site(&mut self, site: AskSite) {
        self.ask_site = Some(site);
        self.ask_enabled = true;
    }

    /// Switching Ask on also needs a site to open.
    pub fn enable_ask(&mut self, is_on: bool) {
        self.ask_enabled = is_on;
        self.ask_site.get_or_insert_default();
    }

    /// Puts a workspace into the menu of the app's icon, or takes it out.
    pub fn show_in_icon_menu(&mut self, workspace: Uuid, is_shown: bool) {
        self.icon_workspaces.retain(|other| *other != workspace);
        if is_shown {
            self.icon_workspaces.push(workspace);
        }
    }

    /// The light or dark choice that the theme of new books amounts to.
    pub fn book_appearance(&self) -> DocumentAppearance {
        DocumentAppearance::of_book_theme(self.book_look.theme)
    }

    /// Books get the theme that stands for this. One that amounts to the same already stays.
    ///
    /// Swift: epubDefaultAppearance in AppCoordinator+Settings.swift
    pub fn set_book_appearance(&mut self, appearance: DocumentAppearance) {
        if appearance != self.book_appearance() {
            self.book_look.theme = appearance.book_theme();
            self.book_look.uses_own_styles = false;
        }
    }

    /// Whether the search looks for files of this kind.
    pub fn searches(&self, kind: DocumentKind) -> bool {
        self.search_kinds.contains(&kind)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            notes: NoteSettings::default(),
            views: ViewSettings::default(),
            terminal: TerminalSettings::default(),
            book_look: BookLook::default(),
            floating: HashMap::new(),
            search_kinds: Self::DEFAULT_SEARCH_KINDS.to_vec(),
            offer_workspaces: true,
            icon_workspaces: Vec::new(),
            check_for_updates: true,
            graphics_card: true,
            ask_enabled: false,
            ask_site: None,
            brush_size: 2.5,
            eraser_mode: EraserMode::Stroke,
            eraser_size: 16.0,
            text_box: TextBoxSettings::default(),
            tour_pending: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::Light, Self::System, Self::Dark];

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// What the eraser takes away. Names as in the macOS app (Swift: PDFInkEraser.swift).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EraserMode {
    /// Everything that was drawn in one go.
    #[default]
    Stroke,
    /// Only what it touches.
    Partial,
}

impl EraserMode {
    pub const fn other(self) -> Self {
        match self {
            Self::Stroke => Self::Partial,
            Self::Partial => Self::Stroke,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book;

    /// Swift: testDefaultBookThemeIsSavedAndReachesEveryWindow
    #[test]
    fn light_or_dark_for_books_picks_their_theme() {
        let mut settings = Settings::default();
        assert_eq!(settings.book_appearance(), DocumentAppearance::FollowSystem);
        settings.set_book_appearance(DocumentAppearance::AlwaysDark);
        assert_eq!(settings.book_look.theme, book::Theme::Night);
        settings.book_look.theme = book::Theme::Midnight;
        settings.set_book_appearance(DocumentAppearance::AlwaysDark);
        assert_eq!(settings.book_look.theme, book::Theme::Midnight, "it is dark already");
        settings.set_book_appearance(DocumentAppearance::AlwaysLight);
        assert_eq!((settings.book_look.theme, settings.book_look.uses_own_styles), (book::Theme::Original, false));
    }
}
