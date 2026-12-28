//! What the settings mean for the open workspace.

use super::App;
use crate::api;
use leptos::{prelude::*, task::spawn_local};
use model::{
    document::DocumentKind,
    session::{SidebarPanel, ViewState},
    settings::Settings,
    workspace::WorkspaceKind,
};

impl App {
    pub fn change_settings(self, change: impl FnOnce(&mut Settings)) {
        self.settings.update(change);
        let settings = self.settings.get_untracked();
        spawn_local(async move {
            match api::save_settings(self.window, &settings).await {
                Ok(()) => self.settings_saved.update(|times| *times += 1),
                Err(error) => self.report(error),
            }
        });
    }

    /// Whether the pages of a PDF are dark. What was chosen for the document comes first.
    pub fn has_dark_pages(self, view: &ViewState) -> bool {
        view.dark_pages.unwrap_or_else(|| {
            let app_is_dark = self.is_dark.get();
            self.settings.with(|settings| settings.views.pdf_pages.is_dark(app_is_dark))
        })
    }

    /// The space of the left island. `None` when the settings hide all of them.
    pub fn space(self) -> Option<SidebarPanel> {
        let wanted = self.session.with(|session| session.sidebar.panel);
        self.settings.with(|settings| settings.views.visible_space(wanted))
    }

    pub fn shows_thumbnails(self) -> bool {
        self.thumbnails.get().unwrap_or_else(|| self.settings.with(|settings| settings.views.show_thumbnails))
    }

    pub fn toggle_thumbnails(self) {
        self.thumbnails.set(Some(!untrack(|| self.shows_thumbnails())));
    }

    /// Puts the islands where the settings want them.
    pub fn apply_panel_defaults(self) {
        let views = self.settings.with_untracked(|settings| settings.views.clone());
        let kind = if untrack(|| self.is_solo()) { WorkspaceKind::Solo } else { WorkspaceKind::Folder };
        self.session.update(|session| session.apply_panel_defaults(&views, kind));
    }

    /// Shows everything that is open the way the settings want documents.
    pub fn apply_view_defaults(self) {
        self.thumbnails.set(None);
        let views = self.settings.with_untracked(|settings| settings.views.clone());
        self.session.update(|session| session.apply_view_defaults(&views));
    }

    /// The light or dark that a kind of document is fixed to by the settings, see [`model::settings::ViewSettings::fixed_appearance`].
    pub fn fixed_appearance(self, kind: DocumentKind) -> Option<bool> {
        self.settings.with(|settings| settings.views.fixed_appearance(kind))
    }

    /// Whether a document of this kind is dark.
    pub fn is_document_dark(self, kind: DocumentKind) -> bool {
        self.fixed_appearance(kind).unwrap_or_else(|| self.is_dark.get())
    }
}
