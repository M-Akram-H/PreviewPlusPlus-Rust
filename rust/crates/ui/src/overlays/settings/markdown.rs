//! "Markdown"

use super::form::{Caption, Pick, Section, Slide, Toggle, Words};
use crate::state::use_app;
use leptos::prelude::*;
use model::{
    session::ContentWidth,
    settings::{AttachmentFolder, DAILY_FORMAT, LineNumbers, LinkFormat, NoteFont, NoteSettings},
};

#[component]
pub fn Markdown() -> impl IntoView {
    view! {
        <EditorSettings />
        <AttachmentSettings />
        <DailySettings />
        <Section title="Rendering & Privacy">
            <Pick
                label="Content width"
                options=[(ContentWidth::Readable, "Readable"), (ContentWidth::FullWidth, "Full width")]
                get=|s| s.notes.content_width
                set=|s, width| s.notes.content_width = width
            />
            <Toggle label="Render HTML in Markdown" get=|s| s.notes.render_html set=|s, on| s.notes.render_html = on />
            <Toggle label="Live preview in edit mode" get=|s| s.notes.live_preview set=|s, on| s.notes.live_preview = on />
            <Toggle
                label="Load remote content (images & media)"
                hint="Takes effect the next time the app starts."
                get=|s| s.notes.remote_images
                set=|s, on| s.notes.remote_images = on
            />
            <Caption text="Remote images and media are disabled by default to prevent tracking pixels in notes." />
        </Section>
        <Section title="Formulas">
            <Toggle label="Mark mistakes in formulas" get=|s| s.notes.check_formulas set=|s, on| s.notes.check_formulas = on />
            <Toggle label="Show the symbol library" get=|s| s.notes.formula_library set=|s, on| s.notes.show_formula_library(on) />
        </Section>
        <Section title="Diagrams">
            <Toggle label="Mark mistakes in diagrams" get=|s| s.notes.check_diagrams set=|s, on| s.notes.check_diagrams = on />
            <Toggle label="Show the diagram library" get=|s| s.notes.diagram_library set=|s, on| s.notes.show_diagram_library(on) />
        </Section>
    }
}

#[component]
fn EditorSettings() -> impl IntoView {
    view! {
        <Section title="Editor">
            <Pick label="Body font" options=NoteFont::ALL.map(|font| (font, font.label())) get=|s| s.notes.font set=|s, font| s.notes.font = font />
            <Slide
                label=|size| format!("Size ({size}) pt")
                range=(NoteSettings::SIZES.0.into(), NoteSettings::SIZES.1.into())
                get=|s| s.notes.size.into()
                set=|s, size| s.notes.size = size as u8
            />
            <Slide
                label=|width| format!("Readable width ({width}) pt")
                range=NoteSettings::WIDTHS
                step=10
                get=|s| s.notes.readable_width
                set=|s, width| s.notes.readable_width = width
            />
            <Toggle label="Strict line breaks" get=|s| s.notes.strict_breaks set=|s, on| s.notes.strict_breaks = on />
            <Toggle label="Check spelling while typing" get=|s| s.notes.check_spelling set=|s, on| s.notes.check_spelling = on />
            <Pick
                label="Line numbers"
                hint="Hybrid shows the current line's number and counts the other lines from it."
                options=LineNumbers::ALL.map(|numbers| (numbers, numbers.label()))
                get=|s| s.notes.line_numbers
                set=|s, numbers| s.notes.line_numbers = numbers
            />
            <Toggle
                label="Vim motions"
                hint="For notes, text and JSON files. The same keys scroll PDFs, books and images, and move between panes. Ctrl+K lists every key."
                get=|s| s.notes.vim
                set=|s, on| s.notes.vim = on
            />
            <Toggle label="Show inline title" get=|s| s.notes.show_title set=|s, on| s.notes.show_title = on />
            <Toggle label="Show breadcrumb" get=|s| s.notes.show_breadcrumb set=|s, on| s.notes.show_breadcrumb = on />
            <Toggle label="Show status bar" get=|s| s.notes.show_status set=|s, on| s.notes.show_status = on />
        </Section>
    }
}

/// The note of a day, and notes to make others from.
#[component]
fn DailySettings() -> impl IntoView {
    view! {
        <Section title="Daily Notes & Templates">
            <Words
                label="Daily note name"
                hint="YYYY, MM and DD stand for the date. A slash makes a folder, as in YYYY/MM/YYYY-MM-DD."
                placeholder=DAILY_FORMAT
                get=|s| s.notes.daily_format.clone()
                set=|s, format| s.notes.daily_format = format
            />
            <Words
                label="Daily notes folder"
                placeholder="Workspace folder"
                get=|s| s.notes.daily_folder.clone()
                set=|s, folder| s.notes.daily_folder = folder
            />
            <Words
                label="Templates folder"
                placeholder="Templates"
                get=|s| s.notes.templates_folder.clone()
                set=|s, folder| s.notes.templates_folder = folder
            />
            <Words
                label="Daily note template"
                hint="The name of a note in the templates folder. {{title}}, {{date}} and {{time}} are filled in."
                placeholder="None"
                get=|s| s.notes.daily_template.clone()
                set=|s, name| s.notes.daily_template = name
            />
        </Section>
    }
}

/// Where files go that are pasted or dropped into a note.
#[component]
fn AttachmentSettings() -> impl IntoView {
    let app = use_app();
    let is_custom = move || app.settings.with(|s| s.notes.attachment_folder == AttachmentFolder::Custom);
    view! {
        <Section title="Pasted Images">
            <Pick
                label="Image paste folder"
                options=AttachmentFolder::PASTED.map(|folder| (folder, folder.label()))
                get=|s| s.notes.paste_folder
                set=|s, folder| s.notes.paste_folder = folder
            />
        </Section>
        <Section title="Workspace Attachments">
            <Pick
                label="Attachment folder"
                options=AttachmentFolder::ATTACHMENTS.map(|folder| (folder, folder.label()))
                get=|s| s.notes.attachment_folder
                set=|s, folder| s.notes.attachment_folder = folder
            />
            <Show when=is_custom>
                <Words label="Folder name" get=|s| s.notes.custom_folder.clone() set=|s, name| s.notes.custom_folder = name />
            </Show>
            <Pick
                label="Link format"
                options=LinkFormat::ALL.map(|format| (format, format.label()))
                get=|s| s.notes.link_format
                set=|s, format| s.notes.link_format = format
            />
        </Section>
    }
}
