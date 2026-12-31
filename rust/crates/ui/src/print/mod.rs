//! Printing. Notes get a sheet with options first; everything else goes straight to the print dialog.
//! A chapter of a book prints itself, see `book/printing.rs`.

mod cuts;
mod dom;
mod footnotes;
mod layout;
mod options;
mod pictures;
mod printer;
mod sheet;
mod text;

pub use layout::load_pictures;
pub use pictures::{print_pdf, print_picture};
pub use sheet::PrintSheet;
pub use text::print_text;
