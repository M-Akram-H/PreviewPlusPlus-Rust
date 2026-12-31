//! What can be searched: the commands of the menus, then the keys that belong to one place.
//!
//! Swift: ShortcutGuideCatalog in ShortcutGuideView.swift

use crate::{
    commands::{Command, MENUS, MenuEntry},
    state::App,
};
use leptos::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub section: &'static str,
    pub title: String,
    /// Alternatives, each as its caps. Many commands have none.
    pub keys: Vec<Vec<String>>,
    /// What happens with Enter. `None` for keys that only mean something where they are pressed.
    pub command: Option<Command>,
}

impl Entry {
    fn matches(&self, query: &str) -> bool {
        if let Some(chord) = chord(query) {
            return self.keys.iter().any(|keys| sorted(keys.iter().map(|key| canonical(key)).collect()) == chord);
        }
        let keys = self.keys.iter().flatten().map(|key| format!("{key} {}", names(key))).collect::<Vec<_>>().join(" ");
        let text = format!("{} {} {keys}", self.title, self.section).to_lowercase();
        query.split_whitespace().all(|word| text.contains(&word.to_lowercase()))
    }
}

/// The keys in "Ctrl+Shift+B", in an order that does not matter. `None` if these are words.
fn chord(query: &str) -> Option<Vec<String>> {
    let query = query.trim();
    let mut keys: Vec<String> = query.split('+').map(str::trim).filter(|key| !key.is_empty()).map(canonical).collect();
    if query.ends_with("++") {
        keys.push("+".to_owned());
    }
    (query.contains('+') && keys.len() > 1).then(|| sorted(keys))
}

fn sorted(mut keys: Vec<String>) -> Vec<String> {
    keys.sort_unstable();
    keys
}

/// One name for each key, whatever it is called.
fn canonical(key: &str) -> String {
    let key = key.to_lowercase();
    let name = match key.as_str() {
        "control" => "ctrl",
        "⇧" => "shift",
        "↩" | "return" => "enter",
        "escape" => "esc",
        "⌫" => "backspace",
        "delete" => "del",
        "⇥" => "tab",
        "←" => "left",
        "→" => "right",
        "↑" => "up",
        "↓" => "down",
        _ => return key,
    };
    name.to_owned()
}

/// What people may call a key.
fn names(key: &str) -> &'static str {
    match canonical(key).as_str() {
        "ctrl" => "control",
        "shift" => "shift",
        "enter" => "return enter",
        "esc" => "escape esc",
        "backspace" => "backspace",
        "del" => "delete",
        "tab" => "tab",
        "left" => "left",
        "right" => "right",
        "up" => "up",
        "down" => "down",
        _ => "",
    }
}

/// The ones a beginner needs most, on top while nothing is searched.
const COMMON: [Command; 6] = [
    Command::QuickOpen,
    Command::FindInWorkspace,
    Command::OpenFile,
    Command::Find,
    Command::ToggleLeftIsland,
    Command::DarkPages,
];

/// Handled where they are typed, so there is no command for them.
/// How the keys are written says [`keys`].
const CONTEXTUAL: &[(&str, &str, &str)] = &[
    ("Tabs and Navigation", "Close the Highlighted Tab in the Switcher", "Ctrl ⇥ W"),
    ("Tabs and Navigation", "Open the Highlighted Tab in a Split Pane", "Ctrl ⇥ S"),
    ("Quick Open", "Select the Previous or Next Result", "↑ / ↓"),
    ("Quick Open", "Open the Selected Result in a Tab", "↩"),
    ("Quick Open", "Open the Selected Result in a Split", "Ctrl ↩"),
    ("Quick Open", "Change Search Scope with an Empty Query", "⌫"),
    ("Find in Workspace", "Search This Computer with an Empty Query", "⌫"),
    ("Find Options", "Match Case", "Ctrl Alt C"),
    ("Find Options", "Whole Word", "Ctrl Alt W"),
    ("Find Options", "Regular Expression", "Ctrl Alt R"),
    ("Find Options", "Relaxed Matching", "Ctrl Alt L"),
    ("New Document", "Switch Between Markdown, PDF, and Code", "⇥"),
    ("EPUB Reading", "Previous or Next Chapter", "← / →"),
    ("EPUB Reading", "Scroll the Chapter", "↑ / ↓"),
    ("PDF Reading", "Previous or Next Page", "← / →"),
    ("PDF Reading", "Scroll or Change Page, Depending on Layout", "↑ / ↓"),
    ("PDF Tools", "Cycle the Active Annotation Color", "Alt ↑ / Alt ↓"),
    ("PDF Tools", "Remove the Selected Annotation", "Del / ⌫"),
    ("PDF Tools", "Put the Tool Away", "Esc"),
    ("Sidebar", "Rename the Selected File", "F2"),
    ("Sidebar", "Move the Selected File to the Trash", "Del"),
    ("Markdown", "Link to Another Document", "[ ["),
    ("Markdown", "Insert a Block or a Formula", "/"),
    ("Markdown", "Next or Previous Box of a Formula", "⇥ / ⇧ ⇥"),
    ("Code", "Indent the Selected Lines, or the Other Way", "⇥ / ⇧ ⇥"),
    ("Code", "Make Lines a Comment, or Code Again", "Ctrl /"),
    ("Code", "Duplicate the Line or the Selection", "Ctrl D"),
    ("Code", "Move Lines Up or Down", "Alt ↑ / Alt ↓"),
    ("Code", "Go to a Line, While Nothing Is Searched", "Ctrl G"),
    ("Code", "Start of the Code, Then of the Line", "Home"),
];

