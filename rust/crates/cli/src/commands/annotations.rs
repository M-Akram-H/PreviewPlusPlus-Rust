use crate::failure::Unsupported;
use library::Folder;
use model::{book::MarkKind, document::DocumentKind};
use pdf::PdfFile;
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};
use storage::Store;

pub fn run(file: &Path) -> anyhow::Result<()> {
    let (folder, name) = super::locate(file)?;
    let annotations = match DocumentKind::detect(&name) {
        Some(DocumentKind::Pdf) => in_pdf(&folder, &name)?,
        Some(DocumentKind::Epub) => in_book(&folder, &name)?,
        _ => return Err(Unsupported("Only PDFs and books have annotations.").into()),
    };
    super::print(&annotations.into())
}

fn in_pdf(folder: &Folder, name: &str) -> anyhow::Result<Vec<Value>> {
    let file = PdfFile::open(Arc::new(library::read_bytes(folder, name)?))?;
    let annotations = file.annotations()?;
    let listed = annotations.iter().map(|annotation| {
        json!({
            "page": annotation.page + 1,
            "type": annotation.shape.label(),
            "text": annotation.shape.text(),
            "bounds": annotation.bounds,
        })
    });
    Ok(listed.collect())
}

/// The app remembers these, because a book has no place for them. This only looks, so an app that never ran
/// has none (Swift: DocumentCommands+Books.swift).
fn in_book(folder: &Folder, name: &str) -> anyhow::Result<Vec<Value>> {
    let Some(data) = storage::data_folder() else { return Ok(Vec::new()) };
    let Some(store) = Store::read_only(&storage::database(&data))? else { return Ok(Vec::new()) };
    let marks = store.book_marks(&library::path_text(folder.existing(name)?))?;
    // A PDF's bookmarks are not among its annotations either.
    let listed = marks.iter().filter(|mark| mark.kind != MarkKind::Bookmark).map(|mark| {
        let mut listed = json!({
            // Counted like the chapters in links, so from one.
            "chapter": mark.chapter + 1,
            "type": mark.kind.label(),
            "text": mark.quote.trim(),
        });
        if let Some(note) = mark.note.as_deref().map(str::trim).filter(|note| !note.is_empty()) {
            listed["note"] = note.into();
        }
        listed
    });
    Ok(listed.collect())
}
