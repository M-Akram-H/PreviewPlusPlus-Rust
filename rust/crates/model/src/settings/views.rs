//! What a workspace and a document look like when they are opened (Swift: AppSettings.swift).

use super::DocumentAppearance;
use crate::{
    document::DocumentKind,
    pdf::AnnotationShape,
    session::{MarkdownMode, PdfLayout, SidebarPanel, Zoom},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSettings {
    pub show_left: bool,
    pub show_right: bool,
    /// Whether PDFs have their pages beside them.
    pub show_thumbnails: bool,
    /// Spaces the left island does not offer.
    pub hidden_spaces: Vec<SidebarPanel>,
    /// The first space of a workspace.
    pub space: SidebarPanel,
    /// The first space of a document that was opened without its folder.
    pub solo_space: SidebarPanel,
    pub markdown_mode: MarkdownMode,
    pub pdf_layout: PdfLayout,
    /// The colour of PDF pages that nobody has chosen a colour for.
    pub pdf_pages: DocumentAppearance,
    pub markdown_appearance: DocumentAppearance,
    /// For every other text: plain, rich, JSON and code.
    pub text_appearance: DocumentAppearance,
    /// What is around a picture.
    pub image_appearance: DocumentAppearance,
    pub portrait_zoom: OpenZoom,
    pub landscape_zoom: OpenZoom,
    pub listed: Listed,
    /// Whether "Highlights & Notes" lists those of all files. It is what was chosen last.
    pub all_highlights: bool,
    /// What is open below the tools for a note.
    pub open_lists: Vec<NoteList>,
}

/// What the right island lists for a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteList {
    /// Notes that link here.
    Linked,
    /// Where its own links lead.
    Outgoing,
    /// Where it is named without a link.
    Unlinked,
    Tags,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            show_left: true,
            show_right: false,
            show_thumbnails: false,
            hidden_spaces: Vec::new(),
            space: SidebarPanel::Files,
            solo_space: SidebarPanel::Sections,
            markdown_mode: MarkdownMode::Edit,
            pdf_layout: PdfLayout::Continuous,
            pdf_pages: DocumentAppearance::AlwaysLight,
            markdown_appearance: DocumentAppearance::FollowSystem,
            text_appearance: DocumentAppearance::FollowSystem,
            image_appearance: DocumentAppearance::FollowSystem,
            portrait_zoom: OpenZoom::FitHeight,
            landscape_zoom: OpenZoom::FitHeight,
            listed: Listed::default(),
            all_highlights: false,
            open_lists: vec![NoteList::Linked],
        }
    }
}

impl ViewSettings {
    pub fn is_visible(&self, space: SidebarPanel) -> bool {
        !self.hidden_spaces.contains(&space)
    }

    /// `wanted`, or the first space that is not hidden. `None` when all are.
    pub fn visible_space(&self, wanted: SidebarPanel) -> Option<SidebarPanel> {
        std::iter::once(wanted).chain(SidebarPanel::ALL).find(|space| self.is_visible(*space))
    }

    pub fn set_visible(&mut self, space: SidebarPanel, is_visible: bool) {
        self.hidden_spaces.retain(|hidden| *hidden != space);
        if !is_visible {
            self.hidden_spaces.push(space);
        }
    }

    /// The light or dark that documents of this kind are fixed to: `Some(true)` is dark, `None` follows the app.
    /// The pages of PDFs and books have a choice of their own for each document.
    pub fn fixed_appearance(&self, kind: DocumentKind) -> Option<bool> {
        match kind {
            DocumentKind::Markdown => self.markdown_appearance.fixed(),
            DocumentKind::Image => self.image_appearance.fixed(),
            kind if kind.is_editable_text() => self.text_appearance.fixed(),
            _ => None,
        }
    }
}

/// How large a PDF is shown when it is opened for the first time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenZoom {
    #[default]
    FitHeight,
    FitWidth,
    OneHundredPercent,
    /// As large as on paper.
    OriginalSize,
}

