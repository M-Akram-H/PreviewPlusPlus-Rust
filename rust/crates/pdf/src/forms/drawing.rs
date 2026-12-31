//! Draws a field with what was entered.

use super::look::Look;
use crate::{
    annotations::appearance::{canvas::Canvas, text_box::words},
    space::PageSpace,
};
use fonts::{Layout, Library, lay_out};
use lopdf::{Document, Stream};
use model::pdf::{Point, Rect, Rgba, TextAlign};

/// Wide enough for any line that is not to be broken.
const ENDLESS: f64 = 1e7;
/// Letters that fit by themselves are not made smaller than this.
const SMALLEST: f64 = 4.0;
/// What long texts start with if the form leaves it open.
const USUAL: f64 = 12.0;
/// Behind the choices that were made.
const CHOSEN: Rgba = Rgba { r: 0.6, g: 0.757, b: 0.855, a: 1.0 };

/// What is written in a field.
pub enum Written<'a> {
    Line(&'a str),
    /// One letter in each of so many cells.
    Cells(&'a str, usize),
    Paragraphs(&'a str),
    /// The rows of a list, from the first one that shows, and which of them are chosen.
    Rows(&'a [(String, bool)]),
}

pub fn text(document: &mut Document, space: &PageSpace, bounds: Rect, look: &Look, written: &Written<'_>) -> Stream {
    let mut canvas = Canvas::new(space);
    paper(&mut canvas, bounds, look);
    // Forms leave twice the width of the frame free on each side.
    let distance = 2.0 * look.line.max(1.0);
    let inner = Rect { x: bounds.x + distance, width: (bounds.width - 2.0 * distance).max(1.0), ..bounds };
    canvas.op("/Tx BMC q");
    canvas.rectangle(bounds.expanded(-look.line.min(bounds.height / 4.0)), "W n");
    match written {
        Written::Line(line) => {
            let line = line.replace('\n', " ");
            let size = if look.size > 0.0 { look.size } else { fitting(&look.font, &line, inner.width, bounds.height) };
            let layout = lay_out(Library::installed(), &look.font, size, &line, ENDLESS);
            words(document, &mut canvas, centered(inner, &layout), &layout, size, look.color, look.align);
        }
        Written::Cells(line, count) => {
            let cell = bounds.width / *count as f64;
            let size = if look.size > 0.0 { look.size } else { fitting(&look.font, "M", cell, bounds.height) };
            let layout = in_cells(lay_out(Library::installed(), &look.font, size, line, ENDLESS), cell);
            let place = centered(Rect { x: bounds.x, width: bounds.width, ..bounds }, &layout);
            words(document, &mut canvas, place, &layout, size, look.color, TextAlign::Left);
        }
        Written::Paragraphs(text) => {
            let (size, layout) = paragraphs(look, text, inner.width, bounds.height - 2.0 * distance);
            let place = Rect { y: bounds.y + distance, ..inner };
            words(document, &mut canvas, place, &layout, size, look.color, look.align);
        }
        Written::Rows(rows) => {
            let size = if look.size > 0.0 { look.size } else { USUAL };
            let text = rows.iter().map(|(row, _)| row.replace('\n', " ")).collect::<Vec<_>>().join("\n");
            let layout = lay_out(Library::installed(), &look.font, size, &text, ENDLESS);
            canvas.fill_with(CHOSEN);
            for (index, _) in rows.iter().enumerate().filter(|(_, (_, is_chosen))| *is_chosen) {
                let y = bounds.y + look.line + index as f64 * layout.line_height;
                canvas.rectangle(Rect { y, height: layout.line_height, ..bounds.expanded(-look.line) }, "f");
            }
            let place = Rect { y: bounds.y + look.line, ..inner };
            words(document, &mut canvas, place, &layout, size, look.color, look.align);
        }
    }
    canvas.op("Q EMC");
    canvas.finish(space, bounds)
}

/// A box that can be ticked, or a round button of which one can be on.
pub fn tick(space: &PageSpace, bounds: Rect, look: &Look, is_round: bool, is_on: bool) -> Stream {
    let mut canvas = Canvas::new(space);
    let side = bounds.width.min(bounds.height);
    let square = Rect { x: 0.0, y: 0.0, width: side, height: side };
    let square = square.centered_at(Point { x: bounds.x + bounds.width / 2.0, y: bounds.y + bounds.height / 2.0 });
    // Without any frame there would be nothing to click on.
    let look = Look { frame: look.frame.or(Some(look.color)), ..look.clone() };
    if is_round {
        if let Some(frame) = look.frame {
            canvas.stroke_with(frame);
            canvas.op(&format!("{:.2} w", look.line.max(0.5)));
            canvas.ellipse(square.expanded(-look.line.max(0.5) / 2.0));
        }
    } else {
        paper(&mut canvas, square, &look);
    }
    if is_on {
        let sign = if is_round && look.tick == b'4' { b'l' } else { look.tick };
        draw_sign(&mut canvas, square, look.color, sign);
    }
    canvas.finish(space, bounds)
}

/// The signs that forms use, drawn with a few lines. Their names are letters of ZapfDingbats.
fn draw_sign(canvas: &mut Canvas, square: Rect, color: Rgba, sign: u8) {
    let at = |x: f64, y: f64| Point { x: square.x + square.width * x, y: square.y + square.height * y };
    canvas.stroke_with(color);
    match sign {
        b'l' => {
            // A thick ring without a hole.
            canvas.op(&format!("{:.2} w", square.width * 0.25));
            canvas.ellipse(square.expanded(-square.width * 0.375));
        }
        b'n' => {
            canvas.fill_with(color);
            canvas.rectangle(square.expanded(-square.width * 0.25), "f");
        }
        b'8' => {
            canvas.op(&format!("{:.2} w 1 J", square.width * 0.1));
            canvas.polyline(&[at(0.25, 0.25), at(0.75, 0.75)]);
            canvas.polyline(&[at(0.75, 0.25), at(0.25, 0.75)]);
        }
        _ => {
            canvas.op(&format!("{:.2} w 1 J 1 j", square.width * 0.11));
            canvas.polyline(&[at(0.24, 0.54), at(0.42, 0.74), at(0.77, 0.27)]);
        }
    }
}

fn paper(canvas: &mut Canvas, bounds: Rect, look: &Look) {
    if let Some(paper) = look.paper {
        canvas.fill_with(paper);
        canvas.rectangle(bounds, "f");
    }
    let Some(frame) = look.frame.filter(|_| look.line > 0.0) else { return };
    canvas.stroke_with(frame);
    canvas.op(&format!("{:.2} w 0 J 0 j", look.line));
    if look.is_underline {
        let y = bounds.bottom() - look.line / 2.0;
        canvas.polyline(&[Point { x: bounds.x, y }, Point { x: bounds.right(), y }]);
    } else {
        canvas.rectangle(bounds.expanded(-look.line / 2.0), "S");
    }
}

fn centered(place: Rect, layout: &Layout) -> Rect {
    Rect { y: place.y + (place.height - layout.height()) / 2.0, ..place }
}

/// As large as the field allows.
fn fitting(font: &str, line: &str, width: f64, height: f64) -> f64 {
    let layout = lay_out(Library::installed(), font, 100.0, line, ENDLESS);
    let by_height = (height - 2.0) / layout.line_height * 100.0;
    let long = layout.lines.first().map_or(0.0, |line| line.width);
    let by_width = if long > 0.0 { width / long * 100.0 } else { by_height };
    by_height.min(by_width).max(SMALLEST)
}

fn paragraphs(look: &Look, text: &str, width: f64, height: f64) -> (f64, Layout) {
    let mut size = if look.size > 0.0 { look.size } else { USUAL };
    loop {
        let layout = lay_out(Library::installed(), &look.font, size, text, width);
        if look.size > 0.0 || layout.height() <= height || size <= SMALLEST {
            return (size, layout);
        }
        size -= 0.5;
    }
}

/// Puts each letter into the middle of a cell of its own.
fn in_cells(mut layout: Layout, cell: f64) -> Layout {
    for glyph in layout.lines.iter_mut().flat_map(|line| &mut line.runs).flat_map(|run| &mut run.glyphs) {
        glyph.offset.0 += (cell - glyph.advance) / 2.0;
        glyph.advance = cell;
    }
    layout
}
