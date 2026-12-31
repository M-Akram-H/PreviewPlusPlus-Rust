use super::{
    Indices,
    pods::{self, Pods},
};
use crate::error::{AppError, Result};
use library::{Folder, LibraryError, Watcher, file_paths, listed_files, path_text, read_tree, sort};
use links::Index;
use model::{
    app::ErrorCode,
    document::{DocumentKind, StatusTag, is_binary},
    event::ServerEvent,
    file::{FileNode, below, is_absolute, join, parent_of},
    pod::Pod,
    settings::{LinkFormat, NoteSettings},
    workspace::{SOLO, Workspace, WorkspaceKind},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::broadcast;
use uuid::Uuid;

/// One open workspace, group or Solo window.
pub struct Project {
    pub id: Uuid,
    /// Finds its documents.
    pub folder: Folder,
    kind: WorkspaceKind,
    /// The documents that do not come from the folder, by absolute path.
    files: Vec<String>,
    /// Folders from elsewhere that belong to the workspace as well.
    pods: Pods,
    /// Whether the sidebar lists them. In a plain Solo window, the open tabs are list enough.
    has_list: bool,
    /// The folder whose notes know each other. For a group, that of its workspace.
    library: Option<Folder>,
    index: Arc<Mutex<Index>>,
    /// Files changed since the index was last refreshed.
    is_stale: Arc<AtomicBool>,
    /// Without it changes go unnoticed, so the index can never be trusted.
    library_watcher: Option<Watcher>,
    /// For the files and folders from elsewhere.
    _other_watchers: Vec<Watcher>,
}

impl Project {
    /// `parent` is the workspace of a group.
    pub fn open(
        workspace: &Workspace,
        parent: Option<&Workspace>,
        pods: Pods,
        indices: &Indices,
        events: broadcast::Sender<ServerEvent>,
    ) -> Result<Self> {
        let is_group = workspace.kind == WorkspaceKind::Group;
        let home = if is_group { parent } else { Some(workspace) };
        let library = match home.filter(|home| home.has_folder()) {
            Some(home) => match Folder::open(&home.root) {
                Ok(folder) => Some(folder),
                // The files of a group may be somewhere else entirely.
                Err(_) if is_group => None,
                Err(LibraryError::NotFound) => {
                    let message = format!("The folder {} no longer exists.", home.root);
                    return Err(AppError::new(ErrorCode::NotFound, message));
                }
                Err(error) => return Err(error.into()),
            },
            None => None,
        };
        let folder = match &library {
            Some(library) if is_group => Folder::nowhere().with_folders([library.root().to_owned()]),
            Some(library) => library.clone(),
            None => Folder::nowhere(),
        };
        // A file that was added on its own is listed only once when its folder becomes a Pod.
        let files: Vec<String> = workspace.files.iter().filter(|file| pods.with(file).is_none()).cloned().collect();
        let folder = folder.with_files(files.iter().map(String::as_str)).with_folders(pods.folders());
        // Files in a Pod may link to everything in it, in every window that shows them.
        let around = files.iter().filter_map(|file| pods.around(file)).map(|pod| PathBuf::from(&pod.folder));
        let folder = folder.with_folders(around);

        let id = workspace.id;
        let is_stale = Arc::new(AtomicBool::new(true));
        let library_watcher = library.as_ref().and_then(|library| {
            let (is_stale, events, folder) = (is_stale.clone(), events.clone(), library.clone());
            let changed = move |paths: Vec<String>| {
                is_stale.store(true, Ordering::Release);
                let paths = paths.into_iter().map(|path| if is_group { absolute(&folder, &path) } else { path });
                let _ = events.send(ServerEvent::FilesChanged { workspace: id, paths: paths.collect() });
            };
            told(Watcher::start(library.clone(), changed))
        });
        let changed = move |paths| drop(events.send(ServerEvent::FilesChanged { workspace: id, paths }));
        let mut other_watchers = Vec::new();
        if !files.is_empty() {
            other_watchers.extend(told(Watcher::files(&files, changed.clone())));
        }
        for folder in pods.folders().filter(|folder| folder.is_dir()) {
            let folder = Folder::nowhere().with_folders([folder]);
            other_watchers.extend(told(Watcher::start(folder, changed.clone())));
        }
        Ok(Self {
            id,
            folder,
            kind: workspace.kind,
            files,
            pods,
            has_list: workspace.kind != WorkspaceKind::Solo || workspace.name != SOLO && !workspace.has_folder(),
            index: library.as_ref().map(|library| indices.of(library)).unwrap_or_default(),
            library,
            is_stale,
            library_watcher,
            _other_watchers: other_watchers,
        })
    }

    /// What the sidebar lists.
    pub fn tree(&self, tags: &HashMap<String, StatusTag>) -> Result<Vec<FileNode>> {
        let mut nodes = if self.folder.has_root() { read_tree(&self.folder, tags)? } else { Vec::new() };
        if self.has_list {
            nodes.extend(listed_files(&self.files, tags));
            sort(&mut nodes);
        }
        nodes.extend(self.pods.nodes(tags));
        Ok(nodes)
    }

    /// Every document that belongs here.
    pub fn documents(&self) -> Result<Vec<(String, DocumentKind)>> {
        let mut documents = if self.folder.has_root() { file_paths(&self.folder)? } else { Vec::new() };
        let mut others = listed_files(&self.files, &HashMap::new());
        others.extend(self.pods.nodes(&HashMap::new()));
        let others = others.iter().flat_map(FileNode::files);
        documents.extend(others.filter_map(|node| Some((node.path.clone(), node.kind()?))));
        Ok(documents)
    }

    /// Runs `read` on an index that is up to date.
    pub fn with_index<T>(&self, read: impl FnOnce(&Index) -> T) -> Result<T> {
        let mut index = self.index.lock().unwrap_or_else(PoisonError::into_inner);
        let is_stale = self.is_stale.swap(false, Ordering::AcqRel);
        if let Some(library) = &self.library
            && (is_stale || self.library_watcher.is_none())
        {
            index.refresh(library)?;
        }
        Ok(read(&index))
    }

    /// Notes a change without waiting for the watcher to see it.
    pub fn touch(&self) {
        self.is_stale.store(true, Ordering::Release);
    }

    /// The document that a link in the note `from` leads to.
    pub fn find(&self, index: &Index, target: &str, wiki: bool, from: &str) -> Option<String> {
        if let Some(pod) = self.pod_around(from) {
            return pods::find_inside(pod, target, wiki, from);
        }
        let known = index.find(target, wiki, &self.to_library(from)).map(|path| self.local_name(path));
        // The workspace's own file comes first, so that a new Pod never changes where a link leads.
        // A drive of Windows is not a way to other files either.
        if is_absolute(&target.replace('\\', "/")) {
            return known.or_else(|| self.pods.linked(target).filter(|_| !wiki));
        }
        known.or_else(|| {
            // A note opened on its own has no index, but its pictures are still next to it.
            let beside = join(parent_of(from), target);
            self.folder.existing(&beside).ok().filter(|path| path.is_file())?;
            // Written without the steps up and down, it is the name that tabs know it by.
            let path = self.folder.existing(&beside).ok()?;
            self.folder.relative(&path)
        })
    }

    /// A link to a file, as the settings want it. `file` and `note` are written the same way.
    pub fn link_to(&self, index: &Index, file: &str, note: &str, format: LinkFormat) -> String {
        if self.pod_around(note).is_some() {
            // In a Pod nothing is found by its name alone.
            return links::link_to(file, note, None);
        }
        index.link_to(&self.to_library(file), &self.to_library(note), format)
    }

    /// The folder for the attachments of a note, as the settings want it. A note that lies elsewhere has them next to it.
    pub fn attachments_of(&self, note: &str, settings: &NoteSettings) -> String {
        let (inside, pod) = (self.to_library(note), self.pods.with(note));
        if is_absolute(&inside) && pod.is_none() {
            return parent_of(note).to_owned();
        }
        self.local_name(settings.attachments_of(&inside, pod))
    }

    /// Why a link leads nowhere, if there is no note to be written there.
    pub fn problem(&self, target: &str, wiki: bool, from: &str) -> Option<String> {
        if let Some(pod) = self.pod_around(from) {
            return Some(pods::problem(pod, target, wiki, from));
        }
        let is_note =
            DocumentKind::detect(target).is_none_or(|kind| kind == DocumentKind::Markdown) && !is_binary(target);
        let is_quote = !wiki && target.starts_with('/');
        (!is_note || is_quote).then(|| format!("No file named “{target}” was found."))
    }

    /// Whether a Markdown link leads into a Pod.
    pub fn leads_into_pod(&self, target: &str) -> bool {
        self.pods.linked(target).is_some()
    }

    /// The Pod that the links in this file may not leave.
    fn pod_around(&self, file: &str) -> Option<&Pod> {
        let is_at_home = !is_absolute(&self.to_library(file));
        self.pods.around(file).filter(|_| !is_at_home)
    }

    /// Files are never moved into Pods, or out of them.
    pub fn check_move(&self, path: &str, destination: &str) -> Result<()> {
        let inside = |path| self.pods.own.iter().find(|pod| below(path, &pod.folder).is_some());
        let Some(pod) = inside(path).or_else(|| inside(destination)) else { return Ok(()) };
        let message = format!(
            "Preview++ doesn’t move files into Pods or out of them. Use your file manager to change what is in “{}”.",
            pod.name
        );
        Err(AppError::new(ErrorCode::Invalid, message))
    }

    /// The name of a document in the index.
    pub fn to_library(&self, path: &str) -> String {
        let relative = self.library.as_ref().and_then(|library| library.relative(Path::new(path)));
        relative.unwrap_or_else(|| path.to_owned())
    }

    /// The name of a document from the index in here.
    pub fn local_name(&self, path: String) -> String {
        match &self.library {
            Some(library) if self.kind == WorkspaceKind::Group => absolute(library, &path),
            _ => path,
        }
    }
}

fn absolute(folder: &Folder, path: &str) -> String {
    path_text(folder.root().join(path))
}

fn told(watcher: library::Result<Watcher>) -> Option<Watcher> {
    watcher
        .inspect_err(|error| tracing::warn!("changes by other programs will not show up by themselves: {error}"))
        .ok()
}
