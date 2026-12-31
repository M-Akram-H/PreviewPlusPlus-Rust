//! A text without accents, and without spaces where they do not matter, that knows where its letters came from.

use std::ops::Range;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub struct Relaxed {
    pub text: String,
    /// For every byte of the text, the letter it came from.
    origins: Vec<(usize, usize)>,
    /// How long the original is.
    end: usize,
}

impl Relaxed {
    pub fn new(original: &str, skips_spaces: bool) -> Self {
        let mut text = String::with_capacity(original.len());
        let mut origins: Vec<(usize, usize)> = Vec::with_capacity(original.len());
        let mut previous = 0..0;
        for (start, char) in original.char_indices() {
            let end = start + char.len_utf8();
            // An accent of its own belongs to the letter before it.
            if is_combining_mark(char) {
                let (from, to) = (previous.start, previous.end);
                origins[from..to].iter_mut().for_each(|origin| origin.1 = end);
                continue;
            }
            if skips_spaces && char.is_whitespace() {
                continue;
            }
            let from = text.len();
            text.extend(char.nfd().filter(|part| !is_combining_mark(*part)));
            origins.resize(text.len(), (start, end));
            previous = from..text.len();
        }
        Self { text, origins, end: original.len() }
    }

    /// The same place in the original.
    pub fn origin(&self, range: Range<usize>) -> Range<usize> {
        let start = self.origins.get(range.start).map_or(self.end, |origin| origin.0);
        if range.is_empty() { start..start } else { start..self.origins[range.end - 1].1 }
    }
}

/// Without accents.
pub fn fold(text: &str) -> String {
    text.nfd().filter(|char| !is_combining_mark(*char)).collect()
}
