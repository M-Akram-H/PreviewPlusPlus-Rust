//! Fields of forms, as the interface knows them.

use super::{Rect, Rgba, TextAlign};
use serde::{Deserialize, Serialize};

/// A field that a reader can use. All others are only a part of the picture of the page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormField {
    pub id: String,
    pub page: usize,
    pub bounds: Rect,
    /// What the form says about it, or its name.
    pub label: String,
    pub style: FieldStyle,
    /// Whether the picture of the page shows what is in it.
    pub is_drawn: bool,
    pub kind: FieldKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text {
        value: String,
        is_long: bool,
        /// Shows dots instead of letters.
        is_secret: bool,
        max_length: Option<usize>,
        /// Every letter has a cell of its own.
        has_cells: bool,
    },
    Choice {
        options: Vec<FieldOption>,
        chosen: Vec<String>,
        /// Shows only what was chosen, instead of all options.
        is_menu: bool,
        /// Something else than the options can be written.
        can_type: bool,
        is_multiple: bool,
    },
    Check {
        is_on: bool,
    },
    /// Only one of those with the same name can be on.
    Radio {
        is_on: bool,
        can_be_off: bool,
    },
    /// Does something when it is pressed.
    Button,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldOption {
    /// What the file keeps.
    pub value: String,
    /// What the reader sees.
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldStyle {
    pub font: String,
    /// 0 stands for whatever fits.
    pub size: f64,
    pub color: Rgba,
    pub align: TextAlign,
}

/// What a reader enters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldValue {
    Text(String),
    Chosen(Vec<String>),
    On(bool),
    Pressed,
}

impl FormField {
    /// Buttons show by themselves what they are. All others are shaded, to show where a form can be filled in.
    pub const fn is_for_filling_in(&self) -> bool {
        !matches!(self.kind, FieldKind::Button)
    }

    /// The same field with something new in it.
    pub fn with(&self, value: &FieldValue) -> Self {
        let mut field = self.clone();
        match (&mut field.kind, value) {
            (FieldKind::Text { value, .. }, FieldValue::Text(new)) => value.clone_from(new),
            (FieldKind::Choice { chosen, .. }, FieldValue::Chosen(new)) => chosen.clone_from(new),
            (FieldKind::Check { is_on } | FieldKind::Radio { is_on, .. }, FieldValue::On(new)) => *is_on = *new,
            _ => {}
        }
        field
    }
}
