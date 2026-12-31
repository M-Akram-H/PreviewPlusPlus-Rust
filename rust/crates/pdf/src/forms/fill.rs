//! Writes what was entered into the file: the value for programs, and a drawing of it for people.

use super::{
    buttons,
    drawing::{self, Written},
    look::{Look, first_row},
    read::{id_of, longest, options},
    widget::{self, Kind, Widget},
};
use crate::{PdfError, Result, annotations::numbers, space::PageSpace};
use lopdf::{Dictionary, Document, Object, dictionary, text_string};
use model::pdf::FieldValue;

/// The state in which a box that has none yet is ticked.
const TICKED: &str = "Yes";

pub fn fill(document: &mut Document, spaces: &[PageSpace], id: &str, value: &FieldValue) -> Result<()> {
    let form = Form { fields: widget::all(document), spaces };
    let field = form.fields.iter().find(|field| id_of(field) == id).cloned().ok_or(PdfError::NoSuchField)?;
    if field.is_read_only && field.kind != Kind::Button {
        return Err(PdfError::NoSuchField);
    }
    match value {
        FieldValue::Text(text) => form.write(document, &field.name, &[text.as_str()])?,
        FieldValue::Chosen(chosen) => {
            form.write(document, &field.name, &chosen.iter().map(String::as_str).collect::<Vec<_>>())?;
        }
        FieldValue::On(is_on) => {
            form.make_tickable(document, &field)?;
            let state = field.ticked_state(document).filter(|_| *is_on);
            form.tick(document, &field.name, state.as_deref())?;
        }
        FieldValue::Pressed => buttons::press(document, &form, &field)?,
    }
    // Some forms have a second copy of everything for Adobe's own programs, which would not have the new value.
    if let Ok(id) = document.catalog()?.get(b"AcroForm").and_then(Object::as_reference) {
        document.get_dictionary_mut(id)?.remove(b"XFA");
    } else if let Ok(form) = document.catalog_mut()?.get_mut(b"AcroForm").and_then(Object::as_dict_mut) {
        form.remove(b"XFA");
    }
    Ok(())
}

pub struct Form<'a> {
    pub fields: Vec<Widget>,
    spaces: &'a [PageSpace],
}

impl Form<'_> {
    /// Fields with the same name always have the same value.
    fn named(&self, name: &str) -> impl Iterator<Item = &Widget> {
        self.fields.iter().filter(move |field| field.name == name)
    }

    /// Gives all fields with this name a text or choices.
    pub fn write(&self, document: &mut Document, name: &str, values: &[&str]) -> Result<()> {
        let fields = self.named(name).filter(|field| matches!(field.kind, Kind::Text { .. } | Kind::Choice { .. }));
        for field in fields.cloned().collect::<Vec<_>>() {
            self.write_one(document, &field, values)?;
        }
        Ok(())
    }

    fn write_one(&self, document: &mut Document, field: &Widget, values: &[&str]) -> Result<()> {
        let options = options(document, field);
        let entry = document.get_dictionary_mut(field.field)?;
        // The same words with their own colours and sizes, which the reader cannot see in here.
        entry.remove(b"RV");
        entry.remove(b"I");
        entry.set(
            "V",
            match values {
                [] => Object::string_literal(""),
                [one] => text_string(one),
                many => Object::Array(many.iter().map(|value| text_string(value)).collect()),
            },
        );
        let is_chosen = |value: &str| values.contains(&value);
        let numbers = options.iter().enumerate().filter(|(_, option)| is_chosen(&option.value));
        let numbers: Vec<Object> = numbers.map(|(index, _)| (index as i64).into()).collect();
        if matches!(field.kind, Kind::Choice { is_menu: false, .. }) && !numbers.is_empty() {
            entry.set("I", numbers);
        }
        if field.id != field.field {
            document.get_dictionary_mut(field.id)?.remove(b"V");
        }

        let value = values.first().copied().unwrap_or_default();
        let label = options.iter().find(|option| option.value == value).map_or(value, |option| option.label.as_str());
        let stars = "•".repeat(value.chars().count());
        let first = first_row(document, field).min(options.len().saturating_sub(1));
        let rows: Vec<_> =
            options.iter().skip(first).map(|option| (option.label.clone(), is_chosen(&option.value))).collect();
        let written = match field.kind {
            Kind::Text { is_secret: true, .. } => Written::Line(&stars),
            Kind::Text { is_long: true, .. } => Written::Paragraphs(value),
            Kind::Text { has_cells: true, .. } => match longest(document, field) {
                Some(cells) => Written::Cells(value, cells),
                None => Written::Line(value),
            },
            Kind::Choice { is_menu: false, .. } => Written::Rows(&rows),
            _ => Written::Line(label),
        };
        let Some((space, bounds)) = self.place(document, field) else { return Ok(()) };
        let look = Look::of(document, field);
        let drawing = drawing::text(document, space, bounds, &look, &written);
        let drawing = document.add_object(drawing);
        document.get_dictionary_mut(field.id)?.set("AP", dictionary! { "N" => drawing });
        Ok(())
    }

    /// Ticks the boxes that have this state, and takes the tick from all others with that name.
    pub fn tick(&self, document: &mut Document, name: &str, state: Option<&[u8]>) -> Result<()> {
        let boxes = self.named(name).filter(|field| matches!(field.kind, Kind::Check | Kind::Radio { .. }));
        for field in boxes {
            let is_on = state.is_some() && field.ticked_state(document).as_deref() == state;
            let value = Object::Name(state.unwrap_or(b"Off").to_vec());
            document.get_dictionary_mut(field.field)?.set("V", value);
            let own = Object::Name(state.filter(|_| is_on).unwrap_or(b"Off").to_vec());
            let entry = document.get_dictionary_mut(field.id)?;
            entry.set("AS", own);
            if field.id != field.field {
                entry.remove(b"V");
            }
        }
        Ok(())
    }

    /// Some programs leave the drawing of the tick to others.
    fn make_tickable(&self, document: &mut Document, chosen: &Widget) -> Result<()> {
        let bare = self.named(&chosen.name).enumerate().filter(|(_, field)| field.ticked_state(document).is_none());
        for (index, field) in bare.map(|(index, field)| (index, field.clone())).collect::<Vec<_>>() {
            let Some((space, bounds)) = self.place(document, &field) else { continue };
            let look = Look::of(document, &field);
            let is_round = matches!(field.kind, Kind::Radio { .. });
            let [on, off] = [true, false].map(|is_on| drawing::tick(space, bounds, &look, is_round, is_on));
            let mut states = Dictionary::new();
            // Of round buttons only one can be on, so each needs a state of its own.
            states.set(if is_round { index.to_string() } else { TICKED.to_owned() }, document.add_object(on));
            states.set("Off", document.add_object(off));
            document.get_dictionary_mut(field.id)?.set("AP", dictionary! { "N" => states });
        }
        Ok(())
    }

    fn place(&self, document: &Document, field: &Widget) -> Option<(&PageSpace, model::pdf::Rect)> {
        let space = self.spaces.get(field.page)?;
        Some((space, space.rect_to_page(numbers(document, field.dict(document).ok()?, b"Rect")?)))
    }
}
