//! Document formats and study status tags.

use highlight::languages;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    Pdf,
    Markdown,
    Text,
    Rtf,
    Json,
    /// Programs, scripts, settings and every other text that has a format of its own.
    Code,
    Epub,
    Image,
    /// The knowledge graph, which opens in a tab but is not a file.
    Graph,
}

impl DocumentKind {
    /// Every kind that is a file on disk.
    pub const FILES: [Self; 8] =
        [Self::Pdf, Self::Markdown, Self::Text, Self::Rtf, Self::Json, Self::Code, Self::Epub, Self::Image];

    /// Recognises a file by its name. `None` means that the app does not know such files, see [`Self::opens_as`].
    pub fn detect(path: &str) -> Option<Self> {
        let extension = extension_of(path).unwrap_or_default().to_lowercase();
        let kind = Self::FILES.into_iter().find(|kind| kind.extensions().contains(&extension.as_str()));
        let is_code = || languages::of_file(path).is_some_and(|language| language.kind != languages::Kind::Plain);
        match kind {
            // `CMakeLists.txt`
            Some(Self::Text) if is_code() => Some(Self::Code),
            Some(kind) => Some(kind),
            None => languages::of_file(path).map(|_| Self::Code),
        }
    }

    /// What a file is shown as. Files that nobody knows are probably text. `None` for those that are certainly not.
    pub fn opens_as(path: &str) -> Option<Self> {
        Self::detect(path).or_else(|| (!is_binary(path)).then_some(Self::Code))
    }

    /// Whether `name` is all a new file needs. `Lecture 2.5` and `Dr. Smith` still want an ending.
    pub fn is_whole_name(name: &str) -> bool {
        let is_ending = |ending: &str| {
            ending.starts_with(|char: char| char.is_ascii_alphabetic()) && !ending.contains(char::is_whitespace)
        };
        Self::detect(name).is_some() || extension_of(name).is_some_and(is_ending) && Self::opens_as(name).is_some()
    }

    /// The endings of the names of such files. Those of code are the business of [`highlight::languages`].
    pub const fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Pdf => &["pdf"],
            Self::Markdown => &["md", "markdown", "mdown", "mkd"],
            Self::Text => &["txt", "text"],
            Self::Rtf => &["rtf"],
            Self::Json => &["json"],
            Self::Epub => &["epub"],
            Self::Image => &["png", "jpg", "jpeg", "heic", "heif", "tiff", "tif", "gif", "webp", "bmp", "svg"],
            Self::Code | Self::Graph => &[],
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Markdown => "Markdown",
            Self::Text => "Text",
            Self::Rtf => "RTF",
            Self::Json => "JSON",
            Self::Code => "Code",
            Self::Epub => "EPUB",
            Self::Image => "Image",
            Self::Graph => "Graph",
        }
    }

    /// What the search calls all files of this kind.
    pub const fn search_label(self) -> &'static str {
        match self {
            Self::Image => "Images",
            _ => self.label(),
        }
    }

    /// Formats edited in the text editor.
    pub const fn is_editable_text(self) -> bool {
        matches!(self, Self::Markdown | Self::Text | Self::Rtf | Self::Json | Self::Code)
    }
}

pub(crate) fn extension_of(path: &str) -> Option<&str> {
    let name = path.rsplit(['/', '\\']).next()?;
    name.rsplit_once('.').map(|(_, extension)| extension)
}

/// Whether a file is certainly no text.
pub fn is_binary(path: &str) -> bool {
    extension_of(path).is_some_and(|extension| BINARY.contains(&extension.to_lowercase().as_str()))
}

/// The endings of files that are no text, whatever program they belong to.
#[rustfmt::skip]
const BINARY: &[&str] = &[
    // Programs and what they are made of
    "a", "apk", "app", "appimage", "bin", "class", "dll", "dylib", "elf", "exe", "jar", "ko", "lib", "msi", "o",
    "pdb", "pyc", "pyd", "pyo", "so", "sys", "war", "wasm",
    // Archives and disks
    "7z", "br", "bz2", "cab", "deb", "dmg", "gz", "img", "iso", "lz4", "pkg", "rar", "rpm", "tar", "tgz",
    "vhdx", "vmdk", "whl", "xz", "zip", "zst",
    // Sound and video
    "aac", "aif", "aiff", "avi", "flac", "flv", "m4a", "m4v", "mid", "midi", "mkv", "mov", "mp3", "mp4", "mpeg", "mpg",
    "oga", "ogg", "ogv", "opus", "wav", "webm", "wma", "wmv",
    // Documents of other programs
    "accdb", "azw", "azw3", "djvu", "doc", "docx", "dotx", "key", "mdb", "mobi", "numbers", "odg", "odp",
    "ods", "odt", "one", "pages", "ppt", "pptx", "rtfd", "xls", "xlsb", "xlsm", "xlsx",
    // Pictures, fonts and models
    "ai", "avif", "blend", "cr2", "dng", "dwg", "eot", "fbx", "fig", "glb", "icns", "ico", "jxl", "nef", "otf",
    "psd", "raw", "sketch", "ttc", "ttf", "woff", "woff2", "xcf",
    // Data
    "db", "db3", "feather", "gguf", "h5", "hdf5", "idx", "mat", "npy", "npz", "onnx", "parquet", "pickle", "pkl",
    "pt", "pth", "rdata", "rds", "safetensors", "sav", "sqlite3",
];

