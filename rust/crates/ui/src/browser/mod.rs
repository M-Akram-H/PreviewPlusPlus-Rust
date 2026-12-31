//! What the browser offers, in a form that is pleasant to use from Rust.

mod carrying;
mod clipboard;
mod crash;
mod dom;
mod floating;
mod folding;
mod fonts;
mod frame;
mod microphone;
mod observe;
mod own_menu;
mod pictures;
mod ready;
mod sound;
mod timing;
mod wave;
mod window;

pub use carrying::*;
pub use clipboard::*;
pub use crash::report_crashes;
pub use dom::*;
pub use floating::*;
pub use folding::folded;
pub use fonts::*;
pub use frame::*;
pub use microphone::{pause_recording, record, stop_recording};
pub use observe::*;
pub use own_menu::hide_useless_menus;
pub use pictures::*;
pub use ready::*;
pub use sound::beep;
pub use timing::*;
pub use wave::{arrived, fetched, wave};
pub use window::*;
