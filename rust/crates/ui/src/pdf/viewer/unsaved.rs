//! What is in motion or being written, before the document gets it.

use super::Viewer;
use leptos::prelude::*;
use model::pdf::{Annotation, AnnotationShape, InkColor, Placement, Point, Rect, TEXT_BOX_INSET};
use uuid::Uuid;

/// How an annotation is about to be.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// `None` for something new.
    pub id: Option<String>,
    pub page: usize,
    pub color: InkColor,
    pub shape: AnnotationShape,
}

impl Draft {
    pub const fn new(page: usize, color: InkColor, shape: AnnotationShape) -> Self {
        Self { id: None, page, color, shape }
    }

    pub fn of(annotation: &Annotation) -> Self {
        Self {
            id: Some(annotation.id.clone()),
            page: annotation.page,
            color: annotation.color,
            shape: annotation.shape.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// An annotation is on its way to another place.
    Move,
    /// A picture is being turned, which shows its angle.
    Turn,
}

/// Text being written into a note or text box.
#[derive(Clone, PartialEq)]
pub struct Editing {
    /// Another one for every text, so that the editor knows a new one from the old.
    pub session: Uuid,
    /// With everything written so far. A text box may have to be higher than its rectangle here.
    pub draft: Draft,
    /// As it was before. `None` for something new.
    pub before: Option<Draft>,
    /// What the editor began with. Leaving it like this changes nothing.
    pub opened: Draft,
    /// Another program drew the box, with less room around its words than this one leaves.
    pub is_foreign: bool,
    /// Where on the page the cursor goes. Without it, everything is selected.
    pub caret: Option<Point>,
    /// The height that the words need: now, and when the writing began.
    pub needed: (f64, f64),
}

/// A picture whose visible part is being chosen.
#[derive(Clone, PartialEq)]
pub struct Cropping {
    pub annotation: Annotation,
    pub place: Placement,
}

impl Editing {
    pub fn new(draft: Draft, caret: Option<Point>) -> Self {
        let before = draft.id.is_some().then(|| draft.clone());
        let (opened, session) = (draft.clone(), Uuid::new_v4());
        Self { session, draft, before, opened, is_foreign: false, caret, needed: (0.0, 0.0) }
    }

    /// Makes room so that no line breaks which did not break before. `longest` is the longest one, in points.
    pub fn keep_lines(&mut self, longest: f64) {
        let before = self.before.as_ref().map(|before| before.shape.bounds());
        let (AnnotationShape::TextBox { rect, .. }, Some(before)) = (&mut self.opened.shape, before) else { return };
        // As soon as something is changed, the box belongs to whoever changes it.
        if self.is_foreign && self.draft.shape.bounds() == *rect && longest <= before.width {
            rect.width = before.width.max(longest.ceil() + 2.0 * TEXT_BOX_INSET.0);
            if let AnnotationShape::TextBox { rect: drawn, .. } = &mut self.draft.shape {
                drawn.width = rect.width;
            }
        }
    }
}

impl Viewer {
    /// Annotations that the window draws itself right now.
    pub fn moving(self) -> Vec<String> {
        let mut ids: Vec<String> =
            self.drafts.with(|drafts| drafts.iter().filter_map(|draft| draft.id.clone()).collect());
        self.editing.with(|editing| ids.extend(editing.as_ref().and_then(|editing| editing.draft.id.clone())));
        self.cropping.with(|cropping| ids.extend(cropping.as_ref().map(|cropping| cropping.annotation.id.clone())));
        ids
    }

    /// The text box being written, as large as its words need it.
    pub fn edited_box(self) -> Option<(usize, Rect)> {
        self.editing.with(|editing| {
            let editing = editing.as_ref()?;
            let AnnotationShape::TextBox { rect, .. } = editing.draft.shape else { return None };
            let (width, height) = self.document.page_size(editing.draft.page)?;
            let rect = Rect { height: rect.height.max(editing.needed.0), ..rect };
            Some((editing.draft.page, rect.within(width, height)))
        })
    }
}
