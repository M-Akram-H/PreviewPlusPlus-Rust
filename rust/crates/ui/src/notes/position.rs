//! Which line is at the top of a note, and the way back there
//! (Swift: EditorScrollPosition in MarkdownNSTextView.swift).
//!
//! A line that is written knows its place. Of a rendered note only the blocks do, so what lies in one or between two of
//! them is estimated.
//!
//! A place is a line and how much of it is above the top: 7.5 is the middle of line 7. What is less than zero is above
//! the text, where the title is: -1 is the very beginning.

use super::{document::NoteDocument, editor::Editor, offsets::start_of_line};
use crate::browser::style_value;
use leptos::prelude::*;
use model::session::MarkdownMode;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

/// A place, and how far to scroll to get there.
type Mark = (f64, f64);

/// The line at the top of what can be seen.
pub fn top_line(editor: Editor) -> Option<usize> {
    // Which is no line at all before the text.
    top(editor).map(|place| place.max(0.0) as usize)
}

/// Brings a line to the top, without moving the cursor.
pub fn scroll_to_line(editor: Editor, line: usize) {
    scroll_to(editor, if line == 0 { -1.0 } else { line as f64 });
}

/// The place at the top. `None` if the note does not show.
pub(super) fn top(editor: Editor) -> Option<f64> {
    let scroller = scroller_of(editor).filter(|scroller| scroller.client_height() > 0)?;
    if untrack(|| editor.document.mode()) == MarkdownMode::Edit {
        return editor.top(&scroller);
    }
    let marks = marks(editor.document, &editor.page.get_untracked()?, &scroller);
    Some(between(marks.iter().map(|(place, offset)| (*offset, *place)), f64::from(scroller.scroll_top())))
}

pub(super) fn scroll_to(editor: Editor, place: f64) {
    let Some(scroller) = scroller_of(editor) else { return };
    if untrack(|| editor.document.mode()) == MarkdownMode::Edit {
        return editor.scroll_to(&scroller, place);
    }
    let Some(page) = editor.page.get_untracked() else { return };
    scroller.set_scroll_top(between(marks(editor.document, &page, &scroller).into_iter(), place).round() as i32);
}

/// What scrolls, which depends on whether the note is written or read.
pub fn scroller_of(editor: Editor) -> Option<Element> {
    if untrack(|| editor.document.mode()) == MarkdownMode::Edit {
        editor.element()?.closest(".writing").ok()?
    } else {
        editor.page.get_untracked()?.closest(".reading").ok()?
    }
}

/// How far below the upper edge a block begins if it is brought to the top, because of what floats there.
pub(super) fn margin_of(block: &Element) -> f64 {
    style_value(block, "scroll-margin-top").trim_end_matches("px").parse().unwrap_or(0.0)
}

/// Where in the text a block begins that something on the rendered page is in.
pub(super) fn line_at(editor: Editor, element: &Element) -> Option<usize> {
    let block = element.closest("[data-block]").ok()??;
    let blocks = editor.page.get_untracked()?.query_selector_all("[data-block]").ok()?;
    let index = (0..blocks.length()).find(|index| blocks.item(*index).is_some_and(|known| known == *block))?;
    let (line, _) = editor.document.rendered.with_untracked(|note| note.blocks.get(index as usize).copied())?;
    Some(editor.document.text.with_untracked(|text| start_of_line(text, line)))
}

fn marks(document: NoteDocument, page: &HtmlElement, scroller: &Element) -> Vec<Mark> {
    let mut marks = vec![(-1.0, 0.0)];
    let (Some(first), Some(last)) = (page.first_element_child(), page.last_element_child()) else { return marks };
    let edge = scroller.get_bounding_client_rect().top() - f64::from(scroller.scroll_top()) + margin_of(&first);
    let mut mark = |place: usize, y: f64| {
        let mark = (place as f64, y - edge);
        // Notes at the foot of a page are not where they were written.
        if marks.last().is_none_or(|before| before.0 <= mark.0 && before.1 <= mark.1) {
            marks.push(mark);
        }
    };
    mark(0, first.get_bounding_client_rect().top());
    document.rendered.with_untracked(|note| {
        let Ok(found) = page.query_selector_all("[data-block]") else { return };
        // For a moment, the page may still show the note from before.
        if found.length() as usize != note.blocks.len() {
            return;
        }
        for (index, &(start, end)) in note.blocks.iter().enumerate() {
            let block = found.item(index as u32).and_then(|block| block.dyn_into::<Element>().ok());
            let Some(bounds) = block.map(|block| block.get_bounding_client_rect()) else { continue };
            // Folded, it is nowhere.
            if bounds.width() == 0.0 && bounds.height() == 0.0 {
                continue;
            }
            mark(start, bounds.top());
            if end > start {
                mark(end, bounds.bottom());
            }
        }
    });
    let lines = document.text.with_untracked(|text| text.matches('\n').count() + 1);
    mark(lines, last.get_bounding_client_rect().bottom());
    marks
}

/// Reads the value at `at` off the line through some points, which are in order.
fn between(mut points: impl Iterator<Item = (f64, f64)>, at: f64) -> f64 {
    let Some(mut before) = points.next() else { return 0.0 };
    for next in points {
        if next.0 > at {
            let share = (at - before.0).max(0.0) / (next.0 - before.0);
            return before.1 + share * (next.1 - before.1);
        }
        before = next;
    }
    before.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_lie_between_the_blocks() {
        // Below a title, a paragraph of two lines, an empty one, and a paragraph of one line that is very long.
        let marks: [Mark; 5] = [(-1.0, 0.0), (0.0, 80.0), (2.0, 120.0), (3.0, 140.0), (4.0, 540.0)];
        let offset = |place: f64| between(marks.into_iter(), place);
        let place = |offset: f64| between(marks.iter().map(|(place, offset)| (*offset, *place)), offset);
        assert_eq!([-1.0, 0.0, 1.0, 3.0, 3.5, 99.0].map(offset), [0.0, 80.0, 100.0, 140.0, 340.0, 540.0]);
        assert_eq!([0.0, 80.0, 100.0, 140.0, 340.0, 9000.0].map(place), [-1.0, 0.0, 1.0, 3.0, 3.5, 4.0]);
        assert_eq!(between(std::iter::empty(), 5.0), 0.0);
    }
}