/// Where a document stands in the user's study workflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusTag {
    Todo,
    Doing,
    Done,
}

impl StatusTag {
    pub const ALL: [Self; 3] = [Self::Todo, Self::Doing, Self::Done];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Todo => "Todo",
            Self::Doing => "Doing",
            Self::Done => "Done",
        }
    }

    /// What file names end in, so that the tag is still there on another computer.
    const fn ending(self) -> &'static str {
        match self {
            Self::Todo => " #todo",
            Self::Doing => " #doing",
            Self::Done => " #done",
        }
    }
}

/// `name` with another tag at the end: "Essay.md" becomes "Essay #todo.md".
pub fn tagged_name(name: &str, before: Option<StatusTag>, tag: Option<StatusTag>) -> String {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => name.split_at(stem.len()),
        _ => (name, ""),
    };
    let stem = before.and_then(|before| stem.strip_suffix(before.ending())).unwrap_or(stem);
    let ending = tag.map_or("", StatusTag::ending);
    let ending = if stem.ends_with(ending) { "" } else { ending };
    format!("{stem}{ending}{extension}")
}

/// The name of a document without its tag, which is how links know it.
pub fn untagged(stem: &str) -> &str {
    StatusTag::ALL
        .iter()
        .find_map(|tag| stem.strip_suffix(tag.ending()))
        .filter(|rest| !rest.is_empty())
        .unwrap_or(stem)
}

/// A fingerprint of a file's content. Edits name the version they were based on,
/// so a change made by another program is never silently overwritten.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FileVersion(pub String);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kinds_by_extension_in_any_case() {
        assert_eq!(DocumentKind::detect("a/Slides.PDF"), Some(DocumentKind::Pdf));
        assert_eq!(DocumentKind::detect("notes.v2.md"), Some(DocumentKind::Markdown));
        assert_eq!(DocumentKind::detect("Photo.HEIC"), Some(DocumentKind::Image));
        assert_eq!(DocumentKind::detect("Lecture.RTF"), Some(DocumentKind::Rtf));
        assert_eq!(DocumentKind::detect("Rich.rtfd"), None);
        assert_eq!(DocumentKind::detect("archive.tar"), None);
        assert_eq!(DocumentKind::detect("folder.pdf/README"), None);
    }

    #[test]
    fn code_is_everything_with_a_language() {
        for name in
            ["main.py", "a/App.TSX", "Makefile", "CMakeLists.txt", "x.ipynb", ".gitignore", "page.html", "a.csv"]
        {
            assert_eq!(DocumentKind::detect(name), Some(DocumentKind::Code), "{name}");
        }
        assert_eq!(DocumentKind::detect("notes.txt"), Some(DocumentKind::Text));
        assert_eq!(DocumentKind::detect("data.json"), Some(DocumentKind::Json));
        assert_eq!(DocumentKind::detect("logo.svg"), Some(DocumentKind::Image));
    }

    #[test]
    fn unknown_files_are_taken_for_text() {
        for name in ["README", "a.klingon", "folder.pdf/README", ".hidden"] {
            assert_eq!(DocumentKind::opens_as(name), Some(DocumentKind::Code), "{name}");
        }
        for name in ["program.exe", "archive.TAR", "song.mp3", "Letter.docx"] {
            assert_eq!(DocumentKind::opens_as(name), None, "{name}");
        }
        assert_eq!(DocumentKind::opens_as("a.pdf"), Some(DocumentKind::Pdf));
        for extension in BINARY {
            assert_eq!(DocumentKind::detect(&format!("a.{extension}")), None, "{extension}");
        }
    }

    #[test]
    fn some_names_need_nothing_more() {
        for name in ["main.py", "Makefile", "a.md", "odd.xyz"] {
            assert!(DocumentKind::is_whole_name(name), "{name}");
        }
        for name in ["Lecture 5", "Lecture 2.5", "Dr. Smith", "End.", "a.docx"] {
            assert!(!DocumentKind::is_whole_name(name), "{name}");
        }
    }

    #[test]
    fn names_end_in_their_tag() {
        use StatusTag::{Doing, Todo};
        assert_eq!(tagged_name("Essay.md", None, Some(Todo)), "Essay #todo.md");
        assert_eq!(tagged_name("Essay #todo.md", Some(Todo), Some(Doing)), "Essay #doing.md");
        assert_eq!(tagged_name("Essay #doing.md", Some(Doing), None), "Essay.md");
        assert_eq!(tagged_name("v1.2 Essay", None, Some(Todo)), "v1 #todo.2 Essay");
        assert_eq!(tagged_name("Essay #todo.md", None, Some(Todo)), "Essay #todo.md", "not twice");
        assert_eq!(tagged_name("Essay #todo.md", None, None), "Essay #todo.md", "someone's own name");
        assert_eq!(
            (untagged("Essay #done"), untagged("Essay #1"), untagged(" #todo")),
            ("Essay", "Essay #1", " #todo")
        );
    }
}
