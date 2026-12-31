//! Tabs that are dragged from the list in one window to the list in another, and files that are dragged into notes. The
//! windows share nothing but what a drag carries.

use uuid::Uuid;
use wasm_bindgen::JsCast;
use web_sys::{DragEvent, Element};

/// Only this app knows what to do with it.
const TAB: &str = "application/x-previewplusplus-tab";

/// A file of the workspace, by its path.
const FILE: &str = "application/x-previewplusplus-file";

pub fn carry_path(event: &DragEvent, path: &str) {
    if let Some(data) = event.data_transfer() {
        let _ = data.set_data(FILE, path);
    }
}

pub fn carried_path(event: &DragEvent) -> Option<String> {
    event.data_transfer()?.get_data(FILE).ok().filter(|path| !path.is_empty())
}

pub fn carry_tab(event: &DragEvent, window: Uuid, pane: Uuid) {
    if let Some(data) = event.data_transfer() {
        let _ = data.set_data(TAB, &format!("{window}/{pane}"));
    }
}

/// Whether a tab is held here. Browsers tell which one only when it is dropped.
pub fn carries_tab(event: &DragEvent) -> bool {
    event.data_transfer().is_some_and(|data| data.types().includes(&TAB.into(), 0))
}

/// The window that the dropped tab comes from, and its document.
pub fn carried_tab(event: &DragEvent) -> Option<(Uuid, Uuid)> {
    let carried = event.data_transfer()?.get_data(TAB).ok()?;
    let (window, pane) = carried.split_once('/')?;
    window.parse().ok().zip(pane.parse().ok())
}

/// Where in the row that hears of this the pointer is.
pub fn is_in_lower_half(event: &DragEvent) -> bool {
    let row = event.current_target().and_then(|row| row.dyn_into::<Element>().ok());
    row.is_some_and(|row| {
        let bounds = row.get_bounding_client_rect();
        f64::from(event.client_y()) > bounds.top() + bounds.height() / 2.0
    })
}
