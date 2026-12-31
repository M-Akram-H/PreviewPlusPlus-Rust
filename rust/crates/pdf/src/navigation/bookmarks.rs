//! Bookmarked pages: entries in the PDF's own table of contents, under one heading. They travel with the file, and every
//! other reader shows them too (Swift: PDFDocumentEngine+Bookmarks.swift).

use super::destination::Destinations;
use crate::{
    PdfError, Result,
    space::{PageSpace, real},
};
use lopdf::{Dictionary, Document, Object, ObjectId, decode_text_string, dictionary, text_string};
use model::pdf::{OutlineItem, Point};
use std::collections::HashSet;

const HEADING: &str = "Bookmarks";
/// Enough for any real book.
const MAX_ENTRIES: usize = 5_000;
/// The longest title, in letters.
const MAX_TITLE: usize = 60;

struct Bookmark {
    id: ObjectId,
    page: usize,
    title: Option<String>,
}

/// One for each bookmarked page, in page order.
pub fn read(document: &Document) -> Vec<OutlineItem> {
    let item = |Bookmark { page, title, .. }| {
        let title = title.unwrap_or_else(|| format!("Page {}", page + 1));
        OutlineItem { title, page, level: 0 }
    };
    let mut items: Vec<_> = all(document).into_iter().map(item).collect();
    items.dedup_by_key(|item| item.page);
    items
}

/// Bookmarks a page under `title`, or takes its bookmark away.
pub fn set(document: &mut Document, page: usize, title: Option<&str>, space: &PageSpace) -> Result<()> {
    let existing = all(document);
    let Some(title) = title else {
        for bookmark in existing.iter().filter(|bookmark| bookmark.page == page) {
            detach(document, bookmark.id)?;
        }
        if let Some(heading) = heading(document)
            && children(document, heading).is_empty()
        {
            detach(document, heading)?;
        }
        return recount(document);
    };
    if existing.iter().any(|bookmark| bookmark.page == page) {
        return Ok(());
    }
    let target = document.page_iter().nth(page).ok_or(PdfError::NoSuchPage(page))?;
    let heading = match heading(document) {
        Some(heading) => heading,
        None => {
            let root = make_root(document)?;
            let heading = document.add_object(dictionary! { "Title" => text_string(HEADING) });
            attach(document, heading, root, None)?;
            heading
        }
    };
    let [left, top] = space.point_to_user(Point { x: 0.0, y: 0.0 });
    let place = vec![target.into(), "XYZ".into(), real(left), real(top), Object::Null];
    let entry = document.add_object(dictionary! { "Title" => text_string(title), "Dest" => place });
    let next = existing.iter().find(|bookmark| bookmark.page > page).map(|bookmark| bookmark.id);
    attach(document, entry, heading, next)?;
    recount(document)
}

/// The first words on the page say more than its number, which can also change.
pub fn title<'a>(lines: impl IntoIterator<Item = &'a str>, page: usize) -> String {
    let has_words = |line: &&str| line.chars().count() > 2 && line.chars().any(char::is_alphabetic);
    let Some(line) = lines.into_iter().map(str::trim).find(has_words) else { return format!("Page {}", page + 1) };
    match line.char_indices().nth(MAX_TITLE) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.to_owned(),
    }
}

/// The bookmarks whose pages are still there, in page order.
fn all(document: &Document) -> Vec<Bookmark> {
    let Some(heading) = heading(document) else { return Vec::new() };
    let destinations = Destinations::new(document);
    let bookmark = |id| {
        let entry = document.get_dictionary(id).ok()?;
        Some(Bookmark { id, page: destinations.of(entry)?.page, title: name(document, entry) })
    };
    let mut found: Vec<_> = children(document, heading).into_iter().filter_map(bookmark).collect();
    found.sort_by_key(|bookmark| bookmark.page);
    found
}

/// What holds the bookmarks: the last entry with this name that is not below another one.
fn heading(document: &Document) -> Option<ObjectId> {
    let is_heading = |id: &ObjectId| {
        let entry = document.get_dictionary(*id).ok();
        entry.and_then(|entry| name(document, entry)).is_some_and(|name| name == HEADING)
    };
    children(document, root(document)?).into_iter().rev().find(is_heading)
}

