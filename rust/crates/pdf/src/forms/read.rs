//! What the window has to know about the fields of a form.

use super::{
    buttons,
    look::Look,
    widget::{self, Kind, Widget, text, values},
};
use crate::{annotations::numbers, space::PageSpace};
use lopdf::{Document, Object};
use model::pdf::{FieldKind, FieldOption, FieldStyle, FormField};

/// The fields that can be used. What nobody can see or change is only a part of the picture of its page, and so is a
/// button that does nothing: a click goes to whatever lies under it.
pub fn read(document: &Document, spaces: &[PageSpace]) -> Vec<FormField> {
    let fields = widget::all(document);
    fields.iter().filter_map(|field| usable(document, spaces, field)).collect()
}

fn usable(document: &Document, spaces: &[PageSpace], widget: &Widget) -> Option<FormField> {
    if widget.is_read_only && widget.kind != Kind::Button || !widget.is_shown(document) {
        return None;
    }
    let dict = widget.dict(document).ok()?;
    let bounds = spaces.get(widget.page)?.rect_to_page(numbers(document, dict, b"Rect")?);
    let value = || values(document, widget.entry(document, b"V"));
    let kind = match widget.kind {
        Kind::Text { is_long, is_secret, has_cells } => FieldKind::Text {
            value: value().into_iter().next().unwrap_or_default(),
            is_long,
            is_secret,
            max_length: longest(document, widget),
            has_cells,
        },
        Kind::Choice { is_menu, can_type, is_multiple } => {
            let options = options(document, widget);
            FieldKind::Choice { chosen: value(), options, is_menu, can_type, is_multiple }
        }
        Kind::Check => FieldKind::Check { is_on: widget.is_ticked(document) },
        Kind::Radio { can_be_off } => FieldKind::Radio { is_on: widget.is_ticked(document), can_be_off },
        Kind::Button if buttons::does_something(document, widget) => FieldKind::Button,
        Kind::Button => return None,
    };
    let look = Look::of(document, widget);
    let hint = widget.entry(document, b"TU").and_then(text).filter(|hint| !hint.trim().is_empty());
    Some(FormField {
        id: id_of(widget),
        page: widget.page,
        bounds,
        label: hint.unwrap_or_else(|| widget.name.clone()),
        style: FieldStyle { font: look.font, size: look.size, color: look.color, align: look.align },
        is_drawn: dict.get_deref(b"AP", document).is_ok(),
        kind,
    })
}

pub fn id_of(widget: &Widget) -> String {
    format!("field-{}", widget.id.0)
}

pub fn longest(document: &Document, widget: &Widget) -> Option<usize> {
    let most = widget.entry(document, b"MaxLen")?.as_i64().ok()?;
    usize::try_from(most).ok().filter(|most| *most > 0)
}

pub fn options(document: &Document, widget: &Widget) -> Vec<FieldOption> {
    let list = widget.entry(document, b"Opt").and_then(|list| list.as_array().ok()).cloned().unwrap_or_default();
    let option = |option: &Object| {
        let option = document.dereference(option).ok()?.1;
        // What is stored, and what the reader sees instead.
        let Object::Array(pair) = option else {
            let label = text(option)?;
            return Some(FieldOption { value: label.clone(), label });
        };
        let part = |at: usize| text(document.dereference(pair.get(at)?).ok()?.1);
        let value = part(0)?;
        Some(FieldOption { label: part(1).unwrap_or_else(|| value.clone()), value })
    };
    list.iter().filter_map(option).collect()
}
