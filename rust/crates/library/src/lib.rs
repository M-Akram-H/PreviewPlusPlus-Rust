//! The files of a workspace.
//!
//! Every path that reaches the disk goes through [`Folder`], which refuses to leave
//! the workspace however the path is written and wherever symlinks lead.

mod content;
mod encoding;
mod error;
mod everywhere;
mod folder;
mod moving;
mod names;
mod offloaded;
mod operations;
mod paths;
mod trash_can;
mod tree;
mod version;
mod watcher;

pub use content::{overwrite_text, read_bytes, read_text, read_words, replace, replace_text, write_new};
pub use error::{LibraryError, Result};
pub use everywhere::{files_in, places_in, search_places};
pub use folder::Folder;
pub use moving::move_file;
pub use names::check_name;
pub use offloaded::is_offloaded;
pub use operations::{
    create_file, create_folder, create_nested, duplicate, movable, move_to, paste, rename, with_extension,
};
pub use paths::{path_text, real_path};
pub use trash_can::{Discarded, TrashCan};
pub use tree::{all_paths, file_paths, listed_files, read_tree, read_tree_in, sort};
pub use version::version_of;
pub use watcher::Watcher;
