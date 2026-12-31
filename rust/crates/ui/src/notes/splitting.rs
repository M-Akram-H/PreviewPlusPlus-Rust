//! Moves a part of a note into a note of its own.
//!
//! Swift: extractSelectionToNote in WorkspaceSessionController+NewNotes.swift

use super::{editing::Change, editor::Editor};
use leptos::{prelude::*, task::spawn_local};
use model::file::{FileOperation, file_name, parent_of};

const MAX_NAME: usize = 80;

impl Editor {
    /// The new note is beside this one, and a link to it takes the place of the words.
    pub fn move_to_new_note(self) {
        let (app, project) = (self.document.app, self.document.project);
        let (range, note) = (self.selection(), self.document.path.get_untracked());
        if range.is_empty() {
            return app.tell("Select the text to move into a new note first.");
        }
        if !untrack(|| app.keeps_notes()) {
            return app.tell("Notes can only be split inside a workspace.");
        }
        let words = self.document.text.with_untracked(|text| text[range.clone()].to_owned());
        let parent = parent_of(&note).to_owned();
        let operation = FileOperation::WriteNote { parent, name: note_name(&words), text: words.clone() };
        app.operate(operation, move |path| {
            let Some(path) = path else { return };
            spawn_local(async move {
                let link = match project.links_to(std::slice::from_ref(&path), &note).await {
                    Ok(links) => links.join(""),
                    Err(error) => return app.report(error),
                };
                // Somebody may have gone on writing in the meantime. Then nothing gets lost, it is only there twice.
                let is_there =
                    self.document.text.try_with_untracked(|text| text.get(range.clone()) == Some(words.as_str()));
                if is_there != Some(true) {
                    return;
                }
                let end = if words.ends_with('\n') { "\n" } else { "" };
                self.apply(Change::insert(range, &format!("{link}{end}")));
                app.tell(format!("Moved to “{}”", file_name(&path)));
            });
        });
    }
}

/// The first line, without the signs that make it a heading or an item, and without what neither a file name nor a
/// link can have.
fn note_name(text: &str) -> String {
    let line = text.lines().find(|line| !line.trim().is_empty()).unwrap_or_default();
    let is_wanted = |char: &char| !"/\\:#^[]|*`%?\"<>".contains(*char) && !char.is_control();
    let words: String = without_sign(line.trim_start()).chars().filter(is_wanted).collect();
    let name: String = words.trim_matches(['.', ' ', '\t']).chars().take(MAX_NAME).collect();
    let name = name.trim_end_matches(['.', ' ']);
    if name.is_empty() { "New Note".to_owned() } else { name.to_owned() }
}

fn without_sign(line: &str) -> &str {
    if let Some(words) = line.strip_prefix('>') {
        return words;
    }
    let sign = line.find([' ', '\t']).unwrap_or(line.len());
    let (sign, words) = line.split_at(sign);
    let is_numbered = |end| sign.strip_suffix(end).is_some_and(|digits: &str| is_all(digits, |c| c.is_ascii_digit()));
    if matches!(sign, "-" | "*" | "+") {
        let words = words.trim_start();
        let is_box = words.starts_with('[') && words.chars().nth(2) == Some(']');
        return if is_box { &words[words.find(']').map_or(0, |end| end + 1)..] } else { words };
    }
    let is_heading = sign.len() <= 6 && is_all(sign, |c| c == '#');
    if is_heading || is_numbered('.') || is_numbered(')') { words } else { line }
}

fn is_all(text: &str, test: impl Fn(char) -> bool) -> bool {
    !text.is_empty() && text.chars().all(test)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_named_after_its_first_line() {
        assert_eq!(note_name("\n  - [ ] Buy *milk*/eggs?\nmore"), "Buy milkeggs");
        assert_eq!(note_name("## Part: one\ntext"), "Part one");
        assert_eq!(note_name("12) twelve."), "twelve");
        assert_eq!(note_name("- [x] ü"), "ü");
        assert_eq!(note_name("> #tag words"), "tag words");
        assert_eq!(note_name("1986 was hot"), "1986 was hot");
        assert_eq!(note_name("..."), "New Note");
        assert_eq!(note_name(&"a".repeat(200)).len(), 80);
    }
}
