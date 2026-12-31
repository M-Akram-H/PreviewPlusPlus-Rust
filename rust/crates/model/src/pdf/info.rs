//! What a PDF is made of: pages, chapters and links.

use super::{FormField, Point, Rect};
use crate::document::FileVersion;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PdfInfo {
    pub version: FileVersion,
    pub pages: Vec<PageSize>,
    /// One name per page, like "iv". Empty when the document only counts its pages.
    #[serde(default)]
    pub labels: Vec<String>,
    pub outline: Vec<OutlineItem>,
    /// One for each bookmarked page, in page order. They are in the outline as well.
    #[serde(default)]
    pub bookmarks: Vec<OutlineItem>,
    /// What can be filled in or pressed, from page to page.
    #[serde(default)]
    pub fields: Vec<FormField>,
    #[serde(default)]
    pub rights: PdfRights,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// What the owner of a protected file lets others do with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfRights {
    /// Mark it up and write on it.
    pub can_annotate: bool,
    /// Fill in its forms.
    pub can_fill: bool,
    /// Add, remove, turn and move pages.
    pub can_change_pages: bool,
    pub can_copy: bool,
    /// Whether it has a password, for those who open it or only for its owner.
    pub is_protected: bool,
}

impl Default for PdfRights {
    fn default() -> Self {
        Self { can_annotate: true, can_fill: true, can_change_pages: true, can_copy: true, is_protected: false }
    }
}

impl PdfInfo {
    pub fn is_bookmarked(&self, page: usize) -> bool {
        self.bookmarks.iter().any(|bookmark| bookmark.page == page)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageSize {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutlineItem {
    pub title: String,
    pub page: usize,
    pub level: usize,
}

/// A clickable area, from the file itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageLink {
    pub page: usize,
    pub bounds: Rect,
    pub target: PageLinkTarget,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageLinkTarget {
    Page {
        page: usize,
        /// Where on that page. A link can leave this open, and then it is the page's edge.
        spot: Point,
    },
    Url(String),
}
