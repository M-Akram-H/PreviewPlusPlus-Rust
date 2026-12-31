//! Lets the page listen to the microphone, which it does while the user records something.
//!
//! The page is the app itself, so the browser engine need not ask whether it may. The system still has the last word.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::allow_microphone;
#[cfg(windows)]
pub use windows::allow_microphone;
