//! Reads the highlights and notes of all PDFs and books of a workspace
//! (Swift: WorkspaceHighlights.swift, WorkspaceSessionController+WorkspaceHighlights.swift).

use super::{Documents, in_parallel::in_parallel};
use crate::{error::Result, projects::Project};
use epub::EpubFile;
use model::{
    book::MarkKind,
    document::DocumentKind,
    file::file_name,
    highlights::{Highlight, HighlightPart, HighlightedFile},
    name::natural_order,
    search::Place,
};
use pdf::PdfFile;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use storage::Store;

/// After this long, the window gets to see what has been found so far.
const TURN: Duration = Duration::from_millis(200);

/// What is known about a PDF.
pub struct MarkedPdf {
    can_copy: bool,
    highlights: Vec<Highlight>,
}

impl MarkedPdf {
    /// About how many bytes this takes.
    pub fn size(&self) -> usize {
        self.highlights.iter().map(|highlight| highlight.excerpt.len() + 250).sum()
    }
}

/// Why a file is not in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Missing {
    /// Locked, damaged or gone.
    Unreadable,
    /// Listing its highlights is no reason to download a file.
    NotHere,
}

/// The files from number `from` on, as many as can be read in a moment.
pub fn highlights(documents: &Documents, store: &Store, project: &Project, from: usize) -> Result<HighlightPart> {
    let files = files(project)?;
    let left = files.get(from..).unwrap_or_default();
    let started = Instant::now();
    let read = in_parallel(
        left,
        |given| given == 0 || started.elapsed() < TURN,
        |File { path, kind, real }| {
            let marked = if *kind == DocumentKind::Epub {
                in_book(documents, store, real).map(|highlights| (true, highlights))
            } else {
                in_pdf(documents, real, library::is_offloaded)
            };
            let (can_copy, highlights) = marked?;
            Ok(HighlightedFile { path: path.clone(), kind: *kind, can_copy, highlights })
        },
    );
    let next = from + read.len();
    let mut part = HighlightPart { next: (next < files.len()).then_some(next), ..Default::default() };
    for file in read {
        match file {
            Ok(file) if file.highlights.is_empty() => {}
            Ok(mut file) => {
                file.highlights
                    .iter_mut()
                    .for_each(|highlight| highlight.id = format!("{}#{}", file.path, highlight.id));
                part.files.push(file);
            }
            Err(Missing::Unreadable) => part.skipped += 1,
            Err(Missing::NotHere) => part.not_here += 1,
        }
    }
    Ok(part)
}

struct File {
    path: String,
    kind: DocumentKind,
    /// Without symlinks, so that no file is listed twice.
    real: PathBuf,
}

/// All PDFs and books, in the order of their names.
fn files(project: &Project) -> Result<Vec<File>> {
    let mut files = project.documents()?;
    files.retain(|(_, kind)| matches!(kind, DocumentKind::Pdf | DocumentKind::Epub));
    files.sort_by(|(a, _), (b, _)| natural_order(file_name(a), file_name(b)).then_with(|| natural_order(a, b)));
    let mut seen = HashSet::new();
    let files = files.into_iter().filter_map(|(path, kind)| {
        let real = project.folder.existing(&path).ok()?;
        seen.insert(real.clone()).then_some(File { path, kind, real })
    });
    Ok(files.collect())
}

fn in_pdf(
    documents: &Documents,
    path: &Path,
    is_offloaded: impl Fn(&Path) -> bool,
) -> std::result::Result<(bool, Vec<Highlight>), Missing> {
    // What was read before a file was moved to the cloud is still true.
    let known = documents.marked.known(path);
    if known.is_none() && is_offloaded(path) {
        return Err(Missing::NotHere);
    }
    let read = || {
        let file = PdfFile::open(Arc::new(fs::read(path).ok()?)).ok()?;
        let highlights = file.highlights().ok()?;
        // Asking for it takes a while, and only matters if there is something to copy.
        Some(MarkedPdf { can_copy: highlights.is_empty() || file.rights().can_copy, highlights })
    };
    let known = known.or_else(|| documents.marked.get(path, read)).ok_or(Missing::Unreadable)?;
    known.as_ref().as_ref().map(|pdf| (pdf.can_copy, pdf.highlights.clone())).ok_or(Missing::Unreadable)
}

/// The app remembers these itself, so the book does not have to be here.
fn in_book(documents: &Documents, store: &Store, path: &Path) -> std::result::Result<Vec<Highlight>, Missing> {
    let marks = store.book_marks(&library::path_text(path)).map_err(|_| Missing::Unreadable)?;
    if marks.is_empty() {
        return Ok(Vec::new());
    }
    let read = || {
        let chapters = EpubFile::open(path).map(|file| file.book.chapters).unwrap_or_default();
        chapters.into_iter().map(|chapter| chapter.name).collect()
    };
    let known = documents.chapters.known(path);
    let names = known.or_else(|| if library::is_offloaded(path) { None } else { documents.chapters.get(path, read) });
    let highlight = |mark: &model::book::BookMark| Highlight {
        id: mark.id.to_string(),
        kind: mark.kind.into(),
        place: Place::Chapter(mark.chapter),
        chapter: names.as_ref().and_then(|names| names.get(mark.chapter).cloned().flatten()),
        excerpt: mark.excerpt(),
        color: mark.color,
        mark: Some(mark.id),
    };
    // Bookmarks first, as in a PDF.
    let (bookmarks, others) = marks.iter().partition::<Vec<_>, _>(|mark| mark.kind == MarkKind::Bookmark);
    Ok(bookmarks.into_iter().chain(others).map(highlight).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: WorkspaceHighlightsTests.testFilesThatAreNotDownloadedAreCountedAndLeftAlone
    #[test]
    fn files_that_are_not_here_are_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let documents = Documents::new(folder.path().join("recognized"));
        let path = folder.path().join("Away.pdf");
        fs::write(&path, pdf::create::blank(model::pdf::PageStyle::Blank).unwrap()).unwrap();
        let read = |is_away: bool| in_pdf(&documents, &path, |_| is_away);
        assert_eq!(read(true), Err(Missing::NotHere));
        assert_eq!(read(false), Ok((true, Vec::new())));
        assert_eq!(read(true), Ok((true, Vec::new())), "a file that was read earlier is still known");
    }
}
