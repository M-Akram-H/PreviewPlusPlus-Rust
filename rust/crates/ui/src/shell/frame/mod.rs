//! What a window needs that has no frame of its own.
//!
//! * `buttons` close it and make it small or large, `handle` moves it by its upper edge.
//! * `full_screen` is the bar that comes down from the top while there is nothing but the document, and `focus` is what
//!   comes instead in Focus Mode. `opening` lets the pointer call them.

mod buttons;
mod focus;
mod full_screen;
mod handle;
mod opening;

pub use buttons::WindowButtons;
pub use focus::FocusBar;
pub use full_screen::FullScreenBar;
pub use handle::{UpperEdge, use_handle};
