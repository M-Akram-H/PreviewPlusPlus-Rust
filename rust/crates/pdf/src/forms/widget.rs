//! A field as it is on a page. Several of them can stand for the same value.

use crate::annotations;
use lopdf::{Dictionary, Document, Object, ObjectId, decode_text_string};
use std::collections::HashSet;

/// How deep groups of fields may nest before it is taken for a loop.
const MAX_DEPTH: usize = 32;

/// Flags of an annotation that nobody is meant to see.
pub const HIDDEN: i64 = 1 << 1 | 1 << 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text { is_long: bool, is_secret: bool, has_cells: bool },
    Choice { is_menu: bool, can_type: bool, is_multiple: bool },
    Check,
    Radio { can_be_off: bool },
    Button,
}

#[derive(Clone, Debug)]
pub struct Widget {
    pub id: ObjectId,
    /// Where the value is. It is the same object unless the field is on several pages.
    pub field: ObjectId,
    pub page: usize,
    /// With the names of all groups it is in.
    pub name: String,
    pub kind: Kind,
    pub is_read_only: bool,
}

impl Widget {
    pub fn dict<'a>(&self, document: &'a Document) -> lopdf::Result<&'a Dictionary> {
        document.get_dictionary(self.id)
    }

    /// An entry of this field. A group can have it for all fields in it.
    pub fn entry<'a>(&self, document: &'a Document, key: &[u8]) -> Option<&'a Object> {
        inherited(document, self.id, key)
    }

    pub fn is_shown(&self, document: &Document) -> bool {
        self.dict(document).is_ok_and(|dict| number(document, dict, b"F") & HIDDEN == 0)
    }

    /// The name of the state in which this box is ticked.
    pub fn ticked_state(&self, document: &Document) -> Option<Vec<u8>> {
        let looks = self.dict(document).ok()?.get_deref(b"AP", document).ok()?.as_dict().ok()?;
        let states = looks.get_deref(b"N", document).ok()?.as_dict().ok()?;
        states.iter().map(|(name, _)| name.clone()).find(|name| name != b"Off")
    }

    pub fn is_ticked(&self, document: &Document) -> bool {
        let state = self.dict(document).ok().and_then(|dict| dict.get_deref(b"AS", document).ok()?.as_name().ok());
        let value = || self.entry(document, b"V")?.as_name().ok();
        state.or_else(value).is_some_and(|state| state != b"Off")
    }
}

/// All fields, in the order in which they lie on the pages. The last one is on top.
pub fn all(document: &Document) -> Vec<Widget> {
    let pages = document.page_iter().enumerate();
    let on_page = |(page, id)| {
        let entries = annotations::entries(document, id).into_iter();
        entries.filter_map(move |entry| widget(document, page, entry.as_reference().ok()?))
    };
    pages.flat_map(on_page).collect()
}

fn widget(document: &Document, page: usize, id: ObjectId) -> Option<Widget> {
    let dict = document.get_dictionary(id).ok()?;
    if dict.get_deref(b"Subtype", document).and_then(Object::as_name).ok()? != b"Widget" {
        return None;
    }
    let flags = inherited(document, id, b"Ff").and_then(|flags| flags.as_i64().ok()).unwrap_or_default();
    let has = |bit: u32| flags & 1 << (bit - 1) != 0;
    let kind = match inherited(document, id, b"FT")?.as_name().ok()? {
        b"Tx" => Kind::Text { is_long: has(13), is_secret: has(14), has_cells: has(25) },
        b"Ch" => Kind::Choice { is_menu: has(18), can_type: has(18) && has(19), is_multiple: has(22) },
        b"Btn" if has(17) => Kind::Button,
        b"Btn" if has(16) => Kind::Radio { can_be_off: !has(15) },
        b"Btn" => Kind::Check,
        // Signatures are not made in here.
        _ => return None,
    };
    let field = lineage(document, id).into_iter().find(|id| part_of_name(document, *id).is_some()).unwrap_or(id);
    Some(Widget { id, field, page, name: full_name(document, id), kind, is_read_only: has(1) })
}

/// The object itself and all groups it is in, from the inside out.
fn lineage(document: &Document, id: ObjectId) -> Vec<ObjectId> {
    let mut found = vec![id];
    let mut seen = HashSet::from([id]);
    while found.len() < MAX_DEPTH {
        let dict = found.last().and_then(|id| document.get_dictionary(*id).ok());
        let Some(parent) = dict.and_then(|dict| dict.get(b"Parent").ok()?.as_reference().ok()) else { break };
        if !seen.insert(parent) {
            break;
        }
        found.push(parent);
    }
    found
}

pub fn inherited<'a>(document: &'a Document, id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    let get = |id| document.get_dictionary(id).ok()?.get_deref(key, document).ok();
    lineage(document, id).into_iter().find_map(get)
}

fn part_of_name(document: &Document, id: ObjectId) -> Option<String> {
    text(document.get_dictionary(id).ok()?.get_deref(b"T", document).ok()?)
}

pub fn full_name(document: &Document, id: ObjectId) -> String {
    let mut parts: Vec<_> = lineage(document, id).into_iter().filter_map(|id| part_of_name(document, id)).collect();
    parts.reverse();
    parts.join(".")
}

/// Long texts can be in a stream of their own.
pub fn text(object: &Object) -> Option<String> {
    let text = match object {
        Object::String(..) => decode_text_string(object).ok()?,
        Object::Stream(stream) => {
            let words = stream.get_plain_content().ok()?;
            decode_text_string(&Object::String(words, lopdf::StringFormat::Literal)).ok()?
        }
        Object::Name(name) => String::from_utf8_lossy(name).into_owned(),
        _ => return None,
    };
    Some(text.replace("\r\n", "\n").replace('\r', "\n"))
}

pub fn number(document: &Document, dict: &Dictionary, key: &[u8]) -> i64 {
    dict.get_deref(key, document).and_then(Object::as_i64).unwrap_or_default()
}

/// The value of a field: a text, or the choices that were made.
pub fn values(document: &Document, value: Option<&Object>) -> Vec<String> {
    match value {
        Some(Object::Array(all)) => all.iter().filter_map(|one| text(document.dereference(one).ok()?.1)).collect(),
        Some(one) => text(one).into_iter().collect(),
        None => Vec::new(),
    }
}
