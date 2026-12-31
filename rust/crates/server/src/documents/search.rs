//! Searching inside every document of a workspace, or of the whole computer
//! (Swift: WorkspaceContentSearch.swift).

mod computer;
mod matches;

use super::{Documents, in_parallel::in_parallel, recognizing::text_of};
use crate::{error::Result, projects::Project};
pub use computer::{Everywhere, search_computer};
use find::Pattern;
use library::{Folder, read_words};
use matches::Source;
use model::{
    document::DocumentKind,
    file::file_name,
    name::natural_order,
    search::{MOST_HITS, Place, Scan, SearchHit, SearchRequest, SearchResults, SearchStage},
};
use std::{
    sync::atomic::{self, AtomicUsize},
    time::{Duration, Instant},
};

/// After this long, the window gets to see what has been found so far.
const TURN: Duration = Duration::from_millis(200);

/// One step of a search, or a part of it if there are many files.
pub fn search(
    documents: &Documents,
    project: &Project,
    pattern: &Pattern,
    request: &SearchRequest,
) -> Result<SearchResults> {
    match &request.stage {
        SearchStage::Scan(scan) => search_scan(documents, project, pattern, scan),
        _ => Ok(search_files(documents, &project.folder, project.documents()?, pattern, request)),
    }
}

/// The same for files that need not belong together. Their scans are left to the caller.
fn search_files(
    documents: &Documents,
    folder: &Folder,
    mut files: Vec<(String, DocumentKind)>,
    pattern: &Pattern,
    request: &SearchRequest,
) -> SearchResults {
    let wanted = match &request.stage {
        SearchStage::Scan(_) => return SearchResults::default(),
        SearchStage::Names => request.kind,
        SearchStage::Texts(kind) => Some(*kind),
    };
    files.retain(|(_, known)| wanted.is_none_or(|wanted| *known == wanted));
    files.sort_by(|(a, _), (b, _)| natural_order(file_name(a), file_name(b)).then_with(|| natural_order(a, b)));
    let started = Instant::now();
    let count = AtomicUsize::new(0);
    let goes_on = |given| given == 0 || started.elapsed() < TURN && count.load(atomic::Ordering::Relaxed) < MOST_HITS;
    let found = in_parallel(files.get(request.from..).unwrap_or_default(), goes_on, |(path, kind)| {
        let found = if request.stage == SearchStage::Names {
            let hits = matches::in_name(pattern, path, *kind).into_iter().collect();
            SearchResults { hits, ..SearchResults::default() }
        } else {
            search_file(documents, folder, pattern, path, *kind)
        };
        count.fetch_add(found.hits.len(), atomic::Ordering::Relaxed);
        found
    });
    let next = request.from + found.len();
    let mut results = SearchResults { next: (next < files.len()).then_some(next), ..SearchResults::default() };
    for SearchResults { hits, scans, .. } in found {
        results.hits.extend(hits);
        results.scans.extend(scans);
    }
    results.hits.truncate(MOST_HITS);
    results
}

/// Files that cannot be read simply have no hits.
fn search_file(
    documents: &Documents,
    folder: &Folder,
    pattern: &Pattern,
    path: &str,
    kind: DocumentKind,
) -> SearchResults {
    let mut results = SearchResults::default();
    let source = |place, chapter, can_copy| Source { path, kind, place, chapter, can_copy };
    if kind.is_editable_text() {
        let text = read_words(folder, path).unwrap_or_default();
        results.hits = matches::in_text(pattern, &text, &source(None, None, true));
        return results;
    }
    let read = documents.sections(folder, path, kind);
    for (index, section) in read.sections().enumerate() {
        match section {
            Some(text) => {
                let place = match kind {
                    DocumentKind::Pdf => Some(Place::Page(index)),
                    DocumentKind::Epub => Some(Place::Chapter(index)),
                    _ => None,
                };
                results.hits.extend(matches::in_text(pattern, text, &source(place, read.name(index), read.can_copy)));
            }
            None => results.scans.push(Scan { path: path.to_owned(), page: index }),
        }
        if results.hits.len() >= MOST_HITS {
            break;
        }
    }
    results
}

fn search_scan(documents: &Documents, project: &Project, pattern: &Pattern, scan: &Scan) -> Result<SearchResults> {
    let Some(kind) = DocumentKind::detect(&scan.path) else { return Ok(SearchResults::default()) };
    let text = text_of(&documents.recognize(project, &scan.path, scan.page)?);
    let place = (kind == DocumentKind::Pdf).then_some(Place::Page(scan.page));
    let can_copy = kind != DocumentKind::Pdf || documents.pdf(project, &scan.path)?.file.rights().can_copy;
    let source = Source { path: &scan.path, kind, place, chapter: None, can_copy };
    let hits: Vec<SearchHit> = matches::in_text(pattern, &text, &source);
    Ok(SearchResults { hits, ..SearchResults::default() })
}
