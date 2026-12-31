//! Forms: what a reader can type into, choose from, tick and press (Swift: PDFFormActions.swift). On macOS, PDFKit does
//! most of this.
//!
//! * `widget` finds the fields on the pages, `read` tells what the window has to know about them.
//! * `fill` writes what was entered into the file, `buttons` does what a pressed button stands for.
//! * `look` reads how a field is meant to look, `drawing` draws it like that with something new in it.

mod buttons;
mod drawing;
mod fill;
mod look;
mod read;
mod widget;

pub use fill::fill;
pub use read::read;
