//! Suggestions by name: files, other names of notes, and tags.
//!
//! Swift: linkNames, aliases and tags in MarkdownAutocompleteEngine.swift

use super::suggest::{Action, Suggestion};
use crate::notes::editing::Change;
use find::fold;
use model::{
    document::DocumentKind,
    file::{FileNode, file_name, file_stem, parent_of},
    link::{Alias, NoteNames, TagCount},
};
use std::ops::Range;

const MAX_LINKS: usize = 50;
const MAX_OTHERS: usize = 20;

/// The link that is being typed. The cursor is in it.
#[derive(Clone, Copy)]
pub struct Link<'a> {
    pub text: &'a str,
    /// Where the words between the brackets start.
    pub from: usize,
    pub cursor: usize,
}

impl Link<'_> {
    /// Fills the link. What is behind the cursor can belong to it already, as in `[[No|]]`, `[[No|te]]` or
    /// `[[No|#Heading]]`.
    ///
    /// Swift: edit(for:replacing:in:) in CompletionAssist.swift
    pub fn filled(self, words: &str) -> Change {
        let rest = &self.text[self.cursor..];
        let until = |text: &str, signs: &[char]| text.find(signs).unwrap_or(text.len());
        let own = until(rest, &['[', ']', '|', '#', '\n', '\r']);
        let after = &rest[own..];
        let closed = format!("{words}]]");
        if after.starts_with("]]") {
            return Change::insert(self.from..self.cursor + own + 2, &closed);
        }
        if after.starts_with(['|', '#']) && after[until(after, &['[', ']', '\n', '\r'])..].starts_with("]]") {
            // The heading or the other name stays.
            let name = words.split('|').next().unwrap_or(words);
            return Change::insert(self.from..self.cursor + own, name);
        }
        Change::insert(self.from..self.cursor + usize::from(rest.starts_with(']')), &closed)
    }
}

/// Without accents and capitals, for comparing.
pub fn plain(text: &str) -> String {
    fold(text).to_lowercase()
}

/// Names that start with what was typed come first, then those with a word that does, then all others.
fn rank(name: &str, query: &str) -> Option<usize> {
    let name = plain(name);
    let at = name.find(query)?;
    let is_inside = name[..at].ends_with(char::is_alphanumeric);
    Some(if at == 0 { 0 } else { 1 + usize::from(is_inside) })
}

pub fn links(tree: &[FileNode], names: Option<&NoteNames>, query: &str, link: Link) -> Vec<Suggestion> {
    let query = plain(query);
    let files: Vec<&FileNode> = tree.iter().flat_map(FileNode::files).collect();
    let rank_of = |file: &FileNode| {
        // Somebody may know only the folder.
        rank(&file.name, &query).or_else(|| plain(&file.path).contains(&query).then_some(3))
    };
    let mut found: Vec<(usize, &FileNode)> =
        files.iter().filter_map(|file| rank_of(file).map(|rank| (rank, *file))).collect();
    found.sort_by_cached_key(|(rank, file)| (*rank, file.name.to_lowercase()));
    let suggest = |(_, file): &(usize, &FileNode)| Suggestion {
        label: file_name(&file.path).to_owned(),
        detail: parent_of(&file.path).to_owned(),
        picture: None,
        action: Action::Change(link.filled(&name_of(&file.path, &files))),
    };
    let aliases = names.map(|names| names.aliases.as_slice()).unwrap_or_default().iter();
    let other = |alias: &Alias| {
        let note = name_of(&alias.path, &files);
        let change = link.filled(&format!("{note}|{}", alias.name));
        Suggestion { label: alias.name.clone(), detail: note, picture: None, action: Action::Change(change) }
    };
    let others = aliases.filter(|alias| plain(&alias.name).contains(&query)).take(MAX_OTHERS);
    found.iter().take(MAX_LINKS).map(suggest).chain(others.map(other)).collect()
}

/// Notes are linked by title. The folder is needed only when the name alone is ambiguous.
fn name_of(path: &str, files: &[&FileNode]) -> String {
    let name = file_name(path);
    let is_unique = files.iter().filter(|other| other.name.eq_ignore_ascii_case(name)).count() <= 1;
    match DocumentKind::detect(path) {
        Some(DocumentKind::Markdown) if is_unique => file_stem(path).to_owned(),
        _ if is_unique => name.to_owned(),
        _ => path.to_owned(),
    }
}

