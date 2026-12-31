//! Text boxes that only go to another place keep the drawing they have, whoever made it.

use super::{read, write::Entry};
use crate::{
    PageImage, PdfError, PdfFile, RenderOptions, Result, create, render,
    space::{PageSpace, reals},
};
use lopdf::{Dictionary, Document, Object, dictionary, text_string};
use model::pdf::AnnotationShape;
use std::sync::Arc;

/// The entry for the new place. `None` if anything else changes too, so that the box has to be drawn again.
pub fn to(
    document: &Document,
    spaces: &[PageSpace],
    old_page: usize,
    old: &Object,
    entry: Entry<'_>,
) -> Option<Dictionary> {
    let AnnotationShape::TextBox { rect, .. } = entry.shape else { return None };
    let (from, to) = (spaces.get(old_page)?, spaces.get(entry.page)?);
    let old = document.dereference(old).ok()?.1.as_dict().ok()?;
    let is_drawn = super::visible::drawing(document, old).is_some();
    // On a page that is turned another way, the words would lie on their side.
    if !is_drawn || from.turn() != to.turn() || !read::text_box(document, old, from)?.is_moved_box(entry.shape) {
        return None;
    }
    let mut dict = old.clone();
    dict.set("Rect", reals(to.rect_to_user(rect.within(to.size().width, to.size().height))));
    dict.set("P", document.page_iter().nth(entry.page)?);
    // Without a name of its own it was known by its place, and that is another one now.
    dict.set("NM", text_string(entry.id));
    Some(dict)
}

/// Draws an annotation on a page of its own, as large as it is and without paper.
pub fn render(mut document: Document, turn: f64, entry: Object, options: RenderOptions) -> Result<PageImage> {
    let annotation = document.dereference(&entry)?.1.as_dict()?;
    let area = annotation.get_deref(b"Rect", &document).map_err(|_| PdfError::NoSuchAnnotation)?.clone();
    let page = document.add_object(dictionary! {
        "Type" => "Page",
        "MediaBox" => area,
        "Rotate" => turn as i64,
        "Resources" => dictionary! {},
        "Annots" => vec![entry],
    });
    document.trailer = Dictionary::new();
    document.encryption_state = None;
    let file = PdfFile::open(Arc::new(create::finish(document, vec![page])?))?;
    Ok(render::without_paper(file.page(0)?, options))
}
