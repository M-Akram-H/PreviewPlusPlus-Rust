//! Suggestions for the parts of a note that a link can lead to: `[[Note#Heading]]` and `[[Note#^name]]`.
//!
//! A paragraph gets its name only once it is chosen.
//!
//! Swift: anchors in MarkdownAutocompleteEngine.swift, accept in CompletionAssist.swift

use super::{
    names::{Link, plain},
    suggest::{Action, Suggestion},
};
use crate::notes::editing::Change;
use live::excerpt::{Linkable, linkable, naming};
use model::markdown::Heading;
use std::ops::Range;

const MAX_PLACES: usize = 50;
/// So many letters of a paragraph are enough to know it.
const MAX_WORDS: usize = 80;

/// A paragraph of another note that needs a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unnamed {
    pub path: String,
    pub range: Range<usize>,
    pub name: String,
}

impl Unnamed {
    /// What gives it its name in `text`. `None` if the paragraph is not there any more, or has got one.
    ///
    /// Swift: nameBlock in WorkspaceSessionController+LinkedNotes.swift
    pub fn naming(&self, text: &str) -> Option<Change> {
        let is_it = |block: &Linkable| block.range == self.range && block.name.is_none();
        let (at, sign) = linkable(text).iter().any(is_it).then(|| naming(&self.range, &self.name, text))?;
        Some(Change::insert(at..at, &sign))
    }
}

/// `note` is written in the link before the `#`.
pub fn headings(known: &[Heading], note: &str, query: &str, link: Link) -> Vec<Suggestion> {
    let query = plain(query);
    let suggest = |heading: &Heading| {
        // These would end the link.
        let title = heading.title.replace(['[', ']', '|', '#', '^'], "");
        Suggestion {
            label: heading.title.clone(),
            detail: format!("H{}", heading.level),
            picture: None,
            action: Action::Change(link.filled(&format!("{note}#{}", title.trim()))),
        }
    };
    known.iter().filter(|heading| plain(&heading.title).contains(&query)).take(MAX_PLACES).map(suggest).collect()
}

/// The paragraphs of `content`, which is the note at `path`, or the one that is being written.
pub fn paragraphs(content: &str, path: Option<&str>, note: &str, query: &str, link: Link) -> Vec<Suggestion> {
    let wanted = plain(query);
    let typed = format!("[[#^{query}");
    let known = linkable(content);
    let is_wanted = |block: &&Linkable| {
        // The line that is being typed is no place to link to.
        let is_own = path.is_none() && block.words.contains(&typed);
        let name = block.name.as_deref().unwrap_or_default();
        !is_own && (plain(&block.words).contains(&wanted) || plain(name).contains(&wanted))
    };
    let suggest = |block: &Linkable| {
        let words: String = block.words.chars().take(MAX_WORDS).map(|c| if c == '\n' { ' ' } else { c }).collect();
        let name = block.name.clone().unwrap_or_else(|| new_name(&block.words, &known));
        let change = link.filled(&format!("{note}#^{name}"));
        let action = match (&block.name, path) {
            (Some(_), _) => Action::Change(change),
            (None, None) => Action::Change(with_name(link.text, change, naming(&block.range, &name, content))),
            (None, Some(path)) => {
                Action::Name { change, paragraph: Unnamed { path: path.to_owned(), range: block.range.clone(), name } }
            }
        };
        let detail = block.name.as_ref().map(|name| format!("^{name}")).unwrap_or_default();
        Suggestion { label: words, detail, picture: None, action }
    };
    known.iter().filter(is_wanted).take(MAX_PLACES).map(suggest).collect()
}

/// The same words always get the same name, however often the list is made.
///
/// Swift: blockID in MarkdownAutocompleteEngine.swift
fn new_name(words: &str, known: &[Linkable]) -> String {
    let is_taken = |name: &str| known.iter().any(|block| block.name.as_deref() == Some(name));
    let mut hash = words.bytes().fold(14_695_981_039_346_656_037_u64, mixed);
    loop {
        let name = base36(hash);
        if !is_taken(&name) {
            return name;
        }
        hash = mixed(hash, 0);
    }
}

