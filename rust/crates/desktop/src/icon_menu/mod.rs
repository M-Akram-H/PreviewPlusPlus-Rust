//! Workspaces in the menu that opens with a right click on the app's icon, also while the app is closed
//! (Swift: DockTilePlugIn.swift). Which ones, the user says in the settings.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{escaped, show, with_workspaces};
#[cfg(windows)]
pub use windows::show;
