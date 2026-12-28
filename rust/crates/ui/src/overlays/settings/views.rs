//! "Views": what documents look like (Swift: ViewsSettingsTab in SettingsView.swift).

use super::{
    apply::ApplyDefaults,
    form::{Caption, Pick, Section, Switch, Toggle},
    text_boxes::TextBoxDefaults,
};
use crate::state::use_app;
use leptos::prelude::*;
use model::{
    session::{MarkdownMode, PdfLayout},
    settings::{DocumentAppearance, OpenZoom, Theme},
};

#[component]
pub fn Views() -> impl IntoView {
    let app = use_app();
    let zooms = OpenZoom::ALL.map(|zoom| (zoom, zoom.label()));
    let looks = DocumentAppearance::ALL.map(|look| (look, look.label()));
    let shows_text_boxes = RwSignal::new(false);
    // In a browser this is only about the graph. The rest is up to the browser.
    let graphics_card = if app.capabilities.with_untracked(|capabilities| capabilities.native_dialogs) {
        "Draws faster and saves power. Without a graphics card the app works as well. Switch this off if the window flickers or stays empty, then start the app again."
    } else {
        "Draws the graph faster. Without a graphics card it works as well."
    };
    view! {
        <Section title="Default Document Views">
            <Pick
                label="Markdown View Mode"
                options=MarkdownMode::ALL.map(|mode| (mode, mode.label()))
                get=|s| s.views.markdown_mode
                set=|s, mode| s.views.markdown_mode = mode
            />
            <Pick
                label="PDF Page Layout"
                options=PdfLayout::ALL.map(|layout| (layout, layout.label()))
                get=|s| s.views.pdf_layout
                set=|s, layout| s.views.pdf_layout = layout
            />
            <Toggle
                label="Show PDF Page Thumbnails Rail by Default"
                get=|s| s.views.show_thumbnails
                set=|s, on| s.views.show_thumbnails = on
            />
        </Section>
        <Section title="Appearance">
            <Switch label="App" options=Theme::ALL.map(|theme| (theme, theme.label())) get=|s| s.theme set=|s, theme| s.theme = theme />
            <Switch label="PDF pages" options=looks get=|s| s.views.pdf_pages set=|s, look| s.views.pdf_pages = look />
            <Switch
                label="Markdown"
                options=looks
                get=|s| s.views.markdown_appearance
                set=|s, look| s.views.markdown_appearance = look
            />
            <Switch
                label="Text, RTF, JSON and code"
                options=looks
                get=|s| s.views.text_appearance
                set=|s, look| s.views.text_appearance = look
            />
            <Switch label="Images" options=looks get=|s| s.views.image_appearance set=|s, look| s.views.image_appearance = look />
            <Switch label="EPUB books" options=looks get=|s| s.book_appearance() set=|s, look| s.set_book_appearance(look) />
            <Caption text="Documents set to System look like the app. A PDF tab or book whose look you changed keeps it. For images this is the space around the picture." />
        </Section>
        <Section title="Default PDF Open Zoom">
            <Pick label="Portrait" options=zooms get=|s| s.views.portrait_zoom set=|s, zoom| s.views.portrait_zoom = zoom />
            <Pick label="Landscape" options=zooms get=|s| s.views.landscape_zoom set=|s, zoom| s.views.landscape_zoom = zoom />
            <Caption text="Original Size estimates the page’s physical size on this display." />
        </Section>
        <Section title="Annotations">
            <div class="form-row">
                <button type="button" on:click=move |_| shows_text_boxes.set(true)>"Text Box Defaults…"</button>
            </div>
        </Section>
        <Show when=move || shows_text_boxes.get()>
            <TextBoxDefaults close=move |()| shows_text_boxes.set(false) />
        </Show>
        <Section title="Graphics">
            <Toggle label="Use the Graphics Card" get=|s| s.graphics_card set=|s, on| s.graphics_card = on />
            <Caption text=graphics_card />
        </Section>
        <ApplyDefaults apply=move || app.apply_view_defaults() />
    }
}
