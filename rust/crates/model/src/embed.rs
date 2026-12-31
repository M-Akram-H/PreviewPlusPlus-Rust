//! What a note does with other files: show them, or only link to them.
//!
//! Swift: MarkdownFileEmbed.swift, isEmbeddableFile and isKnownAttachment in WorkspaceLinkParser.swift

use crate::document::{DocumentKind, extension_of, is_binary};

/// What `![[file]]` stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Embed {
    Picture,
    Pdf,
    Sound,
    Video,
    /// Another note, or a part of one.
    Note,
    /// Nothing that a note can show. It is a link.
    Link,
}

const SOUND: &[&str] = &["aac", "aif", "aiff", "flac", "m4a", "mp3", "oga", "ogg", "opus", "wav", "wma"];
const VIDEO: &[&str] = &["avi", "flv", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "ogv", "webm", "wmv"];
/// The binary files that do something when they are opened. No link in a note may lead to one.
const PROGRAMS: &[&str] = &[
    "a", "apk", "app", "appimage", "bin", "class", "deb", "dll", "dylib", "elf", "exe", "jar", "ko", "lib", "msi", "o",
    "pdb", "pkg", "pyc", "pyd", "pyo", "rpm", "so", "sys", "war", "wasm", "whl",
];

impl Embed {
    /// `path` is the target without what follows its `#`. Without a path, a part of the same note is meant.
    pub fn of(path: &str, is_wikilink: bool) -> Self {
        let extension = extension_of(path).unwrap_or_default().to_lowercase();
        let is_one_of = |all: &[&str]| all.contains(&extension.as_str());
        if is_one_of(SOUND) {
            return Self::Sound;
        }
        if is_one_of(VIDEO) {
            return Self::Video;
        }
        match DocumentKind::detect(path) {
            Some(DocumentKind::Image) => Self::Picture,
            Some(DocumentKind::Pdf) => Self::Pdf,
            Some(DocumentKind::Markdown) => Self::Note,
            // `[[Version 1.2]]` has no ending, only a dot in its name.
            None if is_wikilink && !is_binary(path) => Self::Note,
            _ => Self::Link,
        }
    }

    /// Whether a file is shown in a note that it is dropped into. All others are linked to.
    pub fn is_shown(path: &str) -> bool {
        matches!(Self::of(path, false), Self::Picture | Self::Pdf | Self::Sound | Self::Video)
    }

    /// Pictures can stand in a line of text. All others that are shown get a line of their own.
    pub fn needs_a_line(path: &str) -> bool {
        Self::is_shown(path) && Self::of(path, false) != Self::Picture
    }
}

/// Whether notes can link by its name to a file that the app has no view for, such as a Word document or a recording.
pub fn is_attachment(path: &str) -> bool {
    let extension = extension_of(path).unwrap_or_default().to_lowercase();
    is_binary(path) && !PROGRAMS.contains(&extension.as_str())
}

/// Whether a link may open the file in the app that belongs to it. A link in a note from someone else must never start
/// a program, so only documents, sound, video and the like are opened. Others are shown in the file manager.
///
/// Swift: OutsideFileAction in WorkspaceSessionController+LinkedNotes.swift
pub fn opens_elsewhere(path: &str) -> bool {
    const DOCUMENTS: &[&str] =
        &["doc", "docx", "key", "numbers", "odp", "ods", "odt", "pages", "ppt", "pptx", "rtfd", "xls", "xlsx", "zip"];
    let extension = extension_of(path).unwrap_or_default().to_lowercase();
    [DOCUMENTS, SOUND, VIDEO].iter().any(|all| all.contains(&extension.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_shown_in_notes_by_what_they_are() {
        for (path, is_wikilink, embed) in [
            ("a/Chart.PNG", true, Embed::Picture),
            ("slides.pdf", false, Embed::Pdf),
            ("song.mp3", true, Embed::Sound),
            ("clip.MP4", false, Embed::Video),
            ("Vectors", true, Embed::Note),
            ("Version 1.2", true, Embed::Note),
            ("Version 1.2", false, Embed::Link),
            ("", true, Embed::Note),
            ("Letter.docx", true, Embed::Link),
            ("main.py", true, Embed::Link),
            ("index.ts", true, Embed::Link),
        ] {
            assert_eq!(Embed::of(path, is_wikilink), embed, "{path}");
        }
        assert!(Embed::is_shown("a.mov") && Embed::needs_a_line("a.pdf") && !Embed::needs_a_line("a.png"));
        assert!(!Embed::is_shown("Note.md"));
    }

    #[test]
    fn links_never_start_programs() {
        assert!(is_attachment("Letter.docx") && is_attachment("song.mp3") && is_attachment("data.sqlite3"));
        for program in ["setup.exe", "tool.AppImage", "app.jar", "run.sh", "x.desktop", "a.msi", "b.bat"] {
            assert!(!opens_elsewhere(program) && !is_attachment(program), "{program}");
        }
        assert!(opens_elsewhere("Letter.docx") && !opens_elsewhere("data.sqlite3"));
        // Everything that plays is a file with no text in it.
        assert!(SOUND.iter().chain(VIDEO).all(|extension| is_binary(&format!("a.{extension}"))));
        assert!(PROGRAMS.iter().all(|extension| is_binary(&format!("a.{extension}"))));
    }
}
