//! Workspaces, groups and Solo windows: places with their own colour and open tabs.
//!
//! Swift: Workspace.swift.

use crate::{
    file::{below, is_absolute, join},
    pod::Pod,
    session::{Pane, Tab},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The label for windows that belong to no workspace.
pub const SOLO: &str = "Solo";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    /// Absolute path of the folder on the machine that runs the server. Empty without one.
    pub root: String,
    pub color: WorkspaceColor,
    pub kind: WorkspaceKind,
    /// Position in the switcher.
    pub position: i64,
    /// The workspace a group belongs to. A Solo group has none.
    #[serde(default)]
    pub parent: Option<Uuid>,
    /// Absolute paths of the files that do not come from the folder: all files of a group, and
    /// what was added to a workspace from elsewhere.
    #[serde(default)]
    pub files: Vec<String>,
    /// Folders from elsewhere that it may search and link into. Only a workspace with a folder has them.
    #[serde(default)]
    pub pods: Vec<Pod>,
}

impl Workspace {
    fn new(kind: WorkspaceKind, name: impl Into<String>, color: WorkspaceColor) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            root: String::new(),
            color,
            kind,
            position: 0,
            parent: None,
            files: Vec::new(),
            pods: Vec::new(),
        }
    }

    pub fn folder(name: impl Into<String>, root: impl Into<String>, color: WorkspaceColor) -> Self {
        Self { root: root.into(), ..Self::new(WorkspaceKind::Folder, name, color) }
    }

    pub fn group(name: impl Into<String>, parent: Option<Uuid>, color: WorkspaceColor, files: Vec<String>) -> Self {
        Self { parent, files, ..Self::new(WorkspaceKind::Group, name, color) }
    }

    /// A window that belongs to no workspace, with a few files or a folder in it.
    pub fn solo(root: impl Into<String>, files: Vec<String>) -> Self {
        Self { root: root.into(), files, ..Self::new(WorkspaceKind::Solo, SOLO, WorkspaceColor::Amber) }
    }

    pub fn has_folder(&self) -> bool {
        !self.root.is_empty()
    }

    /// What this place calls a file: relative inside its folder, absolute elsewhere. A group can
    /// move to another workspace, so its files never depend on a folder.
    pub fn local(&self, absolute: &str) -> String {
        let inside = below(absolute, &self.root).filter(|_| self.has_folder());
        inside.map_or(absolute, |rest| rest.trim_start_matches('/')).to_owned()
    }

    /// Whether the user has given it its name. Solo windows get theirs by themselves.
    pub fn has_name(&self) -> bool {
        self.kind != WorkspaceKind::Solo
    }

    /// Whether `path`, as this place knows it, lies in its folder.
    pub fn contains(&self, path: &str) -> bool {
        self.has_folder() && !is_absolute(&self.local(path))
    }

    /// Whether all these files, given by absolute paths, belong here.
    pub fn has_all(&self, files: &[String]) -> bool {
        files
            .iter()
            .all(|file| self.files.contains(file) || !is_absolute(&self.local(file)) || self.pod_with(file).is_some())
    }

    /// The Pod that a file lies in.
    pub fn pod_with(&self, path: &str) -> Option<&Pod> {
        self.pods.iter().find(|pod| pod.contains(path))
    }

    /// The Pod whose folder this is.
    pub fn pod_at(&self, folder: &str) -> Option<&Pod> {
        self.pods.iter().find(|pod| pod.folder == folder)
    }

    /// Whether Pods can be added to it.
    pub fn takes_pods(&self) -> bool {
        self.kind == WorkspaceKind::Folder && self.has_folder()
    }

    /// What people read instead of a path. Files in a Pod are called after it.
    pub fn shown(&self, path: &str) -> String {
        self.pods.iter().find_map(|pod| pod.path_of(path)).unwrap_or_else(|| path.to_owned())
    }

    /// The other way around.
    pub fn absolute(&self, path: &str) -> String {
        if is_absolute(path) { path.to_owned() } else { join(self.root.trim_end_matches('/'), path) }
    }

    /// "Algebra >> Midterm", or just the name.
    pub fn header_title(&self, parent: Option<&str>) -> String {
        match parent.filter(|parent| !parent.is_empty() && self.parent.is_some()) {
            Some(parent) => format!("{parent} >> {}", self.name),
            None => self.name.clone(),
        }
    }

    /// What tells its window from the others: the place and the document in front.
    ///
    /// Swift: dockWindowTitle in WorkspaceSessionController.swift
    pub fn window_title(&self, parent: Option<&str>, tab: Option<&Tab>) -> String {
        let inside = parent.filter(|parent| !parent.is_empty() && self.parent.is_some());
        let Some(document) = tab.and_then(Tab::focused).map(Pane::title) else {
            return inside.map_or_else(|| self.name.clone(), |parent| format!("{parent} - {}", self.name));
        };
        if self.kind == WorkspaceKind::Solo || tab.is_some_and(Tab::is_split) {
            return document.to_owned();
        }
        format!("{} - {document}", inside.unwrap_or(&self.name))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceKind {
    /// Chosen by the user and listed in the switcher.
    Folder,
    /// Some files, wherever they are. Listed below its workspace, or among the Solo groups.
    Group,
    /// What a single window shows without any workspace. Gone when the window closes, unless
    /// the user opens it again.
    Solo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceColor {
    #[default]
    Sage,
    Slate,
    Ocean,
    Sand,
    Lavender,
    Rose,
    Amber,
    Mist,
}

impl WorkspaceColor {
    pub const ALL: [Self; 8] =
        [Self::Sage, Self::Slate, Self::Ocean, Self::Sand, Self::Lavender, Self::Rose, Self::Amber, Self::Mist];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sage => "Green",
            Self::Slate => "Gray",
            Self::Ocean => "Blue",
            Self::Sand => "Yellow",
            Self::Lavender => "Purple",
            Self::Rose => "Pink",
            Self::Amber => "Orange",
            Self::Mist => "Teal",
        }
    }

    pub const fn css(self) -> &'static str {
        match self {
            Self::Sage => "rgb(97 166 122)",
            Self::Slate => "rgb(122 133 148)",
            Self::Ocean => "rgb(77 143 204)",
            Self::Sand => "rgb(209 184 87)",
            Self::Lavender => "rgb(148 122 199)",
            Self::Rose => "rgb(209 122 148)",
            Self::Amber => "rgb(214 143 77)",
            Self::Mist => "rgb(87 166 168)",
        }
    }
}

