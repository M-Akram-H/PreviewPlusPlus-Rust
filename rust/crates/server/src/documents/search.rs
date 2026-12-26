//! Searching inside every document of a workspace (Swift: WorkspaceContentSearch.swift).

mod matches;

use super::{Documents, in_parallel::in_parallel, recognizing::text_of, sections::Section};
use crate::{error::Result, projects::Project};
use find::Pattern;
use library::read_words;
use matches::Source;
use model::{
    document::DocumentKind,
    file::file_name,
    name::natural_order,
    search::{MOST_HITS, Place, Scan, SearchHit, SearchResults, SearchStage},
};

pub fn search(
    documents: &Documents,
    project: &Project,
    pattern: &Pattern,
    kind: Option<DocumentKind>,
    stage: &SearchStage,
) -> Result<SearchResults> {
    match stage {
        SearchStage::Scan(scan) => return search_scan(documents, project, pattern, scan),
        SearchStage::Names => {}
        SearchStage::Texts(_) => {}
    }
    let mut files = project.documents()?;
    files.retain(|(_, known)| match stage {
        SearchStage::Texts(wanted) => known == wanted,
        _ => kind.is_none_or(|kind| *known == kind),
    });
    files.sort_by(|(a, _), (b, _)| natural_order(file_name(a), file_name(b)).then_with(|| natural_order(a, b)));
    let found = in_parallel(
        &files,
        |_| true,
        |(path, kind)| {
            if *stage == SearchStage::Names {
                SearchResults { hits: matches::in_name(pattern, path, *kind).into_iter().collect(), scans: Vec::new() }
            } else {
                search_file(documents, project, pattern, path, *kind)
            }
        },
    );
    let mut results = SearchResults::default();
    for SearchResults { hits, scans } in found {
        results.hits.extend(hits);
        results.scans.extend(scans);
    }
    results.hits.truncate(MOST_HITS);
    Ok(results)
}

/// Files that cannot be read simply have no hits.
fn search_file(
    documents: &Documents,
    project: &Project,
    pattern: &Pattern,
    path: &str,
    kind: DocumentKind,
) -> SearchResults {
    let mut results = SearchResults::default();
    let source = |place, chapter, can_copy| Source { path, kind, place, chapter, can_copy };
    if kind.is_editable_text() {
        let text = read_words(&project.folder, path).unwrap_or_default();
        results.hits = matches::in_text(pattern, &text, &source(None, None, true));
        return results;
    }
    let read = documents.sections(project, path, kind);
    for (index, section) in read.sections.iter().enumerate() {
        match section {
            Section::Text(text) => {
                let place = match kind {
                    DocumentKind::Pdf => Some(Place::Page(index)),
                    DocumentKind::Epub => Some(Place::Chapter(index)),
                    _ => None,
                };
                let chapter = read.names.get(index).and_then(Option::as_deref);
                results.hits.extend(matches::in_text(pattern, text, &source(place, chapter, read.can_copy)));
            }
            Section::Scan => results.scans.push(Scan { path: path.to_owned(), page: index }),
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
    let can_copy = kind != DocumentKind::Pdf || documents.pdf(project, &scan.path)?.file.allows_copying();
    let source = Source { path: &scan.path, kind, place, chapter: None, can_copy };
    let hits: Vec<SearchHit> = matches::in_text(pattern, &text, &source);
    Ok(SearchResults { hits, scans: Vec::new() })
}
