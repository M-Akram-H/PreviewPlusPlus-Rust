//! Links between notes, tags and the knowledge graph.

use crate::document::DocumentKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A line in some note that mentions a document or a `#tag`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mention {
    pub path: String,
    /// Counted from zero.
    pub line: usize,
    pub snippet: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagCount {
    pub name: String,
    pub count: usize,
}

/// What became of the links to a file that has another name now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkUpdate {
    pub links: usize,
    pub notes: usize,
    /// The names of the notes with a link that leads nowhere now.
    pub failed: Vec<String>,
}

impl LinkUpdate {
    pub fn add(&mut self, other: Self) {
        self.links += other.links;
        self.notes += other.notes;
        self.failed.extend(other.failed);
        self.failed.sort();
        self.failed.dedup();
    }

    /// A sentence for the user, if there is something to say.
    ///
    /// Swift: report in AppCoordinator+LinkUpdates.swift
    pub fn message(&self) -> Option<String> {
        let count = |number: usize, noun: &str| format!("{number} {noun}{}", if number == 1 { "" } else { "s" });
        let mut parts = Vec::new();
        if self.links > 0 {
            parts.push(format!("Updated {} in {}.", count(self.links, "link"), count(self.notes, "note")));
        }
        if let [first, others @ ..] = self.failed.as_slice() {
            let others = match others.len() {
                0 => String::new(),
                more => format!(" and {}", count(more, "other note")),
            };
            parts.push(format!("Could not update every link in {first}{others}."));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

/// Where a `[[wikilink]]` or Markdown link leads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkTarget {
    /// `None` when no such document exists yet.
    pub path: Option<String>,
    /// A heading slug, or `page=3` for a PDF.
    pub anchor: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    /// Pairs of indices into `nodes`.
    pub edges: Vec<(usize, usize)>,
    /// Links that lead nowhere yet: the note's index, and what the link says.
    pub missing: Vec<(usize, String)>,
}

/// Where the dots of a graph lay the last time.
pub type GraphPlaces = BTreeMap<String, (f64, f64)>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNode {
    pub path: String,
    pub title: String,
    pub kind: DocumentKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_became_of_the_links() {
        let message = |links, notes, failed: &[&str]| {
            let failed = failed.iter().map(|name| (*name).to_owned()).collect();
            LinkUpdate { links, notes, failed }.message()
        };
        assert_eq!(message(0, 0, &[]), None);
        assert_eq!(message(2, 1, &[]).as_deref(), Some("Updated 2 links in 1 note."));
        assert_eq!(message(0, 0, &["Home.md"]).as_deref(), Some("Could not update every link in Home.md."));
        assert_eq!(
            message(1, 1, &["A.md", "B.md", "C.md"]).as_deref(),
            Some("Updated 1 link in 1 note. Could not update every link in A.md and 2 other notes.")
        );
    }
}
