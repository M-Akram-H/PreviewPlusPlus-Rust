//! Ways to write a link, the one closest to how it was typed first.

use crate::names::{fold, untagged_name};
use model::file::{file_name, file_stem, parent_of};
use percent_encoding::{AsciiSet, CONTROLS, NON_ALPHANUMERIC, utf8_percent_encode};

/// The way from a note to a file, with `..` where it leads upwards.
pub(crate) fn relative(note: &str, file: &str) -> String {
    let parts = |path: &str| path.split('/').filter(|part| !part.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let (from, to) = (parts(parent_of(note)), parts(file));
    let shared = from.iter().zip(&to).take_while(|(from, to)| from == to).count();
    let up = std::iter::repeat_n("..".to_owned(), from.len() - shared);
    up.chain(to.into_iter().skip(shared)).collect::<Vec<_>>().join("/")
}

/// What would end a path or change it.
pub(crate) const PLAIN: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~')
    .remove(b'!')
    .remove(b'$')
    .remove(b'&')
    .remove(b'\'')
    .remove(b'*')
    .remove(b'+')
    .remove(b',')
    .remove(b';')
    .remove(b'=')
    .remove(b':')
    .remove(b'@')
    .remove(b'/');
const ANGLED: &AsciiSet = &CONTROLS.add(b'%').add(b'#').add(b'<').add(b'>').add(b'\\');

/// A link that needs another target.
pub struct Change<'a> {
    /// The path as it was typed, decoded.
    pub typed: &'a str,
    /// The document it led to, by the path from then.
    pub before: &'a str,
    /// That document, by its path from now.
    pub goal: &'a str,
    /// The note that the link is in.
    pub note: &'a str,
}

impl Change<'_> {
    /// Targets for between `[[` and `]]`, without an anchor.
    pub fn wiki(&self) -> Vec<String> {
        let typed = folder_of(self.typed);
        let (from_root, relative) = (folder_of(self.goal).to_owned(), self.relative_folder());
        let began_at_root = fold(typed) == fold(folder_of(self.before));
        let (first, second) =
            if began_at_root || typed.is_empty() { (from_root, relative) } else { (relative, from_root) };
        let names = self.names();
        let folders = [typed.to_owned(), first, second, String::new()];
        folders.iter().flat_map(|folder| names.iter().map(move |name| format!("{folder}{name}"))).collect()
    }

    /// Targets for between `(` and `)`, without an anchor. `written` is how the old one was encoded.
    pub fn markdown(&self, written: &str, is_angled: bool) -> Vec<String> {
        let folders = if self.typed.starts_with('/') {
            vec![format!("/{}", folder_of(self.goal))]
        } else {
            vec![folder_of(self.typed).to_owned(), self.relative_folder()]
        };
        let names = self.names();
        // Other programs understand umlauts either way. The user has decided which one they like to read.
        let encode = |path: String| {
            if is_angled { encoded(&path, ANGLED, true) } else { encoded(&path, PLAIN, !written.is_ascii()) }
        };
        folders.iter().flat_map(|folder| names.iter().map(move |name| format!("{folder}{name}"))).map(encode).collect()
    }

    /// `[label](path#anchor)`, for names that cannot be written between `[[` and `]]`. `label` comes with its bar.
    pub fn instead_of_wiki(&self, embed: bool, anchor: &str, label: Option<&str>) -> String {
        let name = untagged_name(file_name(self.goal));
        let name = file_stem(&name).replace('[', "(").replace(']', ")");
        let words = label.map(|label| label.trim_start_matches('\\').trim_start_matches('|'));
        let (sign, label) = match (embed, label) {
            // Behind the bar there may be a width, which stays where it is.
            (true, label) => ("!", format!("{name}{}", label.unwrap_or_default())),
            (false, _) => ("", words.unwrap_or(&name).to_owned()),
        };
        let path = encoded(&self.relative(), PLAIN, false);
        let anchor =
            anchor.strip_prefix('#').map(|anchor| format!("#{}", encoded(anchor, PLAIN, false))).unwrap_or_default();
        format!("{sign}[{label}]({path}{anchor})")
    }

    /// The new name, with or without its extension, whichever way the link was typed.
    fn names(&self) -> Vec<String> {
        let full = file_name(self.goal).to_owned();
        let full = [full.clone(), untagged_name(&full)];
        let extension = &file_name(self.before)[file_stem(self.before).len()..];
        if !extension.is_empty() && fold(self.typed).ends_with(&fold(extension)) {
            return full.into();
        }
        full.iter().map(|name| file_stem(name).to_owned()).chain(full.iter().cloned()).collect()
    }

    fn relative(&self) -> String {
        relative(self.note, self.goal)
    }

    fn relative_folder(&self) -> String {
        folder_of(&self.relative()).to_owned()
    }
}

/// Everything up to the last slash, and that one as well.
fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..=slash])
}

/// `keeps_letters` leaves everything alone that is no ASCII.
pub(crate) fn encoded(path: &str, signs: &'static AsciiSet, keeps_letters: bool) -> String {
    let encode = |char: char| {
        if keeps_letters && !char.is_ascii() {
            char.to_string()
        } else {
            utf8_percent_encode(char.encode_utf8(&mut [0; 4]), signs).to_string()
        }
    };
    path.chars().map(encode).collect()
}
