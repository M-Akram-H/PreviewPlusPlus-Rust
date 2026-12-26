//! Groups loose glyphs into words and lines.
//!
//! PDFs rarely store spaces or line breaks, so both are read from the gaps.

use super::scan::PlacedGlyph;
use model::pdf::{TextLine, Word};

/// Gaps are measured in font sizes.
const WORD_GAP: f64 = 0.17;
/// A gap this wide separates columns or table cells.
const COLUMN_GAP: f64 = 2.5;
const BASELINE_DRIFT: f64 = 0.45;

pub fn lines(glyphs: &[PlacedGlyph]) -> Vec<TextLine> {
    let mut lines: Vec<TextLine> = Vec::new();
    for (step, PlacedGlyph { text, bounds, .. }) in steps(glyphs) {
        let word = || Word { text: text.clone(), bounds: *bounds };
        let line = lines.last_mut().filter(|_| step != Step::NewLine);
        match line.map(|line| &mut line.words) {
            None => lines.push(TextLine { words: vec![word()] }),
            Some(words) if step == Step::NewWord => words.push(word()),
            Some(words) => {
                if let Some(last) = words.last_mut() {
                    last.text.push_str(text);
                    last.bounds = last.bounds.union(bounds);
                }
            }
        }
    }
    lines
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    SameWord,
    NewWord,
    NewLine,
}

/// Every glyph that can be seen, and whether a new word or line starts with it.
pub fn steps(glyphs: &[PlacedGlyph]) -> impl Iterator<Item = (Step, &PlacedGlyph)> {
    let mut previous: Option<&PlacedGlyph> = None;
    let mut after_space = false;
    glyphs.iter().filter_map(move |glyph| {
        if glyph.text.trim().is_empty() {
            after_space = true;
            return None;
        }
        let step = match previous.map_or(Step::NewLine, |previous| step(previous, glyph)) {
            Step::SameWord if after_space => Step::NewWord,
            step => step,
        };
        previous = Some(glyph);
        after_space = false;
        Some((step, glyph))
    })
}

fn step(previous: &PlacedGlyph, next: &PlacedGlyph) -> Step {
    let size = previous.size.max(next.size).max(1.0);
    let gap = (next.origin.x - previous.bounds.right()) / size;
    let drift = (next.origin.y - previous.origin.y).abs() / size;
    if drift > BASELINE_DRIFT || !(-1.0..COLUMN_GAP).contains(&gap) {
        Step::NewLine
    } else if gap > WORD_GAP {
        Step::NewWord
    } else {
        Step::SameWord
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::pdf::{Point, Rect};

    fn glyph(text: &str, x: f64, y: f64) -> PlacedGlyph {
        let bounds = Rect { x, y: y - 8.0, width: 5.0, height: 10.0 };
        PlacedGlyph { text: text.into(), origin: Point { x, y }, bounds, size: 10.0 }
    }

    #[test]
    fn gaps_become_words_and_drops_become_lines() {
        let glyphs = [
            glyph("a", 0.0, 10.0),
            glyph("b", 5.0, 10.0),
            glyph("c", 13.0, 10.0),
            glyph("d", 0.0, 24.0),
            glyph("e", 300.0, 24.0),
        ];
        let text: Vec<_> = lines(&glyphs).iter().map(TextLine::text).collect();
        assert_eq!(text, ["ab c", "d", "e"]);
    }

    #[test]
    fn a_stored_space_splits_words_however_narrow() {
        let glyphs = [glyph("a", 0.0, 10.0), glyph(" ", 5.0, 10.0), glyph("b", 5.5, 10.0)];
        assert_eq!(lines(&glyphs)[0].text(), "a b");
    }
}