/// What Vim's keys do, while they are wanted.
const VIM: &[(&str, &str)] = &[
    ("Go to the Pane on the Left or Right", "Ctrl W H / Ctrl W L"),
    ("Go to the Terminal", "Ctrl W J"),
    ("Go to the Next Pane", "Ctrl W W"),
    ("Split Pane", "Ctrl W V"),
    ("Close Split Pane", "Ctrl W C"),
    ("Keep Only This Pane", "Ctrl W O"),
    ("Make Panes the Same Width", "Ctrl W ="),
    ("Move Down or Up in the Left Pane or Document", "J / K"),
    ("Close or Open a Folder in the Left Pane", "H / L"),
    ("First or Last Row in the Left Pane", "G G / ⇧ G"),
    ("Open the Selected File", "O / ↩"),
    ("Back to the Document", "Esc"),
    ("Scroll a PDF, Book, or Image", "J / K"),
    ("Previous or Next Page or Chapter", "H / L"),
    ("Go to a PDF Page by Its Number", "1 2 ⇧ G"),
    ("Start or End of the Document", "G G / ⇧ G"),
    ("Scroll a Whole Screen", "Ctrl F / Ctrl B"),
    ("Type Before or After the Cursor", "I / A"),
    ("Type at the Start or End of the Line", "⇧ I / ⇧ A"),
    ("New Line Below or Above", "O / ⇧ O"),
    ("Back to Normal Mode", "Esc / Ctrl ["),
    ("Move by Character or Line", "H / J / K / L"),
    ("Next or Previous Word", "W / B"),
    ("Start or End of the Line", "0 / $"),
    ("Scroll Half a Screen", "Ctrl D / Ctrl U"),
    ("Delete, Copy, or Change a Line", "D D / Y Y / C C"),
    ("Delete a Word", "D W"),
    ("Paste After or Before the Cursor", "P / ⇧ P"),
    ("Select Text or Lines", "V / ⇧ V"),
    ("Undo or Redo", "U / Ctrl R"),
    ("Repeat the Last Change", "."),
    ("Find, Then Next or Previous Match", "/ / N / ⇧ N"),
];

/// "↑ / ↓" are two ways, "Ctrl ⇥ W" is one of three keys. A "/" can also be a key itself.
fn keys(keys: &str) -> Vec<Vec<String>> {
    let parts = |keys: &str| keys.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let (slash, rest) = match keys.strip_prefix('/') {
        Some(rest) => (Some(parts("/")), rest.strip_prefix(" / ").unwrap_or(rest)),
        None => (None, keys),
    };
    slash.into_iter().chain((!rest.is_empty()).then(|| rest.split(" / ").map(parts)).into_iter().flatten()).collect()
}

pub fn entries(app: App) -> Vec<Entry> {
    let known = |command: Command, section: &'static str| Entry {
        section,
        title: command.title().to_owned(),
        keys: command.shown_keys(app).map(|keys| keys.parts()).into_iter().collect(),
        command: Some(command),
    };
    // Bold is the same in both menus.
    let is_new = |section: &str, command: &Command| {
        section != "Rich Text" || !matches!(command, Command::Bold | Command::Italic)
    };
    let in_menus = MENUS.iter().flat_map(|menu| {
        let commands = menu.entries.iter().flat_map(MenuEntry::commands);
        commands
            .filter(|command| is_new(menu.title, command) && command.is_offered(app))
            .map(|command| known(*command, menu.title))
    });
    let switcher = [Command::SwitchTab, Command::SwitchTabBack];
    let switcher = switcher.into_iter().map(|command| known(command, "Tabs and Navigation"));
    let contextual = CONTEXTUAL.iter().map(|(section, title, shortcut)| Entry {
        section,
        title: (*title).to_owned(),
        keys: keys(shortcut),
        command: None,
    });
    // Named so that nobody takes them for shortcuts that work everywhere.
    let has_vim = app.settings.with(|settings| settings.notes.vim);
    let vim = VIM.iter().filter(|_| has_vim).map(|(title, shortcut)| Entry {
        section: "Vim",
        title: format!("Vim: {title}"),
        keys: keys(shortcut),
        command: None,
    });
    in_menus.chain(switcher).chain(contextual).chain(vim).collect()
}

