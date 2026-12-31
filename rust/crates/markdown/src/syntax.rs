//! The dialect, shared by the outline and the renderer so they always agree.

pub use live::options;
use std::{collections::HashMap, ops::Range};

/// The `#tags` in a run of words. `starts_word` is false right after other text.
pub fn tags(words: &str, starts_word: bool) -> impl Iterator<Item = Range<usize>> + '_ {
    words.match_indices('#').filter_map(move |(start, _)| {
        let is_start = words[..start].chars().next_back().map_or(starts_word, char::is_whitespace);
        live::tag(&words[start..]).filter(|_| is_start).map(|length| start..start + length)
    })
}

/// Gives every heading an id that is unique within its note.
#[derive(Default)]
pub struct Slugs(HashMap<String, usize>);

impl Slugs {
    pub fn next(&mut self, title: &str) -> String {
        let slug = slug(title);
        let count = self.0.entry(slug.clone()).or_default();
        *count += 1;
        if *count == 1 { slug } else { format!("{slug}-{}", *count - 1) }
    }
}

pub fn slug(title: &str) -> String {
    let lower = title.trim().to_lowercase();
    let kept: String =
        lower.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace() || "-_".contains(*c)).collect();
    let slug = kept.split_whitespace().collect::<Vec<_>>().join("-");
    if slug.is_empty() { lower } else { slug }
}

/// Turns byte offsets into line numbers, counted from zero.
pub struct Lines(Vec<usize>);

impl Lines {
    pub fn of(text: &str) -> Self {
        Self(std::iter::once(0).chain(text.match_indices('\n').map(|(index, _)| index + 1)).collect())
    }

    pub fn at(&self, offset: usize) -> usize {
        self.0.partition_point(|&start| start <= offset).saturating_sub(1)
    }

    /// Where a line begins.
    pub fn start(&self, line: usize) -> usize {
        self.0[line]
    }
}
