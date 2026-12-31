//! What the list offers.

use super::places::Unnamed;
use crate::notes::{
    editing::Change,
    moment::Moment,
    typing::{BLOCKS, Block},
};
use latex::library::{Found, Template, search};
use mermaid::{diagram_at, library::Item};
use std::ops::Range;

const MAX_FORMULAS: usize = 40;
/// Formulas follow after them.
const MAX_DIAGRAMS: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub label: String,
    pub detail: String,
    /// LaTeX for a picture of it.
    pub picture: Option<String>,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Change(Change),
    /// A link to a paragraph of another note, which gets a name for it.
    Name {
        change: Change,
        paragraph: Unnamed,
    },
    /// `query` is what was typed to find it.
    Formula {
        template: String,
        query: Range<usize>,
    },
    Diagram {
        item: &'static mermaid::library::Item,
        query: Range<usize>,
    },
    /// Its size is still to be asked for.
    Table {
        environment: String,
        query: Range<usize>,
    },
}

/// With `is_inline`, only what can stand among words.
pub fn blocks(query: &str, range: Range<usize>, is_inline: bool) -> Vec<Suggestion> {
    let query = query.to_lowercase();
    let is_wanted = |block: &&Block| block.name.to_lowercase().contains(&query) && (block.is_inline() || !is_inline);
    let matching = BLOCKS.iter().filter(is_wanted);
    let suggest = |block: &Block| {
        let (text, cursor) = block.expand();
        let cursor = range.start + cursor;
        Suggestion {
            label: block.name.to_owned(),
            detail: text.lines().next().unwrap_or_default().to_owned(),
            picture: None,
            action: Action::Change(Change { range: range.clone(), text, selection: cursor..cursor }),
        }
    };
    matching.map(suggest).collect()
}

/// Text that depends on when it is inserted.
///
/// Swift: dateCommands in MarkdownAutocompleteEngine.swift
pub fn dates(query: &str, range: Range<usize>, now: impl FnOnce() -> Moment) -> Vec<Suggestion> {
    const DATES: [(&str, &str, &str); 2] = [("today", "Today’s Date", "YYYY-MM-DD"), ("now", "Current Time", "HH:mm")];
    let query = query.to_lowercase();
    let is_wanted =
        |(word, name, _): &&(&str, &str, &str)| word.contains(&query) || name.to_lowercase().contains(&query);
    let wanted: Vec<_> = DATES.iter().filter(is_wanted).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let now = now();
    let suggest = |(_, name, format): &(&str, &str, &str)| {
        let text = now.format(format);
        let action = Action::Change(Change::insert(range.clone(), &text));
        Suggestion { label: (*name).to_owned(), detail: text, picture: None, action }
    };
    wanted.into_iter().map(suggest).collect()
}

/// Whole diagrams, for the start of a line among words.
pub fn diagrams(query: &str, range: Range<usize>) -> Vec<Suggestion> {
    // Without a word, everything would be offered.
    let found = mermaid::library::search(query, None).into_iter().filter(|item| item.is_whole());
    found.take(MAX_DIAGRAMS).map(|item| diagram(item, &range)).collect()
}

/// The building blocks that fit into the diagram around `query`.
pub fn parts_of_diagram(text: &str, query: &str, range: Range<usize>) -> Vec<Suggestion> {
    let kind = diagram_at(text, range.start).and_then(|diagram| {
        // The query itself is no part of it.
        let mut source = text[diagram.content.clone()].to_owned();
        source.replace_range(range.start - diagram.content.start..range.end - diagram.content.start, "");
        mermaid::read(&source).kind
    });
    if !query.is_empty() {
        let found = mermaid::library::search(query, kind);
        return found.into_iter().take(MAX_FORMULAS).map(|item| diagram(item, &range)).collect();
    }
    // All of them, or everything one can start with.
    let fits =
        |item: &&Item| if kind.is_some() { Some(item.kind()) == kind && !item.is_whole() } else { item.is_whole() };
    mermaid::library::items().filter(fits).map(|item| diagram(item, &range)).collect()
}