/// Tags that are used already.
pub fn tags(known: &[TagCount], query: &str, range: Range<usize>) -> Vec<Suggestion> {
    let wanted = plain(query);
    let (starting, others): (Vec<&TagCount>, Vec<&TagCount>) = known
        .iter()
        // The tag that is being typed is known as well once the note is saved.
        .filter(|tag| tag.name != query && plain(&tag.name).contains(&wanted))
        .partition(|tag| plain(&tag.name).starts_with(&wanted));
    let suggest = |tag: &TagCount| Suggestion {
        label: format!("#{}", tag.name),
        detail: String::new(),
        picture: None,
        action: Action::Change(Change::insert(range.clone(), &format!("#{} ", tag.name))),
    };
    starting.into_iter().chain(others).take(MAX_OTHERS).map(suggest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::file::FileEntry;

    fn file(path: &str) -> FileNode {
        let kind = DocumentKind::detect(path).unwrap();
        FileNode { name: file_name(path).into(), path: path.into(), entry: FileEntry::File { kind, tag: None } }
    }

    fn change(suggestion: &Suggestion) -> &Change {
        let Action::Change(change) = &suggestion.action else { panic!("{suggestion:?}") };
        change
    }

    fn typed(text: &str) -> Link<'_> {
        Link { text, from: 2, cursor: text.len() }
    }

    #[test]
    fn links_are_as_short_as_they_can_be() {
        let tree = [file("a/Intro.md"), file("b/Intro.md"), file("b/Vectors.md"), file("b/slides.pdf")];
        let inserted = |query: &str| {
            links(&tree, None, query, typed("[[")).iter().map(|s| change(s).text.clone()).collect::<Vec<_>>()
        };
        assert_eq!(inserted("intro"), ["a/Intro.md]]", "b/Intro.md]]"]);
        assert_eq!(inserted("vec"), ["Vectors]]"]);
        assert_eq!(inserted("slides"), ["slides.pdf]]"]);
    }

    #[test]
    fn the_best_names_come_first() {
        let tree = [file("Analysis.md"), file("My notes.md"), file("Notes.md"), file("Footnotes.md"), file("no/x.md")];
        let labels = links(&tree, None, "NÖ", typed("[[")).into_iter().map(|found| found.label).collect::<Vec<_>>();
        assert_eq!(labels, ["Notes.md", "My notes.md", "Footnotes.md", "x.md"]);
    }

    #[test]
    fn a_note_is_offered_by_its_other_names() {
        let tree = [file("Algebra.md")];
        let aliases = vec![Alias { name: "Linear maps".into(), path: "Algebra.md".into() }];
        let names = NoteNames { aliases, tags: Vec::new() };
        let found = links(&tree, Some(&names), "maps", typed("[[maps"));
        assert_eq!((found[0].label.as_str(), found[0].detail.as_str()), ("Linear maps", "Algebra"));
        assert_eq!(change(&found[0]).text, "Algebra|Linear maps]]");
    }

    #[test]
    fn what_belongs_to_a_link_already_stays_in_it() {
        let filled = |text: &str| {
            let cursor = text.find('_').unwrap();
            let text = text.replace('_', "");
            let change = Link { text: &text, from: 2, cursor }.filled("Note");
            (change.apply(&text), change.selection.start)
        };
        assert_eq!(filled("[[No_"), ("[[Note]]".into(), 8));
        assert_eq!(filled("[[No_]] and"), ("[[Note]] and".into(), 8));
        assert_eq!(filled("[[No_thing]]"), ("[[Note]]".into(), 8));
        assert_eq!(filled("[[No_#Part]]"), ("[[Note#Part]]".into(), 6));
        assert_eq!(filled("[[No_ is open"), ("[[Note]] is open".into(), 8));
    }

    #[test]
    fn tags_that_start_so_come_first() {
        let known =
            ["exam", "work/project", "project", "Projector"].map(|name| TagCount { name: name.into(), count: 1 });
        let found = tags(&known, "proj", 4..9);
        let labels: Vec<&str> = found.iter().map(|found| found.label.as_str()).collect();
        assert_eq!(labels, ["#project", "#Projector", "#work/project"]);
        assert_eq!(change(&found[0]).text, "#project ");
        assert_eq!(tags(&known, "project", 0..8).len(), 2, "it is there already");
    }
}
