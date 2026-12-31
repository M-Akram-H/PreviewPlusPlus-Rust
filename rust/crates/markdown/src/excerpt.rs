//! The part of a note that a link leads to: all of it, a section or a block.
//!
//! Swift: range(of:in:) in MarkdownExcerpt.swift

use crate::{
    outline::headings,
    syntax::{Lines, slug},
};
use live::excerpt::{body_start, find};
use std::ops::Range;

/// `anchor` is what stands behind the `#`. `None` when there is no such heading or block.
pub fn excerpt(text: &str, anchor: Option<&str>) -> Option<Range<usize>> {
    let Some(anchor) = anchor.filter(|anchor| !anchor.is_empty()) else { return Some(body_start(text)..text.len()) };
    if let Some(name) = anchor.strip_prefix('^') {
        return find(text, name);
    }
    let headings = headings(text);
    let wanted = last_part(anchor);
    let (as_slug, as_title) = (slug(wanted), wanted.to_lowercase());
    let is_it =
        |heading: &model::markdown::Heading| heading.slug == as_slug || heading.title.to_lowercase() == as_title;
    let index = headings.iter().position(is_it)?;
    let next = headings[index + 1..].iter().find(|next| next.level <= headings[index].level);
    let lines = Lines::of(text);
    Some(lines.start(headings[index].line)..next.map_or(text.len(), |next| lines.start(next.line)))
}

/// `Chapter#Section` names the way to the last heading.
pub(crate) fn last_part(anchor: &str) -> &str {
    anchor.rsplit('#').find(|part| !part.trim().is_empty()).unwrap_or(anchor).trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift: MarkdownExcerptTests.swift
    #[test]
    fn a_section_ends_where_the_next_one_begins() {
        let text = "---\na: b\n---\nintro ^top\n\n# One\na\n## Über uns\nb\n# Two\nc";
        let part = |anchor| excerpt(text, anchor).map(|range| &text[range]);
        assert_eq!(part(None), Some("intro ^top\n\n# One\na\n## Über uns\nb\n# Two\nc"));
        assert_eq!(part(Some("One")), Some("# One\na\n## Über uns\nb\n"));
        assert_eq!(part(Some("über-uns")), Some("## Über uns\nb\n"));
        assert_eq!(part(Some("One#über uns")), Some("## Über uns\nb\n"));
        assert_eq!(part(Some("^TOP")), Some("intro ^top"));
        assert_eq!((part(Some("Three")), part(Some("^no"))), (None, None));
    }
}