impl OpenZoom {
    pub const ALL: [Self; 4] = [Self::FitHeight, Self::FitWidth, Self::OneHundredPercent, Self::OriginalSize];

    pub const fn label(self) -> &'static str {
        match self {
            Self::FitHeight => "Fit Height",
            Self::FitWidth => "Fit Width",
            Self::OneHundredPercent => "100%",
            Self::OriginalSize => "Original Size",
        }
    }

    pub const fn zoom(self) -> Zoom {
        match self {
            Self::FitHeight => Zoom::FitPage,
            Self::FitWidth => Zoom::FitWidth,
            Self::OneHundredPercent => Zoom::Scale(1.0),
            // A PDF counts 72 points per inch, a browser 96 pixels.
            Self::OriginalSize => Zoom::Scale(96.0 / 72.0),
        }
    }
}

/// What "Highlights & Notes" and "Outline & Tasks" list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Listed {
    pub bookmarks: bool,
    pub highlights: bool,
    pub notes: bool,
    pub text_boxes: bool,
    /// Links to other documents and places.
    pub links: bool,
    /// Links to the internet.
    pub hyperlinks: bool,
    pub other: bool,
}

impl Default for Listed {
    fn default() -> Self {
        Self {
            bookmarks: true,
            highlights: true,
            notes: true,
            text_boxes: true,
            links: true,
            hyperlinks: true,
            other: true,
        }
    }
}

impl Listed {
    pub const fn shows(self, shape: &AnnotationShape) -> bool {
        match shape {
            AnnotationShape::Markup { .. } => self.highlights,
            AnnotationShape::Note { .. } => self.notes,
            AnnotationShape::TextBox { .. } => self.text_boxes,
            _ => self.other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: testEachSettingChangesItsOwnKindOfDocumentAndNoOther
    #[test]
    fn each_appearance_is_for_its_own_kind_of_document() {
        use DocumentAppearance::{AlwaysDark, AlwaysLight};
        use DocumentKind::{Code, Epub, Graph, Image, Json, Markdown, Pdf, Rtf, Text};
        let all = [Markdown, Text, Rtf, Json, Code, Image, Pdf, Epub, Graph];
        let dark = |views: &ViewSettings| -> Vec<_> {
            all.into_iter().filter(|kind| views.fixed_appearance(*kind) == Some(true)).collect()
        };
        assert!(all.into_iter().all(|kind| ViewSettings::default().fixed_appearance(kind).is_none()));
        let markdown = ViewSettings { markdown_appearance: AlwaysDark, ..Default::default() };
        assert_eq!(dark(&markdown), [Markdown]);
        let text = ViewSettings { text_appearance: AlwaysDark, ..Default::default() };
        assert_eq!(dark(&text), [Text, Rtf, Json, Code]);
        let image = ViewSettings { image_appearance: AlwaysDark, ..Default::default() };
        assert_eq!(dark(&image), [Image]);
        let light = ViewSettings { markdown_appearance: AlwaysLight, ..Default::default() };
        assert_eq!(light.fixed_appearance(Markdown), Some(false));
    }

    #[test]
    fn a_hidden_space_is_replaced_by_the_first_visible_one() {
        let mut views = ViewSettings::default();
        assert_eq!(views.visible_space(SidebarPanel::Notes), Some(SidebarPanel::Notes));
        views.set_visible(SidebarPanel::Notes, false);
        views.set_visible(SidebarPanel::Files, false);
        assert_eq!(views.visible_space(SidebarPanel::Notes), Some(SidebarPanel::Pages));
        views.set_visible(SidebarPanel::Files, true);
        assert_eq!(views.visible_space(SidebarPanel::Notes), Some(SidebarPanel::Files));
        SidebarPanel::ALL.into_iter().for_each(|space| views.set_visible(space, false));
        assert_eq!(views.visible_space(SidebarPanel::Notes), None);
    }
}
