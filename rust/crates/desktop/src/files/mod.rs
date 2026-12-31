//! Files on their way to other programs, the way each system does it.
//!
//! Swift: FileOperationHelpers.swift

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{apps_for, ask_for_copied, copy, open_terminal, open_with, reveal, show_info};
#[cfg(windows)]
pub use windows::{apps_for, ask_for_copied, copy, open_terminal, open_with, reveal, show_info, with_shell};
