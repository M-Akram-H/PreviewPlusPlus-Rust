//! Pods: folders outside of a workspace that the user trusts. The workspace can search them and link into them.
//!
//! Files in there are known by their absolute paths, like all files from elsewhere.
//!
//! Swift: WorkspacePod.swift

use crate::file::{below, file_name};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Pod {
    /// The first part of every link into it. It stays when the folder is another one, so the links go on working.
    pub name: String,
    /// The absolute path of the folder.
    pub folder: String,
}

impl Pod {
    /// Whether a file, given by its absolute path, is in there.
    pub fn contains(&self, path: &str) -> bool {
        below(path, &self.folder).is_some_and(|rest| !rest.is_empty())
    }

    /// `Books/Fiction/Dune.epub`: what links and lists call a file in there.
    pub fn path_of(&self, path: &str) -> Option<String> {
        let rest = below(path, &self.folder).filter(|rest| !rest.is_empty())?;
        Some(format!("{}{rest}", self.name))
    }
}

/// A folder that is to become a Pod.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPod {
    pub folder: String,
    /// The Pod that gets this folder in place of its own.
    pub replaces: Option<String>,
    /// Whether the user has said so. Otherwise nothing is kept, and the answer tells what it would be.
    pub is_trusted: bool,
}

/// The folder's own name, with a number if something else at the top of the workspace has it already.
pub fn pod_name(folder: &str, taken: impl Fn(&str) -> bool) -> String {
    let base = match file_name(folder) {
        "" => "Pod",
        name => name.trim_end_matches(':'),
    };
    let numbered = (2..).map(|number| format!("{base} {number}"));
    std::iter::once(base.to_owned()).chain(numbered).find(|name| !taken(name)).unwrap_or_default()
}

/// Whether one of these folders is inside of the other, or both are the same.
pub fn overlap(a: &str, b: &str) -> bool {
    below(a, b).is_some() || below(b, a).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_called_after_their_pod() {
        let books = Pod { name: "Books".into(), folder: "/home/a/Library".into() };
        assert_eq!(books.path_of("/home/a/Library/Fiction/Dune.epub").as_deref(), Some("Books/Fiction/Dune.epub"));
        for other in ["/home/a/Library", "/home/a/Library 2/x.pdf", "Fiction/Dune.epub"] {
            assert!(!books.contains(other) && books.path_of(other).is_none(), "{other}");
        }
    }

    #[test]
    fn names_are_numbered_until_they_are_free() {
        let taken = ["books", "books 2"];
        let is_taken = |name: &str| taken.contains(&name.to_lowercase().as_str());
        assert_eq!(pod_name("/a/Books", is_taken), "Books 3");
        assert_eq!(pod_name("/a/Papers", is_taken), "Papers");
        assert_eq!(pod_name("D:/", is_taken), "Pod");
    }

    #[test]
    fn folders_overlap_whichever_is_the_outer_one() {
        assert!(overlap("/a/b", "/a") && overlap("/a", "/a/b") && overlap("/a", "/a"));
        assert!(!overlap("/a b", "/a") && !overlap("/a/b", "/a/c"));
    }
}
