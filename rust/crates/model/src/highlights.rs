//! The highlights and notes from all PDFs and books of a workspace (Swift: WorkspaceHighlights.swift).

use crate::{
    book::MarkKind,
    document::DocumentKind,
    pdf::{AnnotationShape, InkColor, MarkupStyle},
    search::Place,
    settings::Listed,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Something that was marked or written, with words that can be searched and quoted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Highlight {
    /// The same one after the file has been read again, so that it stays selected.
    pub id: String,
    pub kind: HighlightKind,
    /// The page or the chapter.
    pub place: Place,
    /// The book's own name for the chapter.
    pub chapter: Option<String>,
    pub excerpt: String,
    pub color: InkColor,
    /// Which mark it is in a book.
    pub mark: Option<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HighlightKind {
    Bookmark,
    Highlight,
    Underline,
    Strikethrough,
    StickyNote,
    TextBox,
    /// In a book.
    Note,
}

impl HighlightKind {
    /// Links, drawings, pictures and shapes stay out: they have no words to search or quote.
    pub const fn of(shape: &AnnotationShape) -> Option<Self> {
        match shape {
            AnnotationShape::Markup { style: MarkupStyle::Highlight, .. } => Some(Self::Highlight),
            AnnotationShape::Markup { style: MarkupStyle::Underline, .. } => Some(Self::Underline),
            AnnotationShape::Markup { style: MarkupStyle::Strikethrough, .. } => Some(Self::Strikethrough),
            AnnotationShape::Note { .. } => Some(Self::StickyNote),
            AnnotationShape::TextBox { .. } => Some(Self::TextBox),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Bookmark => "Bookmark",
            Self::Highlight => "Highlight",
            Self::Underline => "Underline",
            Self::Strikethrough => "Strikethrough",
            Self::StickyNote => "Sticky Note",
            Self::TextBox => "Text Box",
            Self::Note => "Note",
        }
    }

    /// Whether the settings let the left island list it.
    pub const fn is_listed(self, listed: Listed) -> bool {
        match self {
            Self::Bookmark => listed.bookmarks,
            Self::Highlight | Self::Underline | Self::Strikethrough => listed.highlights,
            Self::StickyNote | Self::Note => listed.notes,
            Self::TextBox => listed.text_boxes,
        }
    }
}

impl From<MarkKind> for HighlightKind {
    fn from(kind: MarkKind) -> Self {
        match kind {
            MarkKind::Highlight => Self::Highlight,
            MarkKind::Underline => Self::Underline,
            MarkKind::Strikethrough => Self::Strikethrough,
            MarkKind::Note => Self::Note,
            MarkKind::Bookmark => Self::Bookmark,
        }
    }
}

/// A file that has highlights or notes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HighlightedFile {
    pub path: String,
    pub kind: DocumentKind,
    /// Some PDFs do not allow it. Their words are shown but never copied.
    pub can_copy: bool,
    pub highlights: Vec<Highlight>,
}

/// Reading a whole library takes a while, so the list comes in parts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HighlightPart {
    pub files: Vec<HighlightedFile>,
    /// How many files are locked or cannot be read.
    pub skipped: usize,
    /// How many files are kept by a cloud service and not on this computer.
    pub not_here: usize,
    /// Where the next part starts, if this was not the last one.
    pub next: Option<usize>,
}
