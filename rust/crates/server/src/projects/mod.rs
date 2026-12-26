//! Workspaces that are in use.

mod pods;
mod project;

pub use project::Project;

use crate::error::{AppError, Result};
use library::Folder;
use links::Index;
use model::{app::ErrorCode, event::ServerEvent, workspace::Workspace};
use pods::Pods;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use storage::Store;
use tokio::sync::broadcast;
use uuid::Uuid;

pub struct Projects {
    open: Mutex<HashMap<Uuid, Arc<Project>>>,
    indices: Indices,
    events: broadcast::Sender<ServerEvent>,
}

/// What is known about the links in a folder, by where that is. It outlives the projects, so that not every note has to
/// be read again whenever a file gets another name.
#[derive(Default)]
pub struct Indices(Mutex<Known>);

type Known = HashMap<PathBuf, (Folder, Arc<Mutex<Index>>)>;

impl Indices {
    fn all(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn of(&self, folder: &Folder) -> Arc<Mutex<Index>> {
        self.all().entry(folder.root().to_owned()).or_insert_with(|| (folder.clone(), Arc::default())).1.clone()
    }

    /// Forgets those of folders that nobody uses any more.
    fn tidy(&self) {
        self.all().retain(|_, (_, index)| Arc::strong_count(index) > 1);
    }
}

impl Projects {
    pub fn new(events: broadcast::Sender<ServerEvent>) -> Self {
        Self { open: Mutex::default(), indices: Indices::default(), events }
    }

    /// The workspace's project, opened on first use.
    pub fn get(&self, store: &Store, id: Uuid) -> Result<Arc<Project>> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(project) = open.get(&id) {
            return Ok(project.clone());
        }
        let workspace: Workspace = store
            .workspace(id)?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "That workspace no longer exists."))?;
        let parent = workspace.parent.map(|parent| store.workspace(parent)).transpose()?.flatten();
        let all = store.workspaces()?.into_iter().flat_map(|workspace| workspace.pods).collect();
        let pods = Pods { own: workspace.pods.clone(), all };
        let project = Project::open(&workspace, parent.as_ref(), pods, &self.indices, self.events.clone())?;
        let project = Arc::new(project);
        open.insert(id, project.clone());
        Ok(project)
    }

    /// The folders whose notes know each other, of all places in use.
    pub fn libraries(&self) -> Vec<Folder> {
        self.indices.all().values().map(|(folder, _)| folder.clone()).collect()
    }

    /// Runs `read` on what is known about the links in a folder, once that is up to date.
    pub fn with_index_of<T>(&self, folder: &Folder, read: impl FnOnce(&Index) -> T) -> Result<T> {
        let index = self.indices.of(folder);
        let mut index = index.lock().unwrap_or_else(PoisonError::into_inner);
        index.refresh(folder)?;
        Ok(read(&index))
    }

    /// They open again as soon as someone needs them, and see what has changed.
    pub fn close_all(&self) {
        self.open.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    pub fn close(&self, id: Uuid) {
        self.open.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
        self.indices.tidy();
    }
}