/// The workspace someone means who types its name. Case and spaces do not matter, as long as they
/// are not all that sets two names apart.
pub fn named<'a>(name: &str, known: &'a [Workspace]) -> Option<&'a Workspace> {
    let name = name.trim();
    let compact = |text: &str| text.to_lowercase().replace(' ', "");
    let same: [&dyn Fn(&str) -> bool; 3] =
        [&|known| known == name, &|known| known.to_lowercase() == name.to_lowercase(), &|known| {
            compact(known) == compact(name)
        }];
    let folders = || known.iter().filter(|place| place.kind == WorkspaceKind::Folder);
    same.iter().find_map(|same| folders().find(|place| same(&place.name)))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewWorkspace {
    /// Empty means "use the folder's name".
    #[serde(default)]
    pub name: String,
    pub root: String,
    #[serde(default)]
    pub color: WorkspaceColor,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewGroup {
    pub name: String,
    pub parent: Option<Uuid>,
    #[serde(default)]
    pub color: WorkspaceColor,
    /// Absolute paths.
    pub files: Vec<String>,
}

/// What a new Solo window shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewSolo {
    /// Absolute path of a folder to look into without adding it as a workspace.
    pub root: String,
    /// Absolute paths. Each gets a tab.
    pub files: Vec<String>,
    /// A group to look at without changing it.
    pub group: Option<Uuid>,
}

/// Absolute paths to put on a place's list, or to take off it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedFiles {
    pub files: Vec<String>,
}

/// Only the fields that are present change.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WorkspaceUpdate {
    pub name: Option<String>,
    pub color: Option<WorkspaceColor>,
    /// Another folder.
    pub root: Option<String>,
    /// Moves a group into another workspace.
    #[serde(default)]
    pub parent: Option<Uuid>,
    /// Moves it down the list, or up when negative.
    #[serde(default)]
    pub move_by: i64,
}

