//! What the shell of Windows does with files: Explorer, the clipboard and "Open with".
//!
//! Much of this can only be reached through Windows' own interface, which Rust calls unsafe because
//! it cannot check it. Each such place gets what it needs from the few lines around it.

mod apps;
mod clipboard;
mod items;
mod manager;
mod terminal;

pub use apps::{apps_for, open_with};
pub use clipboard::{ask_for_copied, copy};
pub use items::with_shell;
pub use manager::{reveal, show_info};
pub use terminal::open_terminal;

use std::path::{Path, PathBuf};

/// The app writes `C:/Users`, and the shell only finds `C:\Users`. A name that is no text was never
/// written by the app.
fn native(path: &Path) -> PathBuf {
    path.to_str().map_or_else(|| path.to_owned(), |path| path.replace('/', "\\").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_written_as_the_shell_expects() {
        assert_eq!(native(Path::new("C:/Users/me/a b.pdf")).to_str(), Some(r"C:\Users\me\a b.pdf"));
        assert_eq!(native(Path::new("C:/")).to_str(), Some(r"C:\"));
        assert_eq!(native(Path::new("//server/share/a.pdf")).to_str(), Some(r"\\server\share\a.pdf"));
    }
}
