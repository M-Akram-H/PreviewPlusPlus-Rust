//! Switching dark pages on and off, in a wave (Swift: InteractivePDFView+PageAppearanceWave.swift).

use super::{sharpness::pixels_per_point, viewer::Viewer};
use crate::browser::{arrived, fetched, wave};
use leptos::{prelude::*, task::spawn_local};

impl Viewer {
    /// Only for a switch that the reader asks for. The settings change the pages at once.
    pub fn switch_dark_pages(self) {
        // It is switched back before the first one was to be seen.
        if self.is_darkening.try_update_value(std::mem::take) == Some(true) {
            return;
        }
        let is_dark = !untrack(|| self.has_dark_pages());
        let change = move || self.app.update_view(self.pane, |view| view.dark_pages = Some(is_dark));
        let pages = self.container.get_untracked().filter(|_| untrack(|| self.is_at_rest()));
        let Some(pages) = pages else { return change() };
        self.is_darkening.set_value(true);
        spawn_local(async move {
            // The new pictures come first. Until then everything goes on as it was.
            let addresses = untrack(|| self.visible_pictures(is_dark));
            fetched(addresses.clone()).await;
            if self.is_darkening.try_get_value() != Some(true) {
                return;
            }
            wave(vec![pages.clone().into()], async move {
                if self.is_darkening.try_update_value(std::mem::take) == Some(true) {
                    change();
                    arrived(&pages, addresses).await;
                }
            });
        });
    }

    /// Nothing is being drawn, moved or written.
    fn is_at_rest(self) -> bool {
        self.gesture.with_value(Option::is_none) && self.moving().is_empty() && self.editing.with(Option::is_none)
    }

    fn visible_pictures(self, is_dark: bool) -> Vec<String> {
        let Some(scale) = pixels_per_point(self.sharpness.get()) else { return Vec::new() };
        let address = |page| self.document.page_address(page, scale, is_dark, &self.absent_here(page));
        self.visible().into_iter().filter_map(address).collect()
    }
}