fn diagram(item: &'static Item, query: &Range<usize>) -> Suggestion {
    let example = item.example();
    // What it looks like, without the line that every diagram of its kind starts with.
    let line = example.lines().nth(usize::from(!item.is_whole())).unwrap_or_default();
    Suggestion {
        label: item.label(),
        detail: line.trim().to_owned(),
        picture: None,
        action: Action::Diagram { item, query: query.clone() },
    }
}

/// Symbols and forms by their command or by what people call them.
pub fn formulas(query: &str, range: Range<usize>) -> Vec<Suggestion> {
    search(query).iter().take(MAX_FORMULAS).map(|found| suggest(found.item, &range)).collect()
}

/// For a word in a formula, only what starts with it. Also says whether it is the name of something.
pub fn words(query: &str, range: Range<usize>) -> (Vec<Suggestion>, bool) {
    let found: Vec<Found> = search(query).into_iter().filter(|found| found.rank <= 3).take(MAX_FORMULAS).collect();
    let is_exact = found.first().is_some_and(|found| found.rank <= 1);
    (found.iter().map(|found| suggest(found.item, &range)).collect(), is_exact)
}

fn suggest(item: &latex::library::Item, query: &Range<usize>) -> Suggestion {
    let query = query.clone();
    Suggestion {
        label: item.label(),
        detail: item.template().into_owned(),
        picture: Some(item.picture()),
        action: match item.kind() {
            Template::Formula(template) => Action::Formula { template: template.to_owned(), query },
            Template::Table(environment) => Action::Table { environment: environment.to_owned(), query },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::moment::sample;

    fn change(suggestion: &Suggestion) -> &Change {
        let Action::Change(change) = &suggestion.action else { panic!("{suggestion:?}") };
        change
    }

    #[test]
    fn the_cursor_lands_in_the_block() {
        assert_eq!(change(&blocks("bullet", 0..7, false)[0]).selection, 2..2);
    }

    #[test]
    fn some_blocks_can_stand_among_words() {
        assert!(blocks("bullet", 0..7, true).is_empty());
        let footnote = &blocks("foot", 4..9, true)[0];
        assert_eq!((change(footnote).text.as_str(), change(footnote).selection.start), ("^[]", 6));
        assert_eq!(change(&blocks("comment", 0..8, true)[0]).selection, 2..2);
    }

    #[test]
    fn dates_are_written_as_they_are_now() {
        let found = |query: &str| dates(query, 0..4, || sample(2026, 3, 9)).into_iter().map(|found| found.detail);
        assert_eq!(found("tod").collect::<Vec<_>>(), ["2026-03-09"]);
        assert_eq!(found("time").collect::<Vec<_>>(), ["15:04"]);
        assert_eq!(found("fraction").count(), 0);
    }

    #[test]
    fn formulas_are_found_by_words_and_commands() {
        assert_eq!(formulas("\\fra", 5..9)[0].label, "Fraction");
        assert_eq!(formulas("square root", 0..12)[0].detail, "\\sqrt{▢}");
        assert!(matches!(&formulas("matrix", 0..7)[0].action, Action::Table { .. }));
    }

    #[test]
    fn diagrams_are_offered_where_they_fit() {
        assert_eq!(diagrams("mind", 0..5)[0].label, "Mind map");
        let text = "```mermaid\nflowchart TD\n    /dec\n```";
        let query = text.find("/dec").unwrap();
        let found = parts_of_diagram(text, "dec", query..query + 4);
        assert_eq!((found[0].label.as_str(), found[0].detail.as_str()), ("Decision", "A[Start] --> B{Question?}"));
        assert!(parts_of_diagram(text, "", query..query + 4).len() > 20);
        let empty = "```mermaid\n/\n```";
        assert_eq!(parts_of_diagram(empty, "", 11..12)[0].label, "Flowchart");
    }

    #[test]
    fn words_that_are_no_symbol_are_left_alone() {
        assert!(words("sum", 0..3).1);
        assert!(!words("inte", 0..4).1);
        assert!(words("abc", 0..3).0.is_empty());
    }
}
