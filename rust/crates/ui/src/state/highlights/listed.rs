//! The list itself, and what a search leaves of it.

use model::{
    highlights::{Highlight, HighlightKind, HighlightedFile},
    settings::Listed,
};
use std::{collections::HashSet, sync::Arc};

/// A file, ready to be searched.
#[derive(Debug, PartialEq)]
pub struct ListedFile {
    pub file: HighlightedFile,
    /// Its path as people know it.
    pub shown: String,
    /// The path and the words without accents and capitals.
    folded: (String, Vec<String>),
}

impl ListedFile {
    pub fn new(shown: String, file: HighlightedFile, fold: impl Fn(&str) -> String) -> Self {
        let words = file.highlights.iter().map(|highlight| fold(&highlight.excerpt)).collect();
        Self { folded: (fold(&shown), words), file, shown }
    }
}

/// A file with those of its entries that can be seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub file: Arc<ListedFile>,
    numbers: Vec<usize>,
}

impl Shown {
    pub fn count(&self) -> usize {
        self.numbers.len()
    }

    pub fn entries(&self) -> impl Iterator<Item = &Highlight> {
        self.numbers.iter().filter_map(|number| self.file.file.highlights.get(*number))
    }

    /// What is meant by copying: these ones, or else all but the bookmarks.
    pub fn meant<'a>(&'a self, ids: Option<&'a HashSet<String>>) -> impl Iterator<Item = &'a Highlight> {
        self.entries().filter(move |entry| match ids {
            Some(ids) => ids.contains(&entry.id),
            None => entry.kind != HighlightKind::Bookmark,
        })
    }
}

/// The entries with these words, or every entry of a file with such a name. The words come without accents and
/// capitals. The settings hide some kinds of them.
pub fn matching(files: &[Arc<ListedFile>], words: &str, listed: Listed) -> Vec<Shown> {
    let words = words.trim();
    let shown = files.iter().map(|file| {
        let (name, texts) = &file.folded;
        let has_name = name.contains(words);
        let entries = file.file.highlights.iter().zip(texts).enumerate();
        let entries =
            entries.filter(|(_, (entry, text))| entry.kind.is_listed(listed) && (has_name || text.contains(words)));
        Shown { file: file.clone(), numbers: entries.map(|(number, _)| number).collect() }
    });
    shown.filter(|shown| !shown.numbers.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{document::DocumentKind, pdf::InkColor, search::Place};

    fn file(path: &str, entries: &[(HighlightKind, &str)]) -> Arc<ListedFile> {
        let highlight = |(kind, excerpt): &(HighlightKind, &str)| Highlight {
            id: format!("{path}#{excerpt}"),
            kind: *kind,
            place: Place::Page(0),
            chapter: None,
            excerpt: (*excerpt).to_owned(),
            color: InkColor::Yellow,
            mark: None,
        };
        let highlights = entries.iter().map(highlight).collect();
        let file = HighlightedFile { path: path.into(), kind: DocumentKind::Pdf, can_copy: true, highlights };
        // Here, no browser is there to take letters apart.
        Arc::new(ListedFile::new(path.into(), file, |text| text.to_lowercase().replace('é', "e")))
    }

    /// Swift: WorkspaceHighlightsTests.testSearchMatchesTextOrFileNameAndSettingsHideKinds
    #[test]
    fn a_search_goes_by_words_and_names_and_settings_hide_kinds() {
        let files = [
            file(
                "Herons.pdf",
                &[(HighlightKind::StickyNote, "Wades at dawn"), (HighlightKind::TextBox, "Résumé of counts")],
            ),
            file("Owls.pdf", &[(HighlightKind::StickyNote, "Hunts at night")]),
        ];
        let found = |words: &str, listed: Listed| {
            let shown = matching(&files, words, listed);
            shown.iter().flat_map(Shown::entries).map(|entry| entry.excerpt.clone()).collect::<Vec<_>>()
        };
        let all = Listed::default();
        assert_eq!(found("resume", all), ["Résumé of counts"]);
        assert_eq!(found("  herons ", all), ["Wades at dawn", "Résumé of counts"]);
        let text_boxes = Listed { highlights: false, notes: false, ..all };
        assert_eq!(found("", text_boxes), ["Résumé of counts"]);
        assert!(found("nothing like this", all).is_empty());
        assert_eq!(matching(&files, "", all).len(), 2);
    }

    #[test]
    fn bookmarks_are_copied_only_if_they_were_chosen() {
        let file = file("Owls.pdf", &[(HighlightKind::Bookmark, "Page one"), (HighlightKind::StickyNote, "Hunts")]);
        let shown = matching(&[file], "", Listed::default());
        let meant =
            |ids: Option<&HashSet<String>>| shown[0].meant(ids).map(|entry| entry.excerpt.clone()).collect::<Vec<_>>();
        assert_eq!(meant(None), ["Hunts"]);
        assert_eq!(meant(Some(&["Owls.pdf#Page one".to_owned()].into())), ["Page one"]);
    }
}
