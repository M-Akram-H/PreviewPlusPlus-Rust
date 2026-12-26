//! The words of every page of a PDF, chapter of a book, or of a picture.

use super::{Documents, recognizing::text_of};
use crate::projects::Project;
use epub::EpubFile;
use library::{read_bytes, version_of};
use model::document::{DocumentKind, FileVersion};
use pdf::PdfFile;
use std::{
    path::Path,
    sync::{Arc, OnceLock},
};

/// What is remembered about a file.
#[derive(Debug, Default)]
pub struct KnownText {
    /// Scans have none until somebody has read them.
    sections: Vec<OnceLock<String>>,
    /// The book's own names for its chapters.
    names: Vec<Option<String>>,
    /// Some PDFs do not want their text to be copied.
    pub can_copy: bool,
    /// Under which the text of the scans is kept.
    version: FileVersion,
}

impl KnownText {
    /// The words, one page or chapter after the other. `None` is a scan that nobody has read yet.
    pub fn sections(&self) -> impl Iterator<Item = Option<&str>> {
        self.sections.iter().map(|text| text.get().map(String::as_str))
    }

    pub fn name(&self, chapter: usize) -> Option<&str> {
        self.names.get(chapter)?.as_deref()
    }

    /// About how many bytes this takes.
    pub fn size(&self) -> usize {
        // As much as there usually is on a page.
        const SCAN: usize = 2000;
        self.sections.iter().map(|text| text.get().map_or(SCAN, String::len) + 40).sum()
    }
}

impl Documents {
    pub fn sections(&self, project: &Project, path: &str, kind: DocumentKind) -> Arc<KnownText> {
        let Ok(real) = project.folder.existing(path) else { return Arc::default() };
        let known = self.texts.get(&real, || read(project, path, &real, kind).unwrap_or_default()).unwrap_or_default();
        // Scans may have been recognised since the file was read.
        for (page, text) in known.sections.iter().enumerate().filter(|(_, text)| text.get().is_none()) {
            if let Some(lines) = self.recognized.load(&known.version, page) {
                let _ = text.set(text_of(&lines));
            }
        }
        known
    }

    /// The same without telling scans from empty pages.
    pub(super) fn texts(&self, project: &Project, path: &str, kind: DocumentKind) -> Vec<String> {
        self.sections(project, path, kind).sections().map(|text| text.unwrap_or_default().to_owned()).collect()
    }
}

fn read(project: &Project, path: &str, real: &Path, kind: DocumentKind) -> Option<KnownText> {
    if kind == DocumentKind::Epub {
        let mut book = EpubFile::open(real).ok()?;
        let texts = (0..book.book.chapters.len()).map(|chapter| book.chapter_text(chapter).unwrap_or_default().into());
        let sections = texts.collect();
        let names = book.book.chapters.into_iter().map(|chapter| chapter.name).collect();
        return Some(KnownText { sections, names, can_copy: true, ..KnownText::default() });
    }
    let bytes = read_bytes(&project.folder, path).ok()?;
    let version = version_of(&bytes);
    if kind == DocumentKind::Image {
        return Some(KnownText { sections: vec![OnceLock::new()], can_copy: true, version, ..KnownText::default() });
    }
    let file = PdfFile::open(Arc::new(bytes)).ok()?;
    let page = |page| {
        let text = text_of(&file.text(page).unwrap_or_default());
        if text.trim().is_empty() { OnceLock::new() } else { text.into() }
    };
    let sections = (0..file.page_count()).map(page).collect();
    Some(KnownText { sections, can_copy: file.allows_copying(), version, ..KnownText::default() })
}
