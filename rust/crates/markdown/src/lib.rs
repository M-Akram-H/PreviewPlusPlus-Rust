//! Notes: Markdown with math, diagrams, `[[wikilinks]]` and `#tags`.
//!
//! * [`outline`] lists what a note contains, for the index.
//! * [`excerpt`] finds the part of a note that a link leads to.
//! * [`written_links`] says where its links are written, to change them.
//! * [`slides`] cuts it into slides.
//! * [`render`] turns it into safe HTML, asking a [`Resolver`] where links lead.

mod excerpt;
mod outline;
mod readable;
mod render;
mod resolver;
mod slides;
mod syntax;
mod written;

pub use excerpt::excerpt;
pub use outline::{NoteLink, NoteTag, Outline, outline};
pub use render::{RenderStyle, render};
pub use resolver::{Resolver, split_anchor};
pub use slides::slides;
pub use written::{WrittenLink, written_links};
