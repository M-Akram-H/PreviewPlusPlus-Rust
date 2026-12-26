//! Edits the links in a note so that each one still opens what it opened before something was renamed or moved.
//!
//! A link is changed only when it would now open nothing, or something else. Every replacement is read and followed
//! before it is used, and a link with no working replacement stays as it is.
//!
//! Swift: WorkspaceLinkRewriter.swift. There, the app asks when a name fits several documents, and leaves such links
//! alone. Here it always opens the closest one, so it is known which one was meant.

mod moves;
mod spelling;

pub use moves::Moves;

use crate::{
    Index,
    names::{Names, fold, spellings},
};
use markdown::{WrittenLink, split_anchor, written_links};
use model::document::DocumentKind;
use spelling::Change;
use std::{collections::HashSet, ops::Range};

/// What became of a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewritten {
    pub text: String,
    pub updated: usize,
    /// Links that lead nowhere now, or somewhere else.
    pub broken: usize,
}

pub struct Rewriter<'a> {
    index: &'a Index,
    moves: &'a Moves,
    before: Names,
    /// Reading every note of a large workspace takes long. Only links with one of these names can have changed.
    affected: HashSet<String>,
}

impl<'a> Rewriter<'a> {
    /// `index` knows the files where they are now.
    pub fn new(index: &'a Index, moves: &'a Moves) -> Self {
        let mut affected: HashSet<String> = moves.names().flat_map(spellings).collect();
        for path in index.entries.keys() {
            // When a folder moves, another one of several notes with the same name may be the closest.
            if moves.before(path) != *path && index.names.is_shared(path) {
                affected.extend(spellings(model::file::file_name(path)));
            }
        }
        let before = Names::of(index.entries.keys().map(|path| moves.before(path)));
        Self { index, moves, before, affected }
    }

    /// Notes with links that may need a change.
    pub fn notes(&self) -> Vec<String> {
        let entries = self.index.entries.iter();
        let is_wanted = |path: &str, links: &[markdown::NoteLink]| {
            self.has_moved(path) || links.iter().any(|link| self.may_change(&split_anchor(&link.target, link.wiki).0))
        };
        let notes =
            entries.filter(|(_, entry)| entry.kind == DocumentKind::Markdown && !entry.outline.links.is_empty());
        notes.filter(|(path, entry)| is_wanted(path, &entry.outline.links)).map(|(path, _)| path.clone()).collect()
    }

    /// `path` is where the note is now. `None` when none of its links is affected.
    pub fn rewrite(&self, text: &str, path: &str) -> Option<Rewritten> {
        let has_moved = self.has_moved(path);
        let note_before = self.moves.before(path);
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        let mut broken = 0;
        for link in written_links(text) {
            let (typed, _) = split_anchor(&link.target, link.wiki);
            if typed.is_empty() || !has_moved && !self.may_change(&typed) {
                continue;
            }
            let Some(before) = self.before.find(&typed, link.wiki, &note_before) else { continue };
            let goal = self.moves.now(before);
            if self.index.names.find(&typed, link.wiki, path) == Some(&goal) {
                continue;
            }
            match self.replace(text, &link, &Change { typed: &typed, before, goal: &goal, note: path }) {
                Some(edit) => edits.push(edit),
                None => broken += 1,
            }
        }
        if edits.is_empty() && broken == 0 {
            return None;
        }
        let updated = edits.len();
        let mut text = text.to_owned();
        // From the end, so that the places before stay true.
        edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        edits.into_iter().for_each(|(range, words)| text.replace_range(range, &words));
        Some(Rewritten { text, updated, broken })
    }

    /// The part of the note to replace, and with what.
    fn replace(&self, text: &str, link: &WrittenLink, change: &Change) -> Option<(Range<usize>, String)> {
        let place = link.place.clone()?;
        let (written, anchor) = text[place.clone()].split_at(text[place.clone()].find('#').unwrap_or(place.len()));
        let mut targets = if link.wiki { change.wiki() } else { change.markdown(written, link.is_angled) };
        if link.wiki && self.index.names.is_shared(change.goal) {
            // The name alone would be right only for as long as no other document with it gets closer.
            targets.sort_by_key(|target| !target.contains('/'));
        }
        let edits = targets.into_iter().map(|target| (place.clone(), format!("{target}{anchor}")));
        let is_right = |(range, words): &(Range<usize>, String)| {
            let link_text =
                format!("{}{words}{}", &text[link.range.start..range.start], &text[range.end..link.range.end]);
            self.leads_to(&link_text, link, change)
        };
        edits.into_iter().find(is_right).or_else(|| {
            // A name with `#`, `|`, `[` or `]` cannot be written between brackets.
            let label = &text[place.end..link.range.end - 2];
            let instead = link
                .wiki
                .then(|| change.instead_of_wiki(link.embed, anchor, Some(label).filter(|label| !label.is_empty())))?;
            self.leads_to(&instead, link, change).then(|| (link.range.clone(), instead))
        })
    }

    /// Whether `written` is a link of the same kind that opens the goal.
    fn leads_to(&self, written: &str, link: &WrittenLink, change: &Change) -> bool {
        let found = written_links(written);
        let Some(found) = found.iter().find(|found| found.range == (0..written.len()) && found.embed == link.embed)
        else {
            return false;
        };
        let (path, anchor) = split_anchor(&found.target, found.wiki);
        anchor == split_anchor(&link.target, link.wiki).1
            && self.index.names.find(&path, found.wiki, change.note) == Some(change.goal)
    }

    fn has_moved(&self, path: &str) -> bool {
        self.moves.before(path) != path
    }

    fn may_change(&self, target: &str) -> bool {
        target.split(['/', '\\']).any(|part| self.affected.contains(&fold(part)))
    }
}

#[cfg(test)]
mod tests;
