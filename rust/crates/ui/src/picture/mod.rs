//! Looking at pictures (Swift: ImageViewerView.swift).
//!
//! `document` knows the zoom and how the picture is turned, `text` the words in it, `view` shows it.
//! `crop` chooses a part of it, and `editing` changes the file.

mod crop;
mod document;
mod editing;
mod held;
mod info;
mod text;
mod view;

pub use document::PictureDocument;
pub use view::PictureView;
