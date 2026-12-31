use crate::names::Names;
use library::{Folder, Result, all_paths};
use markdown::{NoteLink, Outline, outline, split_anchor};
use model::{
    document::DocumentKind,
    embed::is_attachment,
    link::{Alias, Mention, NoteNames, TagCount},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs,
    time::SystemTime,
};

/// Notes longer than this are not worth holding up everything else for.
const MAX_NOTE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Default)]
pub struct Index {
    pub(crate) entries: BTreeMap<String, Entry>,
    /// Files for other apps, such as a Word document. They have no place in the graph, but links lead to them.
    attachments: BTreeSet<String>,
    pub(crate) names: Names,
}

pub(crate) struct Entry {
    pub kind: DocumentKind,
    modified: Option<SystemTime>,
    pub outline: Outline,
    /// The note's lines, for snippets.
    pub lines: Vec<String>,
}

impl Index {
    /// Catches up with the disk, reading only notes that changed.
    pub fn refresh(&mut self, folder: &Folder) -> Result<()> {
        let mut previous = std::mem::take(&mut self.entries);
        self.attachments.clear();
        for (path, kind) in all_paths(folder)? {
            let Some(kind) = kind else {
                self.attachments.extend(Some(path).filter(|path| is_attachment(path)));
                continue;
            };
            let metadata = folder.existing(&path).and_then(|real| Ok(fs::metadata(real)?)).ok();
            let modified = metadata.as_ref().and_then(|metadata| metadata.modified().ok());
            let entry = match previous.remove(&path) {
                Some(entry) if entry.modified == modified && modified.is_some() => entry,
                _ => {
                    let is_note = kind == DocumentKind::Markdown;
                    let is_small = metadata.is_some_and(|metadata| metadata.len() <= MAX_NOTE_BYTES);
                    let text = if is_note && is_small { library::read_text(folder, &path).ok() } else { None };
                    let text = text.map(|file| file.text).unwrap_or_default();
                    Entry { kind, modified, outline: outline(&text), lines: text.lines().map(str::to_owned).collect() }
                }
            };
            self.entries.insert(path, entry);
        }
        self.names = Names::of(self.paths().cloned());
        for (path, entry) in &self.entries {
            entry.outline.aliases.iter().for_each(|alias| self.names.add_alias(alias, path));
        }
        Ok(())
    }

