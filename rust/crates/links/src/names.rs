//! The documents of a workspace by name, and which of them a link means.
//!
//! Answers come only from the list of known documents, so no link can reach a file outside the workspace.

use model::{
    document::{DocumentKind, untagged},
    file::{file_name, file_stem, parent_of},
};
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;

#[derive(Default)]
pub(crate) struct Names {
    /// Folded names to paths, for links that name a document without its folder.
    by_name: HashMap<String, Vec<String>>,
    /// Folded paths to paths. Some disks have both `Plan.md` and `plan.md`.
    by_path: HashMap<String, Vec<String>>,
    /// Other names that notes have in their properties.
    by_alias: HashMap<String, Vec<String>>,
}

impl Names {
    pub fn of(paths: impl IntoIterator<Item = String>) -> Self {
        let mut names = Self::default();
        for path in paths {
            let name = file_name(&path);
            let mut spellings = vec![fold(name), fold(&untagged_name(name))];
            if DocumentKind::detect(&path) == Some(DocumentKind::Markdown) {
                spellings.push(fold(untagged(file_stem(name))));
            }
            spellings.sort();
            spellings.dedup();
            for spelling in spellings {
                names.by_name.entry(spelling).or_default().push(path.clone());
            }
            names.by_path.entry(fold(&path)).or_default().push(path);
        }
        names
    }

    pub fn add_alias(&mut self, alias: &str, path: &str) {
        self.by_alias.entry(fold(alias)).or_default().push(path.to_owned());
    }

    /// Finds the document a link in `source` names, as written but without its anchor.
    pub fn find(&self, target: &str, wiki: bool, source: &str) -> Option<&str> {
        let target = target.replace('\\', "/");
        let folder = parent_of(source);
        // A leading slash means the workspace's own folder, never the computer's.
        let starts: &[&str] = if target.starts_with('/') {
            &[""]
        } else if wiki {
            &[folder, ""]
        } else {
            &[folder]
        };
        let target = target.trim_start_matches('/');
        let found = starts.iter().find_map(|start| self.known(&normalize(start, target)?));
        if found.is_some() || target.contains('/') || !wiki {
            return found;
        }
        // A wikilink may leave the folder out. The closest document with that name wins, and one whose tag was left
        // out as well comes last.
        let wanted = fold(target);
        let is_exact = |path: &str| [file_name(path), file_stem(path)].iter().any(|name| fold(name) == wanted);
        let closeness = |path: &&String| {
            (!is_exact(path), parent_of(path) != folder, path.matches('/').count(), path.len(), (*path).clone())
        };
        // The name of a file always wins over what another note is called as well.
        let named = self.by_name.get(&wanted).or_else(|| self.by_alias.get(&wanted))?;
        named.iter().min_by_key(closeness).map(String::as_str)
    }

    fn known(&self, path: &str) -> Option<&str> {
        let folded = fold(path);
        let exact = self.by_path.get(&folded).and_then(|all| all.iter().find(|known| *known == path));
        let known = exact.or_else(|| {
            [folded.clone(), format!("{folded}.md")].iter().find_map(|path| self.by_path.get(path)?.first())
        });
        known.map(String::as_str)
    }

    /// Whether another document can be named the same way.
    pub fn is_shared(&self, path: &str) -> bool {
        spellings(file_name(path)).iter().any(|name| self.by_name.get(name).is_some_and(|all| all.len() > 1))
    }
}

/// Every way a link can spell the name of a file.
pub(crate) fn spellings(name: &str) -> [String; 4] {
    let plain = untagged_name(name);
    [fold(name), fold(file_stem(name)), fold(&plain), fold(file_stem(&plain))]
}

/// `Plan #todo.md` is `Plan.md`.
pub(crate) fn untagged_name(name: &str) -> String {
    let stem = file_stem(name);
    format!("{}{}", untagged(stem), &name[stem.len()..])
}

/// Whether people would say that these are the same name.
pub fn same_name(a: &str, b: &str) -> bool {
    fold(a) == fold(b)
}

/// Ignores case and the different ways of storing "ü".
pub(crate) fn fold(text: &str) -> String {
    text.nfc().collect::<String>().to_lowercase()
}

/// Joins and tidies a relative path. `None` when it climbs out of the workspace.
fn normalize(folder: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(target.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(paths: &[&str]) -> Names {
        Names::of(paths.iter().map(|path| (*path).to_owned()))
    }

    #[test]
    fn a_tag_in_the_name_breaks_no_link() {
        let names = names(&["Essay #todo.md", "Note.md", "img/a #done.png"]);
        assert_eq!(names.find("Essay", true, "Note.md"), Some("Essay #todo.md"));
        assert_eq!(names.find("essay.md", true, "Note.md"), Some("Essay #todo.md"));
        assert_eq!(names.find("a.png", true, "Note.md"), Some("img/a #done.png"));
    }

    #[test]
    fn the_exact_name_wins_over_a_tagged_one() {
        let names = names(&["A/Plan #todo.md", "Longer/and deeper/Plan.md"]);
        assert_eq!(names.find("Plan", true, "Home.md"), Some("Longer/and deeper/Plan.md"));
    }

    #[test]
    fn follows_the_rules_people_know_from_other_note_apps() {
        let names = names(&["Intro.md", "a/Intro.md", "a/b/Note.md", "a/Übung.pdf", "x/y/Deep.md"]);
        let find = |target, wiki| names.find(target, wiki, "a/b/Note.md");
        assert_eq!(find("deep", true), Some("x/y/Deep.md"));
        assert_eq!(find("deep", false), None, "plain links need the folder");
        assert_eq!(find("Intro", true), Some("Intro.md"), "the workspace's folder comes first");
        assert_eq!(find("../Intro.md", false), Some("a/Intro.md"));
        assert_eq!(find("/Intro.md", false), Some("Intro.md"));
        assert_eq!(find("u\u{308}bung.pdf", true), Some("a/Übung.pdf"));
        assert_eq!(find("../../../etc/passwd", false), None);
    }

    #[test]
    fn names_that_differ_in_case_only_stay_apart() {
        let names = names(&["Plan.md", "plan.md"]);
        assert_eq!(names.find("Plan.md", false, "Home.md"), Some("Plan.md"));
        assert_eq!(names.find("plan.md", false, "Home.md"), Some("plan.md"));
    }
}
