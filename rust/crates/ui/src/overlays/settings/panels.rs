//! "Panels": the islands at both sides (Swift: PanelsSettingsTab in SettingsView.swift).

use super::{
    apply::ApplyDefaults,
    form::{Pick, Section, Toggle},
};
use crate::state::use_app;
use leptos::prelude::*;
use model::{session::SidebarPanel, settings::Listed};

type Kind = (&'static str, fn(&mut Listed) -> &mut bool);

const LISTED: [Kind; 7] = [
    ("Bookmarks", |listed| &mut listed.bookmarks),
    ("Highlights and Text Markup", |listed| &mut listed.highlights),
    ("Sticky Notes", |listed| &mut listed.notes),
    ("Text Boxes", |listed| &mut listed.text_boxes),
    ("Document Links", |listed| &mut listed.links),
    ("External Hyperlinks", |listed| &mut listed.hyperlinks),
    ("Other Annotations", |listed| &mut listed.other),
];

#[component]
pub fn Panels() -> impl IntoView {
    let app = use_app();
    let spaces = move || {
        app.settings.with(|settings| {
            let visible = SidebarPanel::ALL.into_iter().filter(|space| settings.views.is_visible(*space));
            visible.map(|space| (space, space.label())).collect::<Vec<_>>()
        })
    };
    view! {
        <Section title="Default Pane Visibility">
            <Toggle label="Show Left Pane by Default" get=|s| s.views.show_left set=|s, on| s.views.show_left = on />
            <Toggle label="Show Right Tools Inspector by Default" get=|s| s.views.show_right set=|s, on| s.views.show_right = on />
        </Section>
        <Section title="Left Pane">
            {SidebarPanel::ALL.map(|space| view! {
                <Toggle
                    label=space.label()
                    get=move |settings| settings.views.is_visible(space)
                    set=move |settings, is_on| settings.views.set_visible(space, is_on)
                />
            }).collect_view()}
        </Section>
        {move || (!spaces().is_empty()).then(|| view! {
            <Section title="Default Left Pane Space">
                <Pick label="Workspaces" options=spaces() get=|s| s.views.space set=|s, space| s.views.space = space />
                <Pick label="Solo Windows" options=spaces() get=|s| s.views.solo_space set=|s, space| s.views.solo_space = space />
            </Section>
        })}
        <Section title="Left Pane Contents">
            {LISTED.map(|(label, part)| view! {
                <Toggle
                    label
                    get=move |settings| *part(&mut settings.views.listed.clone())
                    set=move |settings, is_on| *part(&mut settings.views.listed) = is_on
                />
            }).collect_view()}
        </Section>
        <ApplyDefaults apply=move || app.apply_panel_defaults() />
    }
}
