//! Which document links to which.
//!
//! An [`Index`] is kept per workspace and refreshed when files change. It answers where
//! a link leads, who links here, who names a note without a link, where a `#tag` is used, and what the graph looks like.
//!
//! A [`Rewriter`] changes the links in notes when what they lead to has another name. [`link_to`] writes a new link.

mod graph;
mod index;
mod names;
mod rewriting;
mod unlinked;
mod writing;

pub use index::Index;
pub use names::same_name;
pub use rewriting::{Moves, Rewriter, Rewritten};
pub use writing::link_to;
