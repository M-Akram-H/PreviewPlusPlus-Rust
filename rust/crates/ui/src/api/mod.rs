//! A typed client for the server's HTTP interface.

mod app;
mod documents;
mod door;
mod files;
mod floating;
mod pdfs;
mod pictures;
mod recording;
mod request;
mod signatures;
mod tabs;
mod updates;
mod windows;

pub use app::*;
pub use door::needs_password;
pub use floating::*;
pub use recording::*;
pub use request::{Result, encode, socket};
pub use signatures::*;
pub use tabs::*;
pub use updates::*;
pub use windows::*;

use uuid::Uuid;

/// The routes of one workspace. Its methods are spread over the files of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Project(pub Uuid);

impl Project {
    fn at(self, rest: &str) -> String {
        format!("/api/workspaces/{}/{rest}", self.0)
    }

    /// The address of a route that takes a document.
    fn about(self, route: &str, path: &str) -> String {
        self.at(&format!("{route}?path={}", encode(path)))
    }
}
