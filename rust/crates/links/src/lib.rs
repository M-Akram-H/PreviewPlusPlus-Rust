//! Which document links to which.
//!
//! An [`Index`] is kept per workspace and refreshed when files change. It answers where
//! a link leads, who links here, where a `#tag` is used, and what the graph looks like.
//!
//! A [`Rewriter`] changes the links in notes when what they lead to has another name.

mod graph;
mod index;
mod names;
mod rewriting;

pub use index::Index;
pub use names::same_name;
pub use rewriting::{Moves, Rewriter, Rewritten};
