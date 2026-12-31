//! What a pressed button does: it shows and hides other fields, or empties the form
//! (Swift: PDFFormActions.swift).

use super::{
    fill::Form,
    widget::{self, HIDDEN, Kind, Widget, number, text, values},
};
use crate::Result;
use lopdf::{Dictionary, Document, Object};
use std::collections::HashMap;

/// `Next` chains one action per field, so there are many of them.
const MAX_STEPS: usize = 1000;
/// Printed, but not on the screen.
const NOT_ON_SCREEN: i64 = 1 << 5;

enum Step {
    /// Hides the fields and groups with these names, or shows them.
    Hide { names: Vec<String>, hides: bool },
    /// Empties the fields and groups with these names, or all others.
    Reset { names: Vec<String>, all_others: bool },
}

pub fn does_something(document: &Document, button: &Widget) -> bool {
    !steps(document, button).is_empty()
}

pub fn press(document: &mut Document, form: &Form<'_>, button: &Widget) -> Result<()> {
    let steps = steps(document, button);
    let mut hidden = HashMap::new();
    for step in &steps {
        match step {
            // The last step has the last word.
            Step::Hide { names, hides } => hidden.extend(names.iter().map(|name| (name.as_str(), *hides))),
            Step::Reset { names, all_others } => reset(document, form, names, *all_others)?,
        }
    }
    for field in &form.fields {
        let Some(hides) = groups(&field.name).find_map(|name| hidden.get(name).copied()) else { continue };
        if field.is_shown(document) == hides {
            let entry = document.get_dictionary_mut(field.id)?;
            let flags = entry.get(b"F").and_then(Object::as_i64).unwrap_or_default();
            entry.set("F", if hides { flags | HIDDEN & !NOT_ON_SCREEN } else { flags & !HIDDEN });
        }
    }
    Ok(())
}

/// The name itself, then the groups it is in: "Holidays" also means "Holidays.June".
fn groups(name: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(name), |name| name.rsplit_once('.').map(|(group, _)| group))
}

fn reset(document: &mut Document, form: &Form<'_>, names: &[String], all_others: bool) -> Result<()> {
    let mut done: Vec<&str> = Vec::new();
    for field in &form.fields {
        let is_named = groups(&field.name).any(|name| names.iter().any(|known| known == name));
        if is_named == all_others || done.contains(&field.name.as_str()) {
            continue;
        }
        done.push(&field.name);
        let first = field.entry(document, b"DV").cloned();
        match field.kind {
            Kind::Text { .. } | Kind::Choice { .. } => {
                let first = values(document, first.as_ref());
                form.write(document, &field.name, &first.iter().map(String::as_str).collect::<Vec<_>>())?;
            }
            Kind::Check | Kind::Radio { .. } => {
                let state = first.as_ref().and_then(|state| state.as_name().ok()).filter(|state| *state != b"Off");
                form.tick(document, &field.name, state)?;
            }
            Kind::Button => {}
        }
    }
    Ok(())
}

/// What a click does, first to last.
fn steps(document: &Document, button: &Widget) -> Vec<Step> {
    let mut steps = Vec::new();
    let first = button.dict(document).and_then(|dict| dict.get_deref(b"A", document));
    let mut waiting: Vec<&Dictionary> = first.and_then(Object::as_dict).into_iter().collect();
    // A chain that leads back to its start would never end.
    for _ in 0..MAX_STEPS {
        let Some(action) = waiting.pop() else { break };
        steps.extend(step(document, action));
        match action.get_deref(b"Next", document) {
            Ok(Object::Dictionary(next)) => waiting.push(next),
            Ok(Object::Array(all)) => {
                let all = all.iter().rev().filter_map(|next| document.dereference(next).ok()?.1.as_dict().ok());
                waiting.extend(all);
            }
            _ => {}
        }
    }
    steps
}

fn step(document: &Document, action: &Dictionary) -> Option<Step> {
    let names = |key: &[u8]| match action.get(key) {
        Ok(Object::Array(all)) => all.iter().filter_map(|one| target(document, one)).collect(),
        Ok(one) => match document.dereference(one) {
            Ok((_, Object::Array(all))) => all.iter().filter_map(|one| target(document, one)).collect(),
            _ => target(document, one).into_iter().collect(),
        },
        Err(_) => Vec::new(),
    };
    match action.get_deref(b"S", document).ok()?.as_name().ok()? {
        b"Hide" => {
            let hides = action.get_deref(b"H", document).and_then(Object::as_bool).unwrap_or(true);
            Some(Step::Hide { names: names(b"T"), hides })
        }
        b"ResetForm" => {
            let is_except = number(document, action, b"Flags") & 1 != 0;
            Some(Step::Reset { names: names(b"Fields"), all_others: is_except || !action.has(b"Fields") })
        }
        _ => None,
    }
}

/// An action names a field, or points at it. Its full name does the same job.
fn target(document: &Document, object: &Object) -> Option<String> {
    let name = match object.as_reference() {
        Ok(id) if document.get_dictionary(id).is_ok() => widget::full_name(document, id),
        _ => text(document.dereference(object).ok()?.1)?,
    };
    Some(name).filter(|name| !name.is_empty())
}