    /// Everything that a link can lead to.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &String> {
        self.entries.keys().chain(&self.attachments)
    }

    /// Where a link in the document `source` leads.
    pub(crate) fn resolve(&self, link: &NoteLink, source: &str) -> Option<String> {
        let (path, _) = split_anchor(&link.target, link.wiki);
        if path.is_empty() { Some(source.to_owned()) } else { self.find(&path, link.wiki, source) }
    }

    /// Finds the document a link in `source` names, as written but without its anchor.
    pub fn find(&self, target: &str, wiki: bool, source: &str) -> Option<String> {
        self.names.find(target, wiki, source).map(str::to_owned)
    }

    /// Notes that link to `path`.
    pub fn backlinks(&self, path: &str) -> Vec<Mention> {
        self.mentions(|source, outline| {
            let links = outline.links.iter();
            links.filter(|link| self.resolve(link, source).as_deref() == Some(path)).map(|link| link.line).collect()
        })
        .into_iter()
        .filter(|mention| mention.path != path)
        .collect()
    }

    /// Uses of a tag. `#project` also finds `#project/app`.
    pub fn tagged(&self, tag: &str) -> Vec<Mention> {
        let wanted = tag.to_lowercase();
        self.mentions(|_, outline| {
            let is_wanted =
                |name: &str| name.strip_prefix(&wanted).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
            outline.tags.iter().filter(|tag| is_wanted(&tag.name.to_lowercase())).map(|tag| tag.line).collect()
        })
    }

    /// Swift: namesInWorkspace in WorkspaceSessionController+LinkedNotes.swift
    pub fn note_names(&self) -> NoteNames {
        let aliases = self.entries.iter().flat_map(|(path, entry)| {
            entry.outline.aliases.iter().map(|name| Alias { name: name.clone(), path: path.clone() })
        });
        let mut aliases: Vec<Alias> = aliases.collect();
        aliases.sort_by_cached_key(|alias| alias.name.to_lowercase());
        NoteNames { aliases, tags: self.tags() }
    }

    /// The most used first, with the number of notes that have them (Swift: tagCounts in WorkspaceLinkIndex+Links.swift).
    fn tags(&self) -> Vec<TagCount> {
        // The first spelling found stands for all of them.
        let mut counts: BTreeMap<String, TagCount> = BTreeMap::new();
        for entry in self.entries.values() {
            let mut seen = HashSet::new();
            for tag in &entry.outline.tags {
                let name = tag.name.to_lowercase();
                if seen.insert(name.clone()) {
                    counts.entry(name).or_insert_with(|| TagCount { name: tag.name.clone(), count: 0 }).count += 1;
                }
            }
        }
        let mut tags: Vec<TagCount> = counts.into_values().collect();
        tags.sort_by_key(|tag| std::cmp::Reverse(tag.count));
        tags
    }

    /// One mention per line, however often the line matches.
    fn mentions(&self, matching_lines: impl Fn(&str, &Outline) -> HashSet<usize>) -> Vec<Mention> {
        let mut mentions = Vec::new();
        for (path, entry) in &self.entries {
            let mut lines: Vec<usize> = matching_lines(path, &entry.outline).into_iter().collect();
            lines.sort_unstable();
            mentions.extend(lines.into_iter().map(|line| Mention {
                path: path.clone(),
                line,
                snippet: entry.lines.get(line).map(|text| text.trim().to_owned()).unwrap_or_default(),
            }));
        }
        mentions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use library::write_new;

    fn workspace(files: &[(&str, &str)]) -> (tempfile::TempDir, Folder, Index) {
        let temp = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = temp.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let folder = Folder::open(temp.path()).unwrap();
        let mut index = Index::default();
        index.refresh(&folder).unwrap();
        (temp, folder, index)
    }

    #[test]
    fn finds_backlinks_across_folders() {
        let (_temp, folder, mut index) = workspace(&[
            ("week1/Vectors.md", "# Vectors\nSelf: [[Vectors]]"),
            ("week2/Matrices.md", "intro\nBuilds on [[vectors]] and [again](../week1/Vectors.md)."),
            ("slides.pdf", ""),
        ]);
        let expected = Mention {
            path: "week2/Matrices.md".into(),
            line: 1,
            snippet: "Builds on [[vectors]] and [again](../week1/Vectors.md).".into(),
        };
        assert_eq!(index.backlinks("week1/Vectors.md"), [expected]);
        assert!(index.backlinks("slides.pdf").is_empty());

        write_new(&folder, "", "New.md", b"[[slides.pdf#page=2]]").unwrap();
        index.refresh(&folder).unwrap();
        assert_eq!(index.backlinks("slides.pdf")[0].path, "New.md");
    }

    #[test]
    fn links_lead_to_files_of_other_apps_but_never_to_programs() {
        let (_temp, _folder, index) =
            workspace(&[("a.md", "[[Letter.docx]] [[tool.exe]]"), ("in/Letter.docx", ""), ("tool.exe", "")]);
        assert_eq!(index.find("Letter.docx", true, "a.md"), Some("in/Letter.docx".into()));
        assert_eq!(index.find("in/Letter.docx", false, "a.md"), Some("in/Letter.docx".into()));
        assert_eq!(index.find("tool.exe", true, "a.md"), None);
        assert_eq!(index.backlinks("in/Letter.docx").len(), 1);
        let graph = index.graph(|_| false);
        assert_eq!((graph.nodes.len(), graph.edges.len(), graph.missing.len()), (1, 0, 0));
    }

    /// Swift: aliases in WorkspaceLinkResolver.swift
    #[test]
    fn a_note_is_found_by_its_other_names_unless_a_file_has_one() {
        let algebra = "---\naliases: [LA, Plan]\n---\n";
        let (_temp, _folder, index) = workspace(&[("Algebra.md", algebra), ("x/Plan.md", ""), ("a.md", "[[la#Part]]")]);
        assert_eq!(index.find("la", true, "a.md"), Some("Algebra.md".into()));
        assert_eq!(index.find("la", false, "a.md"), None);
        assert_eq!(index.find("Plan", true, "a.md"), Some("x/Plan.md".into()));
        assert_eq!(index.backlinks("Algebra.md").len(), 1);
    }

    #[test]
    fn the_graph_knows_notes_that_are_still_missing() {
        let (_temp, _folder, index) =
            workspace(&[("a.md", "[[b]] [[Later#Idea]] ![[gone.png]] [site](https://example.com)"), ("b.md", "[[a]]")]);
        let graph = index.graph(|_| false);
        assert_eq!(graph.edges, [(0, 1)]);
        assert_eq!(graph.missing, [(0, "Later".to_owned())]);
    }

    #[test]
    fn a_note_is_named_without_a_link() {
        let algebra = "---\naliases: [LA]\n---\nAlgebra itself";
        let (_temp, _folder, index) =
            workspace(&[("Algebra #done.md", algebra), ("a.md", "[[Algebra]]\nMore algebra, or LA."), ("b.md", "")]);
        let found = index.unlinked("Algebra #done.md");
        assert_eq!(found.iter().map(|found| found.text.as_str()).collect::<Vec<_>>(), ["algebra", "LA"]);
        assert_eq!((found[1].mention.path.as_str(), found[1].mention.line, found[1].column), ("a.md", 1, 17));
        assert!(index.unlinked("b.md").is_empty() && index.unlinked("gone.md").is_empty());
    }

    #[test]
    fn tags_ignore_case_and_include_nested_ones() {
        let (_temp, _folder, index) =
            workspace(&[("a.md", "#Exam and #exam\n#exam/ss26\n#example"), ("b.md", "#exam")]);
        assert_eq!(index.tagged("exam").iter().map(|m| m.line).collect::<Vec<_>>(), [0, 1, 0]);
        assert_eq!(
            index.tags().iter().map(|t| (t.name.as_str(), t.count)).collect::<Vec<_>>(),
            [("Exam", 2), ("exam/ss26", 1), ("example", 1)]
        );
    }
}