fn root(document: &Document) -> Option<ObjectId> {
    document.catalog().ok()?.get(b"Outlines").ok()?.as_reference().ok()
}

fn make_root(document: &mut Document) -> Result<ObjectId> {
    if let Some(root) = root(document).filter(|root| document.get_dictionary(*root).is_ok()) {
        return Ok(root);
    }
    let root = document.add_object(dictionary! { "Type" => "Outlines" });
    document.catalog_mut()?.set("Outlines", root);
    Ok(root)
}

fn name(document: &Document, entry: &Dictionary) -> Option<String> {
    let title = decode_text_string(entry.get_deref(b"Title", document).ok()?).ok()?;
    let title = title.trim();
    (!title.is_empty()).then(|| title.to_owned())
}

/// Damaged files can have entries that point in circles.
fn children(document: &Document, parent: ObjectId) -> Vec<ObjectId> {
    let mut visited = HashSet::new();
    let mut found = Vec::new();
    let mut next = neighbour(document, parent, b"First");
    while let Some(id) = next.filter(|id| visited.insert(*id) && visited.len() <= MAX_ENTRIES) {
        found.push(id);
        next = neighbour(document, id, b"Next");
    }
    found
}

fn neighbour(document: &Document, id: ObjectId, key: &[u8]) -> Option<ObjectId> {
    document.get_dictionary(id).ok()?.get(key).ok()?.as_reference().ok()
}

/// Points an entry at another one, or at none.
fn point(document: &mut Document, id: ObjectId, key: &str, to: Option<ObjectId>) -> Result<()> {
    let entry = document.get_dictionary_mut(id)?;
    match to {
        Some(to) => entry.set(key, to),
        None => drop(entry.remove(key.as_bytes())),
    }
    Ok(())
}

/// Puts an entry before `next`, or at the end.
fn attach(document: &mut Document, id: ObjectId, parent: ObjectId, next: Option<ObjectId>) -> Result<()> {
    let siblings = children(document, parent);
    let at = siblings.iter().position(|sibling| Some(*sibling) == next).unwrap_or(siblings.len());
    let previous = at.checked_sub(1).map(|before| siblings[before]);
    let next = siblings.get(at).copied();
    point(document, id, "Parent", Some(parent))?;
    point(document, id, "Prev", previous)?;
    point(document, id, "Next", next)?;
    match previous {
        Some(previous) => point(document, previous, "Next", Some(id))?,
        None => point(document, parent, "First", Some(id))?,
    }
    match next {
        Some(next) => point(document, next, "Prev", Some(id)),
        None => point(document, parent, "Last", Some(id)),
    }
}

fn detach(document: &mut Document, id: ObjectId) -> Result<()> {
    let [parent, previous, next] = [&b"Parent"[..], b"Prev", b"Next"].map(|key| neighbour(document, id, key));
    match previous {
        Some(previous) => point(document, previous, "Next", next)?,
        None => parent.map_or(Ok(()), |parent| point(document, parent, "First", next))?,
    }
    match next {
        Some(next) => point(document, next, "Prev", previous)?,
        None => parent.map_or(Ok(()), |parent| point(document, parent, "Last", previous))?,
    }
    document.objects.remove(&id);
    Ok(())
}

/// Every level says how many entries are visible in it. A closed one says it with a minus.
fn recount(document: &mut Document) -> Result<()> {
    if let Some(heading) = heading(document) {
        let count = children(document, heading).len() as i64;
        let is_closed = count_of(document, heading) < 0;
        document.get_dictionary_mut(heading)?.set("Count", if is_closed { -count } else { count });
    }
    let Some(root) = root(document) else { return Ok(()) };
    let count: i64 = children(document, root).into_iter().map(|id| 1 + count_of(document, id).max(0)).sum();
    document.get_dictionary_mut(root)?.set("Count", count);
    Ok(())
}

fn count_of(document: &Document, id: ObjectId) -> i64 {
    let entry = document.get_dictionary(id).ok();
    entry.and_then(|entry| entry.get_deref(b"Count", document).ok()?.as_i64().ok()).unwrap_or_default()
}