const fn mixed(hash: u64, byte: u8) -> u64 {
    (hash ^ byte as u64).wrapping_mul(1_099_511_628_211)
}

/// The last six digits.
fn base36(mut number: u64) -> String {
    let mut digits = [b'0'; 6];
    for digit in digits.iter_mut().rev() {
        *digit = b"0123456789abcdefghijklmnopqrstuvwxyz"[(number % 36) as usize];
        number /= 36;
    }
    digits.into_iter().map(char::from).collect()
}

/// Makes one change of a link and of the name that its paragraph gets, so that one undo takes back both.
fn with_name(text: &str, link: Change, (at, sign): (usize, String)) -> Change {
    let Change { range, text: written, selection } = link;
    if at <= range.start {
        let between = &text[at..range.start];
        let selection = selection.start + sign.len()..selection.end + sign.len();
        Change { text: format!("{sign}{between}{written}"), range: at..range.end, selection }
    } else {
        let at = at.max(range.end);
        Change { text: format!("{written}{}{sign}", &text[range.end..at]), range: range.start..at, selection }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Link<'_> {
        let from = text.find("[[").unwrap() + 2;
        Link { text, from, cursor: from + text[from..].find([']', '\n']).unwrap_or(text.len() - from) }
    }

    fn applied(suggestion: &Suggestion, text: &str) -> String {
        match &suggestion.action {
            Action::Change(change) | Action::Name { change, .. } => change.apply(text),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn headings_go_into_the_link_without_signs_that_would_end_it() {
        let heading = |title: &str| Heading { level: 2, title: title.into(), slug: String::new(), line: 0 };
        let known = [heading("Über [das] Ganze #1"), heading("Other")];
        let text = "[[Note#ub]]";
        let found = headings(&known, "Note", "ub", link(text));
        assert_eq!((found.len(), found[0].detail.as_str()), (1, "H2"));
        assert_eq!(applied(&found[0], text), "[[Note#Über das Ganze 1]]");
    }

    #[test]
    fn a_paragraph_of_the_same_note_gets_its_name_with_the_link() {
        let text = "First words.\n\nsee [[#^wor\n\n- an item of words ^known\n\nLast words";
        let found = paragraphs(text, None, "", "wor", link(text));
        let labels: Vec<&str> = found.iter().map(|found| found.label.as_str()).collect();
        assert_eq!(labels, ["First words.", "- an item of words", "Last words"]);
        let first = applied(&found[0], text);
        let name = first.split_once("[[#^").unwrap().1.split_once("]]").unwrap().0.to_owned();
        assert_eq!(name.len(), 6);
        assert!(first.starts_with(&format!("First words. ^{name}\n\nsee [[#^{name}]]\n")), "{first}");
        assert!(applied(&found[1], text).contains("see [[#^known]]\n"));
        let last = applied(&found[2], text);
        let name = last.rsplit('^').next().unwrap();
        assert!(
            last.contains(&format!("see [[#^{name}]]\n")) && last.ends_with(&format!("Last words ^{name}")),
            "{last}"
        );
    }

    #[test]
    fn a_paragraph_of_another_note_is_named_there() {
        let (text, other) = ("[[Other#^", "One.\n\nTwo.");
        let found = paragraphs(other, Some("Other.md"), "Other", "", link(text));
        let Action::Name { paragraph, .. } = &found[1].action else { panic!("{found:?}") };
        assert_eq!(applied(&found[1], text), format!("[[Other#^{}]]", paragraph.name));
        assert_eq!(paragraph.naming(other).unwrap().apply(other), format!("One.\n\nTwo. ^{}", paragraph.name));
        assert_eq!(paragraph.naming("Something else is there now."), None);
        assert_eq!(paragraph.naming("One.\n\nTwo. ^has-one"), None);
    }

    #[test]
    fn names_are_stable_and_never_taken_twice() {
        let block = |name: &str| Linkable { range: 0..0, name: Some(name.into()), words: String::new() };
        let name = new_name("the same words", &[]);
        assert_eq!(name, new_name("the same words", &[]));
        assert_ne!(name, new_name("the same words", &[block(&name)]));
    }
}
