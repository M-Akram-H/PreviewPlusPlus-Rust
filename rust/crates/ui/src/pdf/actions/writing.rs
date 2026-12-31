//! Writing notes and text boxes.

use crate::pdf::{
    tools::Tool,
    viewer::{Draft, Editing, Viewer},
};
use leptos::{prelude::*, task::spawn_local};
use model::pdf::{Annotation, AnnotationShape, PdfEdit, Point, Rect};

impl Viewer {
    pub fn is_writing_in_box(self) -> bool {
        self.editing.with_untracked(|editing| {
            editing.as_ref().is_some_and(|editing| matches!(editing.draft.shape, AnnotationShape::TextBox { .. }))
        })
    }

    /// Opens the text of a note or a text box. The cursor goes to `caret`, a point on the page.
    pub fn edit(self, annotation: &Annotation, caret: Option<Point>) {
        if !self.may_change() {
            return;
        }
        self.finish_editing(false);
        self.color_notice.set(None);
        if matches!(annotation.shape, AnnotationShape::TextBox { .. }) {
            self.picture.set(None);
            self.tool.set(Some(Tool::TextBox));
        }
        self.select_only(annotation.id.clone());
        let is_foreign = annotation.is_foreign;
        self.editing.set(Some(Editing { is_foreign, ..Editing::new(Draft::of(annotation), caret) }));
    }

    pub fn edit_selected(self) {
        if let Some(annotation) = untrack(|| self.selected_annotation())
            && matches!(annotation.shape, AnnotationShape::Note { .. } | AnnotationShape::TextBox { .. })
        {
            self.edit(&annotation, None);
        }
    }

    /// Puts a new text box on a page and starts writing in it.
    pub fn write_text_box(self, page: usize, rect: Rect) {
        let mut style = self.next_box_style();
        let notice =
            untrack(|| self.app.settings.with(|settings| settings.text_box.untangle(&mut style, true, chance())));
        self.color_notice.set(notice);
        self.selected.update(Vec::clear);
        let shape = AnnotationShape::TextBox { rect, text: String::new(), style };
        self.editing.set(Some(Editing::new(Draft::new(page, self.color.get_untracked(), shape), None)));
    }

    /// Changes what is being written.
    pub fn write(self, text: String) {
        self.editing.update(|editing| {
            if let Some(AnnotationShape::TextBox { text: known, .. } | AnnotationShape::Note { text: known, .. }) =
                editing.as_mut().map(|editing| &mut editing.draft.shape)
            {
                *known = text;
            }
        });
    }

    /// "Save". Every change goes to the disk at once, except for the words that are being written.
    pub fn save(self) {
        if self.editing.with_untracked(Option::is_some) {
            self.finish_editing(true);
        }
        self.document.finish_typing();
        spawn_local(async move {
            let is_done = self.document.settled().await.is_some();
            // What went wrong has been said already.
            if is_done
                && !self.app.notice.with_untracked(|notice| notice.as_ref().is_some_and(|notice| notice.is_error))
            {
                self.app.tell("Saved");
            }
        });
    }

    /// Saves what was written, unless nothing was. An emptied text box goes away.
    pub fn finish_editing(self, keeps_selection: bool) {
        let rect = untrack(|| self.edited_box()).map(|(_, rect)| rect);
        let Some(editing) = self.editing.try_update(Option::take).flatten() else { return };
        let (edit, id) = editing.outcome(rect);
        edit.into_iter().for_each(|edit| self.document.edit(edit));
        self.selected.set(id.filter(|_| keeps_selection).into_iter().collect());
        self.let_writing_go();
    }

    /// Leaves a note as it was.
    pub fn cancel_editing(self) {
        self.editing.set(None);
        self.let_writing_go();
    }
}

impl Editing {
    /// What happens to the file if the writing ends now, and the name of what is on the page then. `rect` is the box
    /// with room for all words.
    pub(super) fn outcome(self, rect: Option<Rect>) -> (Option<PdfEdit>, Option<String>) {
        let Self { session, mut draft, before, opened, needed, .. } = self;
        let is_changed = opened != draft;
        let is_empty = draft.shape.text().trim().is_empty();
        let is_box = matches!(draft.shape, AnnotationShape::TextBox { .. });
        // Words that need no more room than before leave the box as it was.
        let is_same_area = before.as_ref().is_some_and(|before| before.shape.bounds() == draft.shape.bounds());
        let had_room = is_same_area && needed.0 <= needed.1;
        if let (AnnotationShape::TextBox { rect: known, .. }, Some(rect), false) = (&mut draft.shape, rect, had_room) {
            *known = rect;
        }
        let Draft { id, page, color, shape } = draft;
        match id {
            None if is_empty => (None, None),
            None => {
                // The same name every time, so that nothing gets onto the page twice.
                let id = format!("ppp-{session}");
                (Some(PdfEdit::AddAnnotation { id: id.clone(), page, color, shape }), Some(id))
            }
            Some(id) if is_empty && is_box => (Some(PdfEdit::RemoveAnnotations { ids: vec![id] }), None),
            Some(id) => {
                let edit = PdfEdit::UpdateAnnotation { id: id.clone(), page, color, shape };
                ((!is_empty && is_changed).then_some(edit), Some(id))
            }
        }
    }
}

/// Picks one of several colours that would do.
pub fn chance() -> usize {
    uuid::Uuid::new_v4().as_u128() as usize
}
