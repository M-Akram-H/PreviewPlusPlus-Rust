//! The words on a page and where they are.

mod layout;
mod running;
mod scan;
mod search;

pub use running::RunningText;
pub use scan::PageScan;
pub use search::find;

use hayro::hayro_syntax::page::Page;
use model::pdf::TextLine;

pub fn lines(page: &Page<'_>) -> Vec<TextLine> {
    layout::lines(&PageScan::of(page).glyphs)
}

pub fn running(page: &Page<'_>) -> RunningText {
    RunningText::of(&PageScan::of(page).glyphs)
}
