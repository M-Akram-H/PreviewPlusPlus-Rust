//! The highlights and notes of a file with their words, for a list of all of them
//! (Swift: WorkspaceHighlightScanner in WorkspaceHighlights.swift).

use crate::{PdfFile, Result, text, text::RunningText};
use hayro::hayro_syntax::object::{Array, Dict, Name};
use model::{
    highlights::{Highlight, HighlightKind},
    pdf::{Annotation, AnnotationShape, InkColor, OutlineItem, Rect},
    search::Place,
};
use std::{collections::HashMap, ops::Range};

/// The bookmarks, and then everything else in the order of the file.
pub fn read(file: &PdfFile) -> Result<Vec<Highlight>> {
    let mut found = bookmarks(file);
    if !(0..file.page_count()).any(|page| has_any(file, page)) {
        return Ok(found);
    }
    let annotations = file.annotations()?;
    for annotations in annotations.chunk_by(|a, b| a.page == b.page) {
        found.extend(on_page(file, annotations)?);
    }
    Ok(found)
}

/// Most files have no table of contents, and only those that do are read as a whole.
fn bookmarks(file: &PdfFile) -> Vec<Highlight> {
    if !file.has_outline() {
        return Vec::new();
    }
    let highlight = |OutlineItem { title, page, .. }| Highlight {
        id: format!("{page}:Bookmark"),
        kind: HighlightKind::Bookmark,
        place: Place::Page(page),
        chapter: None,
        excerpt: title,
        color: InkColor::default(),
        mark: None,
    };
    file.bookmarks().into_iter().map(highlight).collect()
}

/// Most files have none. This tells without reading all of the file.
fn has_any(file: &PdfFile, page: usize) -> bool {
    let annotations = file.page(page).ok().and_then(|page| page.raw().get::<Array<'_>>("Annots"));
    annotations.is_some_and(|annotations| {
        annotations.iter::<Dict<'_>>().any(|annotation| {
            let kind = annotation.get::<Name<'_>>("Subtype");
            kind.is_some_and(|kind| {
                matches!(kind.as_str(), "Highlight" | "Underline" | "Squiggly" | "StrikeOut" | "Text" | "FreeText")
            })
        })
    })
}

/// One entry of the list.
struct Entry<'a> {
    first: &'a Annotation,
    kind: HighlightKind,
    /// Its last line on the page.
    end: Option<Rect>,
    /// Which parts of the text it covers, line by line.
    covered: Vec<Range<usize>>,
}

fn on_page(file: &PdfFile, annotations: &[Annotation]) -> Result<Vec<Highlight>> {
    let is_markup = |annotation: &Annotation| matches!(annotation.shape, AnnotationShape::Markup { .. });
    let page = annotations.first().map_or(0, |annotation| annotation.page);
    let text = if annotations.iter().any(is_markup) { Some(text::running(file.page(page)?)) } else { None };
    let mut entries: Vec<Entry<'_>> = Vec::new();
    for annotation in annotations {
        let Some(kind) = HighlightKind::of(&annotation.shape) else { continue };
        let AnnotationShape::Markup { lines, .. } = &annotation.shape else {
            entries.push(Entry { first: annotation, kind, end: None, covered: Vec::new() });
            continue;
        };
        let covered = text.iter().flat_map(|text| lines.iter().filter_map(|line| text.under(line))).collect::<Vec<_>>();
        let end = lines.last().copied();
        match entries.last_mut() {
            Some(last) if text.as_ref().is_some_and(|text| goes_on(last, annotation, kind, lines, &covered, text)) => {
                last.covered.extend(covered);
                last.end = end;
            }
            _ => entries.push(Entry { first: annotation, kind, end, covered }),
        }
    }

    let mut repeats: HashMap<String, usize> = HashMap::new();
    let highlight = |Entry { first, kind, covered, .. }: Entry<'_>| {
        let words = text.as_ref().map(|text| words(&text.text, &covered)).filter(|words| !words.is_empty());
        let excerpt = words.unwrap_or_else(|| first.shape.excerpt().to_owned());
        // Other programs give annotations no name of their own. This one survives reading the file again.
        let key = format!("{page}:{}:{excerpt}", kind.label());
        let count = repeats.entry(key.clone()).or_default();
        let id = format!("{key}:{count}");
        *count += 1;
        Highlight { id, kind, place: Place::Page(page), chapter: None, excerpt, color: first.color, mark: None }
    };
    Ok(entries.into_iter().map(highlight).collect())
}

/// Some programs save a highlight over several lines as one annotation per line. Whether this one goes on where
/// the last one stops, or is a highlight of its own.
fn goes_on(
    last: &Entry<'_>,
    next: &Annotation,
    kind: HighlightKind,
    lines: &[Rect],
    covered: &[Range<usize>],
    text: &RunningText,
) -> bool {
    let (Some(end), Some(start)) = (last.end, lines.first()) else { return false };
    let (Some(before), Some(after)) = (last.covered.last(), covered.first()) else { return false };
    let middle = |line: &Rect| line.y + line.height / 2.0;
    let is_other_line = (middle(start) - middle(&end)).abs() > start.height.min(end.height) / 2.0;
    kind == last.kind
        && next.color == last.first.color
        && is_other_line
        && text.text.get(before.end..after.start).is_some_and(|between| between.trim().is_empty())
}

fn words(text: &str, covered: &[Range<usize>]) -> String {
    let words = covered.iter().filter_map(|part| text.get(part.clone())).flat_map(str::split_whitespace);
    words.collect::<Vec<_>>().join(" ")
}
