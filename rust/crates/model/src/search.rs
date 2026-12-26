//! Searching inside every file of a workspace.

use crate::document::DocumentKind;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, ops::Range};

/// How many matches are listed.
pub const MOST_HITS: usize = 1000;

/// One step of a search. The text of a whole library takes a while, so it comes in parts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchRequest {
    pub query: String,
    pub options: FindOptions,
    /// Leaves out all files of other kinds.
    pub kind: Option<DocumentKind>,
    pub stage: SearchStage,
    /// The number of the file to go on with, from the last answer.
    #[serde(default)]
    pub from: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchStage {
    /// The names of the files.
    Names,
    /// What is in the files of one kind.
    Texts(DocumentKind),
    /// A scan whose text has to be recognised first.
    Scan(Scan),
}

impl SearchStage {
    /// What to ask for, in this order. The scans follow when they are known.
    pub fn all(kind: Option<DocumentKind>) -> Vec<Self> {
        use DocumentKind::{Code, Epub, Image, Json, Markdown, Pdf, Rtf, Text};
        let kinds = [Markdown, Text, Rtf, Json, Code, Epub, Pdf, Image];
        let wanted = kinds.into_iter().filter(|known| kind.is_none_or(|kind| kind == *known));
        [Self::Names].into_iter().chain(wanted.map(Self::Texts)).collect()
    }

    /// Recognising a page takes far longer than reading one, so the files with the fewest of them come first.
    pub fn of_scans(mut scans: Vec<Scan>) -> Vec<Self> {
        let mut pages = HashMap::<String, usize>::new();
        for scan in &scans {
            *pages.entry(scan.path.clone()).or_default() += 1;
        }
        scans.sort_by_key(|scan| pages[&scan.path]);
        scans.into_iter().map(Self::Scan).collect()
    }
}

/// A page without a text of its own, or a picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scan {
    pub path: String,
    pub page: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    pub path: String,
    pub kind: DocumentKind,
    /// `None` is the file as a whole: its name, or the text in a picture.
    pub place: Option<Place>,
    /// The book's own name for the chapter.
    pub chapter: Option<String>,
    pub is_name: bool,
    pub snippet: String,
    /// The match in the snippet, in bytes.
    pub highlight: Range<usize>,
    /// The match in the text of the note or chapter, in bytes.
    pub range: Range<usize>,
    /// How many matches come before it on the same page or in the same chapter.
    pub nth: usize,
    /// Some PDFs do not allow it.
    pub can_copy: bool,
}

impl SearchHit {
    /// The words that were found.
    pub fn matched(&self) -> &str {
        self.snippet.get(self.highlight.clone()).unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchResults {
    pub hits: Vec<SearchHit>,
    /// What could only be searched after its text has been recognised.
    pub scans: Vec<Scan>,
    /// The file to go on with, if there are more. What was found so far can be shown in the meantime.
    pub next: Option<usize>,
}

/// Where in the document a hit is. Counted from zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Line(usize),
    Page(usize),
    Chapter(usize),
}

impl Place {
    /// "Page 3", counted from one the way people do.
    pub fn label(self) -> String {
        match self {
            Self::Line(n) => format!("Line {}", n + 1),
            Self::Page(n) => format!("Page {}", n + 1),
            Self::Chapter(n) => format!("Chapter {}", n + 1),
        }
    }
}

/// How the find bar compares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct FindOptions {
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
    /// Ignores accents and spaces.
    pub relaxed: bool,
}

/// Looks for words in a text that may not be saved yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindRequest {
    pub text: String,
    pub query: String,
    pub options: FindOptions,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_file_is_searched() {
        for kind in DocumentKind::FILES {
            assert!(SearchStage::all(None).contains(&SearchStage::Texts(kind)), "{kind:?}");
            assert_eq!(SearchStage::all(Some(kind)), [SearchStage::Names, SearchStage::Texts(kind)]);
        }
    }

    #[test]
    fn the_files_with_the_fewest_scans_come_first() {
        let scan = |(path, page): (&str, usize)| Scan { path: path.into(), page };
        let scans = [("A.pdf", 0), ("A.pdf", 1), ("B.pdf", 1), ("D.png", 0)].map(scan);
        let ordered = [("B.pdf", 1), ("D.png", 0), ("A.pdf", 0), ("A.pdf", 1)].map(scan);
        assert_eq!(SearchStage::of_scans(scans.to_vec()), ordered.map(SearchStage::Scan));
    }
}
