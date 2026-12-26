//! The text of a page in one piece, which knows where on the page each letter is.

use super::layout::{Step, steps};
use super::scan::PlacedGlyph;
use model::pdf::Rect;
use std::ops::Range;

pub struct RunningText {
    /// Words are separated by spaces, lines by line breaks.
    pub text: String,
    /// The part of the text that a glyph stands for, and its box on the page.
    places: Vec<(Range<usize>, Rect)>,
}

impl RunningText {
    pub(super) fn of(glyphs: &[PlacedGlyph]) -> Self {
        let (mut text, mut places) = (String::new(), Vec::new());
        for (step, glyph) in steps(glyphs) {
            if !text.is_empty() {
                text.push_str(match step {
                    Step::SameWord => "",
                    Step::NewWord => " ",
                    Step::NewLine => "\n",
                });
            }
            let start = text.len();
            text.push_str(&glyph.text);
            places.push((start..text.len(), glyph.bounds));
        }
        Self { text, places }
    }

    /// The part of the text that lies in this area.
    pub fn under(&self, area: &Rect) -> Option<Range<usize>> {
        let is_inside = |bounds: &Rect| {
            // The middle of a letter, because the edges can touch the lines above and below.
            let (x, y) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
            (area.x..=area.right()).contains(&x) && (area.y..=area.bottom()).contains(&y)
        };
        let inside = self.places.iter().filter(|(_, bounds)| is_inside(bounds)).map(|(range, _)| range.clone());
        inside.reduce(|all, range| all.start.min(range.start)..all.end.max(range.end))
    }
}
