//! The file tree as the list of rows that is on screen.

use crate::state::Draft;
use model::{
    document::{DocumentKind, StatusTag},
    file::{FileEntry, FileNode, file_name, is_absolute},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Entry(Entry),
    /// A name that is being typed.
    Draft {
        depth: usize,
        value: String,
        hint: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub kind: RowKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowKind {
    Folder {
        is_open: bool,
    },
    /// A folder from elsewhere, after everything in the workspace. It may not be there right now.
    Pod {
        is_open: bool,
        is_missing: bool,
    },
    File {
        can_open: bool,
        tag: Option<StatusTag>,
    },
}

/// Everything except the content of closed folders. With a tag, only the files that have it,
/// and the folders on the way to them.
pub fn rows(tree: &[FileNode], expanded: &[String], tag: Option<StatusTag>, draft: Option<&Draft>) -> Vec<Row> {
    let mut list = List { expanded, tag, draft, rows: Vec::new() };
    list.add_folder("", tree, 0);
    list.rows
}

struct List<'a> {
    expanded: &'a [String],
    tag: Option<StatusTag>,
    draft: Option<&'a Draft>,
    rows: Vec<Row>,
}

impl List<'_> {
    fn add_folder(&mut self, path: &str, nodes: &[FileNode], depth: usize) {
        // Something new appears right below its folder.
        let hint = match self.draft {
            Some(Draft::NewFolder { parent }) if parent == path => Some("New Folder (or a/b/c)"),
            Some(Draft::NewFile { parent }) if parent == path => Some("File name (e.g. notes.md or main.py)"),
            _ => None,
        };
        self.rows.extend(hint.map(|hint| Row::Draft { depth, value: String::new(), hint }));
        for node in nodes {
            self.add(node, depth);
        }
    }

    fn add(&mut self, node: &FileNode, depth: usize) {
        if self.tag.is_some() && !node.files().iter().any(|file| file.tag() == self.tag) {
            return;
        }
        let is_open = self.tag.is_some() || self.expanded.contains(&node.path);
        let kind = if is_pod(node, depth) {
            RowKind::Pod { is_open, is_missing: node.entry == FileEntry::Missing }
        } else if node.is_folder() {
            RowKind::Folder { is_open }
        } else {
            RowKind::File { can_open: DocumentKind::opens_as(&node.path).is_some(), tag: node.tag() }
        };
        if matches!(self.draft, Some(Draft::Rename { path }) if *path == node.path) {
            self.rows.push(Row::Draft { depth, value: file_name(&node.path).to_owned(), hint: "Name" });
        } else {
            self.rows.push(Row::Entry(Entry { path: node.path.clone(), name: node.name.clone(), depth, kind }));
        }
        if let FileEntry::Folder { children } = &node.entry
            && is_open
        {
            self.add_folder(&node.path, children, depth + 1);
        }
    }
}

/// The other folders in the list are part of the workspace's own.
fn is_pod(node: &FileNode, depth: usize) -> bool {
    depth == 0 && node.is_folder() && is_absolute(&node.path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vec<FileNode> {
        let file = |path: &str, tag| FileNode {
            name: file_name(path).into(),
            path: path.into(),
            entry: FileEntry::File { kind: DocumentKind::Pdf, tag },
        };
        let folder = |path: &str, children| FileNode {
            name: path.into(),
            path: path.into(),
            entry: FileEntry::Folder { children },
        };
        vec![
            folder("a", vec![file("a/x.pdf", Some(StatusTag::Done)), file("a/y.pdf", None)]),
            folder("empty", Vec::new()),
            file("b.pdf", None),
        ]
    }

    fn names(rows: Vec<Row>) -> Vec<String> {
        let name = |row| match row {
            Row::Entry(entry) => format!("{}{}", " ".repeat(entry.depth), entry.path),
            Row::Draft { depth, value, .. } => format!("{}[{value}]", " ".repeat(depth)),
        };
        rows.into_iter().map(name).collect()
    }

    #[test]
    fn closed_folders_hide_their_content() {
        assert_eq!(names(rows(&tree(), &[], None, None)), ["a", "empty", "b.pdf"]);
        let open = ["a".to_owned()];
        assert_eq!(names(rows(&tree(), &open, None, None)), ["a", " a/x.pdf", " a/y.pdf", "empty", "b.pdf"]);
    }

    #[test]
    fn a_tag_leaves_only_the_way_to_its_files() {
        assert_eq!(names(rows(&tree(), &[], Some(StatusTag::Done), None)), ["a", " a/x.pdf"]);
        assert!(rows(&tree(), &[], Some(StatusTag::Todo), None).is_empty());
    }

    #[test]
    fn pods_are_no_ordinary_folders() {
        let file = FileNode {
            name: "Dune.epub".into(),
            path: "/books/Fiction/Dune.epub".into(),
            entry: FileEntry::File { kind: DocumentKind::Epub, tag: Some(StatusTag::Todo) },
        };
        let folder = |name: &str, path: &str, children| FileNode {
            name: name.into(),
            path: path.into(),
            entry: FileEntry::Folder { children },
        };
        let inner = folder("Fiction", "/books/Fiction", vec![file]);
        let mut gone = folder("Films", "/films", Vec::new());
        gone.entry = FileEntry::Missing;
        let tree = [folder("a", "a", Vec::new()), folder("Books", "/books", vec![inner]), gone];
        let kinds = |tag| {
            let open = ["/books".to_owned()];
            let kind = |row| match row {
                Row::Entry(entry) => (entry.name, entry.kind),
                Row::Draft { .. } => unreachable!(),
            };
            rows(&tree, &open, tag, None).into_iter().map(kind).collect::<Vec<_>>()
        };
        let books = ("Books".to_owned(), RowKind::Pod { is_open: true, is_missing: false });
        assert_eq!(
            kinds(None),
            [
                ("a".to_owned(), RowKind::Folder { is_open: false }),
                books.clone(),
                ("Fiction".to_owned(), RowKind::Folder { is_open: false }),
                ("Films".to_owned(), RowKind::Pod { is_open: false, is_missing: true }),
            ]
        );
        // With a tag, those without a match are left out.
        assert_eq!(kinds(Some(StatusTag::Todo))[0], books);
        assert!(kinds(Some(StatusTag::Done)).is_empty());
    }

    #[test]
    fn names_are_typed_where_they_will_be() {
        let open = ["a".to_owned()];
        let new = Draft::NewFile { parent: "a".into() };
        assert_eq!(names(rows(&tree(), &open, None, Some(&new)))[..3], ["a", " []", " a/x.pdf"]);
        let rename = Draft::Rename { path: "b.pdf".into() };
        assert_eq!(names(rows(&tree(), &[], None, Some(&rename))), ["a", "empty", "[b.pdf]"]);
    }
}
