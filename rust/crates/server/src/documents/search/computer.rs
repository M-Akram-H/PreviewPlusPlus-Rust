//! Looks for words in all documents that people have on this computer.
//!
//! Swift: MacContentSearch in WorkspaceContentSearch.swift. macOS knows the words of all files. Here they are read when
//! they are searched, notes and texts first. The text of scans is not recognised: that would take hours.

use super::search_files;
use crate::documents::Documents;
use find::Pattern;
use library::{Folder, files_in};
use model::{
    document::DocumentKind,
    search::{SearchRequest, SearchResults, SearchStage},
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// So long, new files on the computer are not noticed. Typing a word does not list all files anew with every letter.
const FRESH: Duration = Duration::from_secs(30);

type Files = Arc<Vec<(String, DocumentKind)>>;

/// The documents on this computer, as last seen.
#[derive(Default)]
pub struct Everywhere(Mutex<Option<(Instant, Vec<DocumentKind>, Files)>>);

impl Everywhere {
    /// A search asks for one part after the other. In between, the list stays the same, so that no file is left out.
    fn files(&self, places: &[PathBuf], kinds: &[DocumentKind], is_start: bool) -> Files {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((seen, of, files)) = known.as_ref()
            && of == kinds
            && (!is_start || seen.elapsed() < FRESH)
        {
            return files.clone();
        }
        let files = Arc::new(files_in(places, kinds));
        *known = Some((Instant::now(), kinds.to_vec(), files.clone()));
        files
    }
}

/// One step of a search in the documents of these kinds in `places`.
pub fn search_computer(
    documents: &Documents,
    places: &[PathBuf],
    kinds: &[DocumentKind],
    pattern: &Pattern,
    request: &SearchRequest,
) -> SearchResults {
    let is_start = request.stage == SearchStage::Names && request.from == 0;
    let files = documents.everywhere.files(places, kinds, is_start);
    let folder = Folder::nowhere().with_folders(places.iter().cloned());
    let found = search_files(documents, &folder, files.to_vec(), pattern, request);
    SearchResults { scans: Vec::new(), ..found }
}
