//! Writing and reading notes and other text files.
//!
//! * `document` is the text and its way to the disk and back.
//! * `editor` is where it is written, `preview` what it looks like.
//! * `armed` are formats that wait for words to be selected, `around` the signs among them.
//! * `attachments` are links to files that were dropped or pasted.
//! * `embeds` shows PDFs within a note.
//! * `recovery` is what can be done when a note cannot be saved, and `kept` looks after its words until then.
//! * `links` says where its links lead, `position` which line is at the top, and `hold` keeps it there.
//! * `slides` presents a note over the whole screen.
//! * `rich` is what is different about rich text, `json` about JSON.
//! * `vim` turns keys into commands, if that is wanted.
//! * `completion` is the list next to the cursor, `math` helps with formulas,
//!   `diagrams` with Mermaid.
//! * `code` is what is different about programs, `envelope` about files from Windows.
//! * `finding`, `replacing` and `formatting` are what the find bar and the menus do.
//! * `moment` writes dates, `template` fills in templates, and `splitting` moves words into a new note.
//! * `editing`, `format`, `typing`, `pairs`, `offsets` and `words` are plain text logic, with tests.

mod armed;
mod around;
mod attachments;
mod code;
mod completion;
mod diagrams;
mod document;
mod editing;
mod editor;
mod embeds;
mod envelope;
mod finding;
mod format;
mod formatting;
mod hold;
mod json;
mod kept;
mod links;
mod math;
mod moment;
mod offsets;
mod pairs;
mod position;
mod preview;
mod problems;
mod recovery;
mod replacing;
mod rich;
mod slides;
mod splitting;
mod staying;
pub mod template;
mod title;
mod typing;
mod view;
mod vim;
mod word_pill;
mod words;

pub use armed::Format;
pub use around::Signs;
pub use document::Status;
pub use editing::Change;
pub use editor::Editor;
pub use links::{create_note, follow_target};
pub use moment::Moment;
pub use position::{scroller_of, top_line};
pub use preview::typeset;
pub use rich::{Panel as RichPanelKind, RichFormat, rich_html};
pub use slides::Slides;
pub use view::NoteView;
