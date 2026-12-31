//! Where other notes name one without linking to it.
//!
//! Swift: unlinkedMentions in WorkspaceLinkIndex+Links.swift

use crate::Index;
use live::Note;
use model::{
    document::{DocumentKind, untagged},
    file::file_stem,
    link::{Mention, UnlinkedMention},
};
use regex::Regex;
use std::ops::Range;

/// Nobody reads more than these.
const MAX_MENTIONS: usize = 200;

impl Index {
    pub fn unlinked(&self, path: &str) -> Vec<UnlinkedMention> {
        let Some(note) = self.entries.get(path) else { return Vec::new() };
        let names = std::iter::once(untagged(file_stem(path))).chain(note.outline.aliases.iter().map(String::as_str));
        let Some(names) = pattern(names) else { return Vec::new() };
        let others =
            self.entries.iter().filter(|(other, entry)| *other != path && entry.kind == DocumentKind::Markdown);
        let mentions = others.flat_map(|(path, entry)| {
            let text = entry.lines.join("\n");
            mentions(&text, &names).into_iter().map(|range| in_note(path, &text, range)).collect::<Vec<_>>()
        });
        mentions.take(MAX_MENTIONS).collect()
    }
}

/// Finds any of the names. The longest comes first, so that nothing of it is left over.
fn pattern<'a>(names: impl Iterator<Item = &'a str>) -> Option<Regex> {
    // A single letter is in every second sentence.
    let mut names: Vec<&str> = names.map(str::trim).filter(|name| name.chars().count() > 1).collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.chars().count()));
    let names: Vec<String> = names.into_iter().map(regex::escape).collect();
    if names.is_empty() { None } else { Regex::new(&format!("(?i)(?:{})", names.join("|"))).ok() }
}

fn mentions(text: &str, names: &Regex) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut from = 0;
    while let Some(name) = names.find_at(text, from) {
        let is_word = !text[..name.start()].ends_with(is_letter) && !text[name.end()..].starts_with(is_letter);
        if is_word {
            found.push(name.range());
        }
        let first = text[name.start()..].chars().next().map_or(1, char::len_utf8);
        from = if is_word { name.end() } else { name.start() + first };
    }
    // Reading a note takes much longer than searching it.
    if !found.is_empty() {
        let note = Note::of(text, true);
        found.retain(|range| note.is_prose(range) && !is_address(text, range.start));
    }
    found
}

fn is_letter(char: char) -> bool {
    char.is_alphanumeric() || char == '_'
}

/// Whether a position is within something like `https://example.com`.
fn is_address(text: &str, position: usize) -> bool {
    let start = text[..position].rfind(char::is_whitespace).map_or(0, |space| space + 1);
    let word = &text[start..position];
    word.contains("http://") || word.contains("https://")
}

fn in_note(path: &str, text: &str, range: Range<usize>) -> UnlinkedMention {
    let start = text[..range.start].rfind('\n').map_or(0, |end| end + 1);
    let end = text[range.end..].find('\n').map_or(text.len(), |end| range.end + end);
    UnlinkedMention {
        mention: Mention {
            path: path.to_owned(),
            line: text[..start].matches('\n').count(),
            snippet: text[start..end].trim().to_owned(),
        },
        column: range.start - start,
        text: text[range].to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(names: &[&str], text: &str) -> Vec<String> {
        let names = pattern(names.iter().copied()).unwrap();
        mentions(text, &names).into_iter().map(|range| text[range].to_owned()).collect()
    }

    #[test]
    fn whole_names_are_found_however_they_are_written() {
        assert_eq!(found(&["Graph"], "graph, GRAPH. Graphs paragraph _graph"), ["graph", "GRAPH"]);
        assert_eq!(found(&["Graph", "Graph Theory"], "On graph theory and graphs"), ["graph theory"]);
        assert_eq!(found(&["C++ (new)"], "learn C++ (new) now"), ["C++ (new)"]);
        assert_eq!(found(&["Übung"], "Die übung"), ["übung"]);
        assert!(pattern(["x", " "].into_iter()).is_none());
    }

    #[test]
    fn links_code_and_addresses_are_left_alone() {
        let text = "---\ntitle: Graph\n---\n[[Graph]] `Graph` [Graph](x.md) [x](Graph.md) ![[Graph]] $Graph$\n\n\
            ```\nGraph\n```\nhttps://a.org/Graph <a href=\"Graph\">x</a>\n\nThe Graph.";
        assert_eq!(found(&["Graph"], text), ["Graph"]);
        let names = pattern(["Graph"].into_iter()).unwrap();
        let mention = in_note("a.md", text, mentions(text, &names).remove(0));
        assert_eq!((mention.mention.line, mention.column, mention.mention.snippet.as_str()), (10, 4, "The Graph."));
    }
}
