//! How notes look and where their files go (Swift: MarkdownStyle.swift, AppSettings.swift).

use crate::{
    file::{file_stem, join, parent_of},
    pod::Pod,
    session::ContentWidth,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteSettings {
    pub font: NoteFont,
    /// In CSS pixels.
    pub size: u8,
    /// How wide "Readable" is, in CSS pixels.
    pub readable_width: u16,
    /// Whether a single line break in the text is no line break on the page.
    pub strict_breaks: bool,
    pub check_spelling: bool,
    pub line_numbers: LineNumbers,
    /// Whether keys are commands, as in Vim.
    pub vim: bool,
    /// Shows the file's name above the text.
    pub show_title: bool,
    pub show_breadcrumb: bool,
    /// The pill with the number of words.
    pub show_status: bool,
    /// Where pasted pictures go.
    pub paste_folder: AttachmentFolder,
    /// Where files go that are dropped into a note.
    pub attachment_folder: AttachmentFolder,
    pub custom_folder: String,
    pub link_format: LinkFormat,
    /// Where the note of a day goes. Empty for the workspace's own folder.
    pub daily_folder: String,
    /// What it is called, in the letters that Obsidian uses. A slash makes a folder.
    pub daily_format: String,
    /// The name of a note in the templates folder. Empty for none.
    pub daily_template: String,
    pub templates_folder: String,
    pub content_width: ContentWidth,
    pub render_html: bool,
    /// Shows what a note looks like while it is written.
    pub live_preview: bool,
    /// Lets notes load pictures from the internet. Off keeps rendering fully offline.
    pub remote_images: bool,
    /// Shows the symbols and forms for formulas above notes.
    pub formula_library: bool,
    /// Marks mistakes in formulas.
    pub check_formulas: bool,
    /// Shows the diagrams and their building blocks above notes. Only one of the two libraries is there at a time.
    pub diagram_library: bool,
    pub check_diagrams: bool,
}

impl NoteSettings {
    /// Opens or closes the library of formulas. There is only room for one.
    pub fn show_formula_library(&mut self, is_shown: bool) {
        (self.formula_library, self.diagram_library) = (is_shown, self.diagram_library && !is_shown);
    }

    pub fn show_diagram_library(&mut self, is_shown: bool) {
        (self.diagram_library, self.formula_library) = (is_shown, self.formula_library && !is_shown);
    }

    /// The smallest and the largest text.
    pub const SIZES: (u8, u8) = (12, 24);
    pub const WIDTHS: (u16, u16) = (480, 1100);

    pub fn attachments_of(&self, note: &str, pod: Option<&Pod>) -> String {
        self.attachment_folder.of(note, pod, &self.custom_folder)
    }

    pub fn pasted_into(&self, note: &str, pod: Option<&Pod>) -> String {
        self.paste_folder.of(note, pod, &self.custom_folder)
    }
}

impl Default for NoteSettings {
    fn default() -> Self {
        Self {
            font: NoteFont::System,
            size: 16,
            readable_width: 700,
            strict_breaks: false,
            check_spelling: false,
            line_numbers: LineNumbers::Off,
            vim: false,
            show_title: true,
            show_breadcrumb: true,
            show_status: true,
            paste_folder: AttachmentFolder::DocumentAssets,
            attachment_folder: AttachmentFolder::Root,
            custom_folder: DEFAULT_FOLDER.into(),
            link_format: LinkFormat::Wikilink,
            daily_folder: String::new(),
            daily_format: DAILY_FORMAT.into(),
            daily_template: String::new(),
            templates_folder: "Templates".into(),
            content_width: ContentWidth::Readable,
            render_html: true,
            live_preview: true,
            remote_images: false,
            formula_library: false,
            check_formulas: true,
            diagram_library: false,
            check_diagrams: true,
        }
    }
}

const DEFAULT_FOLDER: &str = "attachments";
/// A day, as it sorts well.
pub const DAILY_FORMAT: &str = "YYYY-MM-DD";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteFont {
    #[default]
    System,
    /// The macOS app has "New York" here, which only exists on a Mac.
    Serif,
    Monospace,
}

impl NoteFont {
    pub const ALL: [Self; 3] = [Self::System, Self::Serif, Self::Monospace];

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Serif => "Serif",
            Self::Monospace => "Monospace",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineNumbers {
    #[default]
    Off,
    Absolute,
    /// The current line has its own number, the others count from it.
    Hybrid,
}

impl LineNumbers {
    pub const ALL: [Self; 3] = [Self::Off, Self::Absolute, Self::Hybrid];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Absolute => "Absolute",
            Self::Hybrid => "Hybrid",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentFolder {
    Root,
    Custom,
    SameAsNote,
    AssetsSubfolder,
    DocumentAssets,
}

impl AttachmentFolder {
    /// The choices for files that are dropped into a note.
    pub const ATTACHMENTS: [Self; 3] = [Self::Root, Self::Custom, Self::SameAsNote];
    /// The choices for pasted pictures.
    pub const PASTED: [Self; 3] = [Self::SameAsNote, Self::AssetsSubfolder, Self::DocumentAssets];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Root => "Workspace root (attachments/)",
            Self::Custom => "Custom folder in workspace",
            Self::SameAsNote => "Same folder as document",
            Self::AssetsSubfolder => "assets/ subfolder",
            Self::DocumentAssets => "<document name>.assets/ subfolder",
        }
    }

    /// The folder for the files of the note at `note`, relative to the workspace. If the note is in a Pod, then so are
    /// its files, because it cannot link out of there.
    fn of(self, note: &str, pod: Option<&Pod>, custom: &str) -> String {
        let parent = parent_of(note);
        let top = |name: &str| join(pod.map_or("", |pod| &pod.folder), name);
        match self {
            Self::Root => top(DEFAULT_FOLDER),
            Self::Custom => {
                // The name is typed by hand. It must not lead out of the workspace or into a hidden folder.
                let name = custom.trim().replace(['/', '\\', ':'], "-");
                let name = name.trim_start_matches('.');
                top(if name.is_empty() { DEFAULT_FOLDER } else { name })
            }
            Self::SameAsNote => parent.to_owned(),
            Self::AssetsSubfolder => join(parent, "assets"),
            Self::DocumentAssets => join(parent, &format!("{}.assets", file_stem(note))),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkFormat {
    #[default]
    Wikilink,
    Markdown,
}

impl LinkFormat {
    pub const ALL: [Self; 2] = [Self::Wikilink, Self::Markdown];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Wikilink => "Wikilink (![[file.png]])",
            Self::Markdown => "Markdown (![](path))",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachments_have_their_place() {
        let folder = |folder: AttachmentFolder, custom| folder.of("Week 1/Rings.md", None, custom);
        assert_eq!(folder(AttachmentFolder::Root, ""), "attachments");
        assert_eq!(folder(AttachmentFolder::Custom, " Pictures "), "Pictures");
        assert_eq!(folder(AttachmentFolder::Custom, "../../etc"), "-..-etc");
        assert_eq!(folder(AttachmentFolder::Custom, " "), "attachments");
        assert_eq!(folder(AttachmentFolder::SameAsNote, ""), "Week 1");
        assert_eq!(folder(AttachmentFolder::AssetsSubfolder, ""), "Week 1/assets");
        assert_eq!(folder(AttachmentFolder::DocumentAssets, ""), "Week 1/Rings.assets");
        assert_eq!(AttachmentFolder::DocumentAssets.of("Rings.md", None, ""), "Rings.assets");

        let books = Pod { name: "Books".into(), folder: "/books".into() };
        let folder = |folder: AttachmentFolder| folder.of("/books/Week 1/Rings.md", Some(&books), "Pictures");
        assert_eq!(folder(AttachmentFolder::Root), "/books/attachments");
        assert_eq!(folder(AttachmentFolder::Custom), "/books/Pictures");
        assert_eq!(folder(AttachmentFolder::DocumentAssets), "/books/Week 1/Rings.assets");
    }
}
