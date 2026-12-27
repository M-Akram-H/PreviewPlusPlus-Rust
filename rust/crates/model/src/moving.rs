//! A tab on its way from one window to another (Swift: AppCoordinator+TabTransfer.swift).
//!
//! Each window is a page of its own, so everything the other one goes on with has to travel through the server.

use crate::{
    session::{History, Pane},
    window::Start,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A document that goes on in another window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MovingTab {
    /// Its path is absolute, because every place has its own name for a file.
    pub pane: Pane,
    #[serde(default)]
    pub luggage: Luggage,
}

/// What a window knows of a document that is neither in its file nor in its pane.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Luggage {
    /// The whole text, if it could not be saved.
    pub words: Option<String>,
    /// What is at the top: a line of a text or a page, and how much of it is above the edge.
    pub top: Option<f64>,
    /// Where "Back" and "Forward" lead.
    pub places: History,
    /// What can be undone and is not finished yet. Only the view of the document reads this.
    pub steps: Option<String>,
}

/// Asks to bring a tab somewhere else.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabMove {
    /// The window that has it now.
    pub from: Uuid,
    pub to: Destination,
    pub tab: MovingTab,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    /// `index` is its place among the tabs there, `None` the last one.
    Window {
        id: Uuid,
        index: Option<usize>,
    },
    NewWindow,
    /// The window under the pointer, or else a new one. A window with nothing but this tab needs no new one.
    Pointer {
        may_open: bool,
    },
}

/// A tab was dragged from the list in one window to the list in another, which asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabWish {
    /// The window that has it, and the document.
    pub from: Uuid,
    pub pane: Uuid,
    pub by: Uuid,
    pub index: usize,
}

/// What has become of the tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabMoved {
    /// Another window has it.
    Taken,
    /// It is ready for a new window, which only the browser can open.
    Open(Start),
    /// There is no window for it.
    Nowhere,
    /// It stays, for a reason that the user can read.
    Refused(String),
}

/// What a window gets to know about a tab that arrives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrival {
    /// What a new window shows. It has the tab already.
    pub place: Option<Uuid>,
    pub tab: MovingTab,
}

/// The pointer in a window, in CSS pixels from its upper left corner.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPoint {
    pub window: Uuid,
    pub x: f64,
    pub y: f64,
}

/// Another window in the menu "Move to Window".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherWindow {
    pub id: Uuid,
    pub title: String,
}
