//! What is being written on a page gets into the file when it is finished. Until then the app keeps it, in case it ends
//! before that. The next time the words are on their page, as if they had been finished.

use crate::{browser::Debounce, pdf::viewer::Viewer, state::OpenDocument};
use leptos::{prelude::*, task::spawn_local};
use model::pdf::{Annotation, PdfEdit};

impl Viewer {
    pub fn keep_writing_safe(self) {
        if self.app.is_floating() {
            return;
        }
        let pause = Debounce::saving(500);
        Effect::new(move || {
            if self.editing.with(Option::is_some) {
                pause.run(move || self.keep_writing());
            }
        });
        let is_loaded = Memo::new(move |_| self.document.info.with(Option::is_some));
        Effect::new(move || {
            if is_loaded.get() {
                spawn_local(self.bring_writing_back());
            }
        });
    }

    fn keep_writing(self) {
        let rect = untrack(|| self.edited_box()).map(|(_, rect)| rect);
        let edit = self.editing.get_untracked().and_then(|editing| editing.outcome(rect).0);
        // Taking something away is for the user to finish.
        let Some(edit @ (PdfEdit::AddAnnotation { .. } | PdfEdit::UpdateAnnotation { .. })) = edit else { return };
        let Ok(words) = serde_json::to_string(&edit) else { return };
        let (project, path) = (self.document.project, self.document.path.get_untracked());
        spawn_local(async move {
            // The words are in the window for now, so there is nothing to say.
            let _ = project.keep_words(&path, self.app.window, &words).await;
        });
    }

    /// The writing has ended. The words are kept until the file has them.
    pub(super) fn let_writing_go(self) {
        let (project, path) = (self.document.project, self.document.path.get_untracked());
        spawn_local(async move {
            self.document.settled().await;
            // The next text may have begun, which looks after itself.
            if !self.is_written_in(&path) {
                let _ = project.let_words_go(&path).await;
            }
        });
    }

    async fn bring_writing_back(self) {
        let path = self.document.path.get_untracked();
        let kept = self.document.project.kept_words(&path, self.app.window).await;
        let Ok(Some(kept)) = kept else { return };
        // They belong to a pane beside this one.
        if self.is_written_in(&path) || self.document.path.try_get_untracked().is_none() {
            return;
        }
        let edit = serde_json::from_str(&kept).ok();
        let known = self.document.annotations.get_untracked();
        if let Some((edit, page)) = edit.and_then(|edit| missing(edit, &known)).filter(|_| self.may_change()) {
            self.document.edit(edit);
            self.app.tell(format!("What you were writing on page {} is back", page + 1));
        }
        self.let_writing_go();
    }

    /// Whether somebody is writing in this file, in whichever pane.
    fn is_written_in(self, path: &str) -> bool {
        self.app.shown_documents().into_iter().any(|document| {
            let OpenDocument::Pdf(viewer) = document else { return false };
            let is_same = viewer.document.path.try_with_untracked(|other| other == path) == Some(true);
            is_same && viewer.editing.try_with_untracked(Option::is_some) == Some(true)
        })
    }
}

/// What was being written and its page, unless the file has it already or it has nowhere to go.
fn missing(edit: PdfEdit, known: &[Annotation]) -> Option<(PdfEdit, usize)> {
    let find = |id: &str| known.iter().find(|annotation| annotation.id == id);
    let page = match &edit {
        PdfEdit::AddAnnotation { id, page, .. } if find(id).is_none() => *page,
        PdfEdit::UpdateAnnotation { id, page, shape, .. } if find(id).is_some_and(|known| known.shape != *shape) => {
            *page
        }
        _ => return None,
    };
    Some((edit, page))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::viewer::{Draft, Editing};
    use model::pdf::{AnnotationShape, InkColor, Rect, TextBoxStyle};

    const BOX: Rect = Rect { x: 10.0, y: 10.0, width: 100.0, height: 20.0 };

    fn shape(text: &str) -> AnnotationShape {
        AnnotationShape::TextBox { rect: BOX, text: text.into(), style: TextBoxStyle::default() }
    }

    fn writing(id: Option<&str>, before: &str, text: &str) -> Editing {
        let draft = |text| Draft { id: id.map(str::to_owned), ..Draft::new(2, InkColor::default(), shape(text)) };
        let editing = Editing::new(draft(before), None);
        Editing { draft: draft(text), ..editing }
    }

    fn on_page(edit: &PdfEdit) -> Annotation {
        let (PdfEdit::AddAnnotation { id, page, color, shape } | PdfEdit::UpdateAnnotation { id, page, color, shape }) =
            edit.clone()
        else {
            panic!("nothing was written")
        };
        Annotation { id, page, color, shape, bounds: BOX, is_foreign: false }
    }

    #[test]
    fn a_new_text_comes_back_once() {
        let editing = writing(None, "", "halfway");
        let kept = editing.clone().outcome(None).0.unwrap();
        assert_eq!(missing(kept.clone(), &[]), Some((kept.clone(), 2)));
        let finished = editing.outcome(None).0.unwrap();
        assert_eq!(missing(kept, &[on_page(&finished)]), None, "it was finished before the end");
        assert_eq!(writing(None, "", " ").outcome(None), (None, None));
    }

    #[test]
    fn a_changed_text_comes_back_if_its_box_is_there() {
        let kept = writing(Some("a"), "old", "new").outcome(None).0.unwrap();
        let old = Annotation { shape: shape("old"), ..on_page(&kept) };
        assert_eq!(missing(kept.clone(), &[old]), Some((kept.clone(), 2)));
        assert_eq!(missing(kept.clone(), &[on_page(&kept)]), None);
        assert_eq!(missing(kept, &[]), None, "it was deleted");
        assert_eq!(writing(Some("a"), "same", "same").outcome(None), (None, Some("a".into())));
    }
}
