//! The Pods of a workspace, seen from its files: what is in them, and which links lead where.
//!
//! A link that names a file in a Pod means only this one, and never another file with the same name. Files in a Pod can
//! link to each other, but not out of it. That holds in every window that shows them, also in one that knows nothing
//! about the Pod.
//!
//! Swift: WorkspacePod.swift, WorkspaceSessionController+Pods.swift

use library::{Folder, path_text, read_tree_in};
use links::same_name;
use model::{
    document::{DocumentKind, StatusTag},
    file::{FileEntry, FileNode, join, parent_of},
    name::natural_order,
    pod::Pod,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Pods {
    /// Those of this workspace.
    pub own: Vec<Pod>,
    /// Those of all workspaces.
    pub all: Vec<Pod>,
}

/// Nothing but the Pod. Files in there have absolute paths.
fn folder_of(pod: &Pod) -> Folder {
    Folder::nowhere().with_folders([PathBuf::from(&pod.folder)])
}

impl Pods {
    pub fn folders(&self) -> impl Iterator<Item = PathBuf> {
        self.own.iter().map(|pod| PathBuf::from(&pod.folder))
    }

    /// The Pod of this workspace that a file is in.
    pub fn with(&self, path: &str) -> Option<&Pod> {
        self.own.iter().find(|pod| pod.contains(path))
    }

    /// One more folder for each of them. Those that are not there keep their place, so that they can get another folder.
    pub fn nodes(&self, tags: &HashMap<String, StatusTag>) -> Vec<FileNode> {
        let node = |pod: &Pod| {
            let children = read_tree_in(&folder_of(pod), Path::new(&pod.folder), tags);
            let entry = children.map_or(FileEntry::Missing, |children| FileEntry::Folder { children });
            FileNode { name: pod.name.clone(), path: pod.folder.clone(), entry }
        };
        let mut nodes: Vec<FileNode> = self.own.iter().map(node).collect();
        nodes.sort_by(|a, b| natural_order(&a.name, &b.name));
        nodes
    }

    /// The file that `/Books/Fiction/Dune.epub` leads to in the workspace with the Pod “Books”.
    pub fn linked(&self, target: &str) -> Option<String> {
        self.own.iter().find_map(|pod| document(pod, &named_in(pod, target)?))
    }

    /// The Pod that the links in this file may not leave.
    pub fn around(&self, file: &str) -> Option<&Pod> {
        self.with(file).or_else(|| self.all.iter().find(|pod| pod.contains(file)))
    }
}

/// The file in the Pod that a link in the note `from` leads to, which is in there as well.
pub fn find_inside(pod: &Pod, target: &str, wiki: bool, from: &str) -> Option<String> {
    let target = target.replace('\\', "/");
    if !wiki {
        return document(pod, &address(pod, &target, from)?);
    }
    // The notes of other apps show their pictures like this. Everything else needs a link that says where it is.
    let is_picture = DocumentKind::detect(&target) == Some(DocumentKind::Image);
    let folders = [parent_of(from), &pod.folder].into_iter().filter(|_| is_picture);
    folders.into_iter().find_map(|folder| document(pod, &join(folder, &target)))
}

/// Why a link leads nowhere, for the note `from` in the Pod.
pub fn problem(pod: &Pod, target: &str, wiki: bool, from: &str) -> String {
    let target = target.replace('\\', "/");
    if wiki {
        return "Wikilinks don’t work in files from a Pod.".to_owned();
    }
    let is_inside = address(pod, &target, from).and_then(|path| tidy(&path)).is_some_and(|path| pod.contains(&path));
    if is_inside {
        format!("No file named “{target}” was found.")
    } else {
        format!("Files in the Pod “{}” can only link to other files in it.", pod.name)
    }
}

/// What a link in the Pod's own files says, as an absolute path. A quote from the Pod has links that begin with its name,
/// and they have to work in there as well.
fn address(pod: &Pod, target: &str, from: &str) -> Option<String> {
    if target.starts_with('/') { named_in(pod, target) } else { Some(join(parent_of(from), target)) }
}

/// The absolute path behind `/Books/Fiction/Dune.epub`, if the Pod is called “Books”.
fn named_in(pod: &Pod, target: &str) -> Option<String> {
    let (name, rest) = target.trim_start_matches('/').split_once('/')?;
    (target.starts_with('/') && same_name(name, &pod.name)).then(|| join(&pod.folder, rest))
}

/// A file that the app can show, if it is there and nothing leads out of the Pod on the way.
fn document(pod: &Pod, path: &str) -> Option<String> {
    let real = folder_of(pod).existing(path).ok().filter(|real| real.is_file())?;
    let path = path_text(real);
    DocumentKind::opens_as(&path).is_some().then_some(path)
}

/// Without the steps up and down.
fn tidy(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => drop(parts.pop()?),
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}