/// The entries that contain every word of `query`, by section.
pub fn sections(all: &[Entry], query: &str) -> Vec<(&'static str, Vec<Entry>)> {
    let is_browsing = query.trim().is_empty();
    // Commands without a shortcut come up in a search. Listing them all would bury the shortcuts.
    let matches = |entry: &&Entry| if is_browsing { !entry.keys.is_empty() } else { entry.matches(query) };
    let common = |entry: &Entry| is_browsing && entry.command.is_some_and(|command| COMMON.contains(&command));
    let (first, rest): (Vec<Entry>, Vec<Entry>) = all.iter().filter(matches).cloned().partition(common);
    let mut names: Vec<&'static str> = rest.iter().map(|entry| entry.section).collect();
    names.sort_unstable();
    names.dedup();
    let named = names
        .into_iter()
        .map(|name| (name, rest.iter().filter(|entry| entry.section == name).cloned().collect::<Vec<_>>()));
    let common = (!first.is_empty()).then_some(("Common Shortcuts", first));
    common.into_iter().chain(named).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(section: &'static str, title: &str, keys: &[&str]) -> Entry {
        let caps = keys.iter().map(|key| (*key).to_owned()).collect::<Vec<_>>();
        let keys = Some(caps).filter(|caps| !caps.is_empty()).into_iter().collect();
        Entry { section, title: title.into(), keys, command: None }
    }

    #[test]
    fn finds_by_name_section_and_keys() {
        let all = [entry("View", "Zoom In", &["Ctrl", "+"]), entry("File", "Save", &["Ctrl", "S"])];
        let titles = |query: &str| {
            let found = sections(&all, query);
            found.into_iter().flat_map(|(_, entries)| entries).map(|entry| entry.title).collect::<Vec<_>>()
        };
        assert_eq!(titles(""), ["Save", "Zoom In"]);
        assert_eq!(titles("zoom view"), ["Zoom In"]);
        assert_eq!(titles("ctrl+s"), ["Save"]);
        assert!(titles("nothing").is_empty());
    }

    #[test]
    fn keys_are_found_by_any_of_their_names() {
        let all = [
            entry("File", "Save", &["Ctrl", "S"]),
            entry("File", "Save As", &["Ctrl", "Shift", "S"]),
            entry("Edit", "Undo", &["Ctrl", "⌫"]),
            entry("View", "Zoom In", &["Ctrl", "+"]),
        ];
        let titles = |query: &str| {
            sections(&all, query)
                .into_iter()
                .flat_map(|(_, entries)| entries)
                .map(|entry| entry.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(titles("Ctrl + S"), ["Save"], "exactly these keys");
        assert_eq!(titles("shift+control+s"), ["Save As"]);
        assert_eq!(titles("backspace"), ["Undo"]);
        assert_eq!(titles("ctrl++"), ["Zoom In"]);
    }

    #[test]
    fn commands_without_keys_only_come_up_in_a_search() {
        let all = [entry("File", "Save", &["Ctrl", "S"]), entry("Markdown", "Fold All Headings", &[])];
        assert_eq!(sections(&all, " ").len(), 1);
        assert_eq!(sections(&all, "fold")[0].1[0].title, "Fold All Headings");
    }

    #[test]
    fn a_slash_is_a_key_or_an_or() {
        assert_eq!(keys("/"), [["/"]]);
        assert_eq!(keys("↑ / ↓"), [["↑"], ["↓"]]);
        assert_eq!(keys("/ / N / ⇧ N"), [vec!["/"], vec!["N"], vec!["⇧", "N"]]);
    }

    #[test]
    fn common_ones_come_first_and_only_once() {
        let find = Entry { command: Some(Command::Find), ..entry("Edit", Command::Find.title(), &["Ctrl", "F"]) };
        let all = [find, entry("Edit", "Undo", &["Ctrl", "Z"])];
        let found = sections(&all, "");
        assert_eq!(found[0].0, "Common Shortcuts");
        assert_eq!(found[1].1.len(), 1);
        assert_eq!(sections(&all, "find")[0].0, "Edit");
    }
}
