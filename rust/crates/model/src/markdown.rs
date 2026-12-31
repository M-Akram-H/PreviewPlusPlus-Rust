//! Rendered notes.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderRequest {
    /// Whether `text` is only a part of the note, as the editor shows it among the words.
    #[serde(default)]
    pub is_block: bool,
    /// The note being rendered, so relative links and pictures resolve.
    pub path: String,
    pub text: String,
}

/// Sanitised HTML. Math and diagrams are left as marked-up source for the page to typeset.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderedNote {
    pub html: String,
    pub headings: Vec<Heading>,
    pub links: Vec<RenderedLink>,
    /// The lines of all elements with a `data-block`, in the order of the page: the first one, and the one after the
    /// last. They are not in the page itself, where a new line at the top would change every block below.
    #[serde(default)]
    pub blocks: Vec<(usize, usize)>,
    pub has_math: bool,
    pub has_diagrams: bool,
}

/// A link in a note, for the list of the left island.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderedLink {
    pub label: String,
    /// As it is written in the note.
    pub target: String,
    /// The document it leads to. `None` for the internet and for documents that do not exist.
    pub path: Option<String>,
    pub anchor: Option<String>,
    pub is_external: bool,
    /// Why it leads nowhere, if nobody can write a note there.
    #[serde(default)]
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heading {
    pub level: usize,
    pub title: String,
    /// The heading's `id` in the rendered page.
    pub slug: String,
    /// Counted from zero.
    pub line: usize,
}
