//! What a PDF takes along to another window: the exact place, and what is marked to be removed. Everything else is in the
//! file by then, and the server knows what can be undone (Swift: `commitPendingEdits` in
//! WorkspaceSessionController+TabTransfer.swift).

use super::{super::geometry::layout::Anchor, Viewer};
use leptos::prelude::*;
use model::{moving::Luggage, pdf::RedactionMark};

impl Viewer {
    /// What is being drawn or written gets into the document.
    pub fn finish(self) {
        self.finish_ink();
        self.finish_editing(false);
        self.finish_crop();
        self.document.finish_typing();
    }

    pub async fn pack(self) -> Luggage {
        self.finish();
        self.document.settled().await;
        let marks = self.marks.get_untracked();
        let steps = if marks.is_empty() { None } else { serde_json::to_string(&marks).ok() };
        Luggage { top: Some(place_of(self.anchor.get_value())), steps, ..Default::default() }
    }
}

/// 2.5 is the middle of the third page.
fn place_of(Anchor { page, fraction, .. }: Anchor) -> f64 {
    page as f64 + fraction.clamp(0.0, 0.9999)
}

/// Where the view begins, on `page` if nothing else is known, and what is marked in it.
pub(super) fn unpack(luggage: Option<Luggage>, page: usize) -> (Anchor, Vec<RedactionMark>) {
    let Luggage { top, steps, .. } = luggage.unwrap_or_default();
    let start = top.filter(|top| *top >= 0.0);
    let start = start.map(|top| Anchor { fraction: top.fract(), ..Anchor::start_of(top as usize) });
    let marks = steps.and_then(|marks| serde_json::from_str(&marks).ok());
    (start.unwrap_or(Anchor::start_of(page)), marks.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::pdf::Rect;

    #[test]
    fn a_page_stays_where_it_was() {
        let there = |anchor| unpack(Some(Luggage { top: Some(place_of(anchor)), ..Default::default() }), 9).0;
        let middle = Anchor { fraction: 0.25, ..Anchor::start_of(3) };
        assert_eq!(there(middle), middle);
        assert_eq!(there(Anchor { fraction: -0.01, ..Anchor::start_of(3) }), Anchor::start_of(3), "in the gap above");
        assert_eq!(there(Anchor { fraction: 1.01, ..Anchor::start_of(3) }).page, 3, "in the gap below");
        assert_eq!(unpack(None, 9), (Anchor::start_of(9), Vec::new()));
    }

    #[test]
    fn marked_areas_are_not_forgotten() {
        let marks = vec![RedactionMark { page: 1, rect: Rect { x: 1.0, y: 2.0, width: 3.0, height: 4.0 } }];
        let steps = serde_json::to_string(&marks).ok();
        assert_eq!(unpack(Some(Luggage { steps, ..Default::default() }), 0).1, marks);
    }
}