/// One folder in the "choose a folder" list shown when there is no native dialog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderListing {
    pub path: String,
    /// `None` at the top of what the server may show.
    pub parent: Option<String>,
    pub folders: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::DocumentKind;

    #[test]
    fn a_group_is_named_after_its_workspace() {
        let color = WorkspaceColor::Ocean;
        let inside = Workspace::group("Midterm", Some(Uuid::new_v4()), color, Vec::new());
        assert_eq!(inside.header_title(Some("Algebra")), "Algebra >> Midterm");
        assert_eq!(inside.header_title(None), "Midterm");
        let alone = Workspace::group("Reading", None, color, Vec::new());
        assert_eq!(alone.header_title(Some("Algebra")), "Reading", "a Solo group belongs to nobody");
    }

    #[test]
    fn a_window_is_named_after_its_place_and_document() {
        let color = WorkspaceColor::Ocean;
        let tab = Tab::new(Pane::new("week 1/a.pdf", DocumentKind::Pdf));
        let split = Tab { panes: vec![tab.panes[0].clone(), Pane::new("b.md", DocumentKind::Markdown)], ..tab.clone() };
        let course = Workspace::folder("Algebra", "/algebra", color);
        assert_eq!(course.window_title(None, None), "Algebra");
        assert_eq!(course.window_title(None, Some(&tab)), "Algebra - a.pdf");
        assert_eq!(course.window_title(None, Some(&split)), "a.pdf");
        let group = Workspace::group("Midterm", Some(course.id), color, Vec::new());
        assert_eq!(group.window_title(Some("Algebra"), None), "Algebra - Midterm");
        assert_eq!(group.window_title(Some("Algebra"), Some(&tab)), "Algebra - a.pdf");
        let alone = Workspace::group("Reading", None, color, Vec::new());
        assert_eq!(alone.window_title(None, Some(&tab)), "Reading - a.pdf");
        assert_eq!(Workspace::solo("", Vec::new()).window_title(None, Some(&tab)), "a.pdf");
    }

    #[test]
    fn files_have_short_names_inside_the_folder_only() {
        let course = Workspace::folder("Algebra", "/study/algebra", WorkspaceColor::Sage);
        assert_eq!(course.local("/study/algebra/week 1/a.pdf"), "week 1/a.pdf");
        assert_eq!(course.local("/study/algebra 2/a.pdf"), "/study/algebra 2/a.pdf");
        assert_eq!(course.absolute("a.pdf"), "/study/algebra/a.pdf");
        assert_eq!(course.absolute("/b.pdf"), "/b.pdf");
        let group = Workspace::group("Midterm", Some(course.id), WorkspaceColor::Sage, Vec::new());
        assert_eq!(group.local("/study/algebra/a.pdf"), "/study/algebra/a.pdf");
    }

    #[test]
    fn files_in_pods_belong_to_the_workspace() {
        let mut course = Workspace::folder("Algebra", "/study/algebra", WorkspaceColor::Sage);
        course.pods.push(Pod { name: "Books".into(), folder: "/books".into() });
        assert!(course.has_all(&["/books/a.pdf".into(), "/study/algebra/b.pdf".into()]));
        assert!(!course.has_all(&["/books 2/a.pdf".into()]));
        assert_eq!(course.shown("/books/x/a.pdf"), "Books/x/a.pdf");
        assert_eq!((course.shown("b.pdf"), course.shown("/c.pdf")), ("b.pdf".into(), "/c.pdf".into()));
        assert!(!course.contains("/books/a.pdf"), "but not to its folder");
    }

    #[test]
    fn a_typed_name_finds_the_closest_workspace() {
        let folder = |name| Workspace::folder(name, "/x", WorkspaceColor::Sage);
        let known = [folder("linear algebra"), folder("Linear Algebra"), folder("Biology")];
        let find = |name| named(name, &known).map(|found| found.id);
        assert_eq!(find("Linear Algebra"), Some(known[1].id));
        assert_eq!(find("LINEAR ALGEBRA"), Some(known[0].id));
        assert_eq!(find("LinearAlgebra"), Some(known[0].id));
        assert_eq!(find(" biology "), Some(known[2].id));
        assert_eq!(find("Bio"), None);
    }

    #[test]
    fn older_servers_and_windows_understand_each_other() {
        let old = r#"{"id":"6f1c0000-0000-4000-8000-000000000000","name":"A","root":"/a","color":"sage","kind":"folder","position":0}"#;
        let workspace: Workspace = serde_json::from_str(old).unwrap();
        assert_eq!((workspace.parent, workspace.files.len(), workspace.pods.len()), (None, 0, 0));
    }
}
