//! The picture of a page.

use crate::pdf::{
    sharpness::{best, pixels_per_point},
    tools::Tool,
    viewer::Viewer,
};
use leptos::{ev, prelude::*};
use model::pdf::AnnotationShape;

/// The picture has `lacking` annotations left out.
#[component]
pub fn PagePicture(index: usize, viewer: Viewer, lacking: RwSignal<Vec<String>>) -> impl IntoView {
    let document = viewer.document;
    let address = move |without: &[String]| {
        let scale = pixels_per_point(viewer.sharpness.get())?;
        document.page_address(index, scale, viewer.has_dark_pages(), without)
    };
    let absent = Memo::new(move |_| viewer.absent_here(index));
    let wanted = Memo::new(move |_| absent.with(|absent| address(absent)));
    let source = best(wanted, move |scale| document.page_address(index, scale, viewer.has_dark_pages(), &[]));
    let loaded = move |event: ev::Event| {
        let shown = event_target::<web_sys::Element>(&event).get_attribute("src");
        // Something may have changed while it was on its way.
        if shown == wanted.get_untracked() {
            lacking.set(absent.get_untracked());
            document.page_drawn(index);
        }
    };
    // Whatever is selected is likely to move soon. The picture without it is there by then.
    let ahead = StoredValue::new_local(Vec::<web_sys::HtmlImageElement>::new());
    Effect::new(move || {
        let selected = viewer.selected_annotations().into_iter();
        let movable: Vec<_> = selected.filter(|a| a.page == index && viewer.can_move(a)).collect();
        // So is the look of what another program drew.
        let mut addresses: Vec<_> =
            movable.iter().filter(|a| a.is_foreign).filter_map(|a| viewer.look_address(&a.id)).collect();
        if !movable.is_empty() {
            addresses.extend(address(&movable.into_iter().map(|a| a.id).collect::<Vec<_>>()));
        }
        ahead.set_value(
            addresses
                .iter()
                .filter_map(|address| {
                    let picture = web_sys::HtmlImageElement::new().ok()?;
                    picture.set_src(address);
                    Some(picture)
                })
                .collect(),
        );
    });
    view! {
        <img
            class="page-picture"
            alt=format!("Page {}", index + 1)
            draggable="false"
            // Drawn together with everything else, not a moment later.
            decoding="sync"
            src=source
            on:load=loaded
        />
    }
}

impl Viewer {
    /// Annotations of a page that its picture should not have, because the window draws them.
    pub fn absent_here(self, page: usize) -> Vec<String> {
        let mut absent = self.moving();
        let is_erasing = self.tool.get() == Some(Tool::Eraser);
        self.document.annotations.with(|all| {
            let here = |id: &String| all.iter().any(|annotation| annotation.page == page && annotation.id == *id);
            absent.retain(here);
            if is_erasing {
                let drawings = all.iter().filter(|a| a.page == page && matches!(a.shape, AnnotationShape::Ink { .. }));
                let others: Vec<_> = drawings.map(|a| a.id.clone()).filter(|id| !absent.contains(id)).collect();
                absent.extend(others);
            }
        });
        absent
    }
}
