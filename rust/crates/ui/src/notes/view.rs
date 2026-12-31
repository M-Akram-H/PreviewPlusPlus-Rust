use super::{
    armed::ArmedPill,
    code::CodePill,
    diagrams::DiagramLibrary,
    document::NoteDocument,
    editor::{Editor, EditorView},
    json::JsonButtons,
    math::{Library, ProblemBar},
    position::scroll_to_line,
    preview::{Preview, go_to_heading, scroll_to},
    problems::Problems,
    rich::{LockPill, RichPanel},
    vim::ModePill,
    word_pill::WordPill,
};
use crate::{
    find::{FindBar, Replacing},
    state::{App, Jump, OpenDocument, use_app},
};
use leptos::prelude::*;
use model::{
    document::DocumentKind,
    file::file_name,
    search::Place,
    session::{ContentWidth, MarkdownMode},
    settings::NoteFont,
};
use uuid::Uuid;

#[component]
pub fn NoteView(pane: Uuid) -> impl IntoView {
    let app = use_app();
    let opened = app.session.with_untracked(|session| session.pane(pane).cloned());
    let (Some(project), Some(opened)) = (app.project(), opened) else { return ().into_any() };
    let path = Memo::new(move |known: Option<&String>| {
        app.pane(pane).map(|pane| pane.path).or(known.cloned()).unwrap_or_default()
    });
    let document = NoteDocument::open(app, project, pane, opened.kind, path);
    let editor = Editor::new(document);
    editor.keep_finding();
    editor.keep_place();
    app.register(pane, OpenDocument::Note(editor));

    let is_note = opened.kind == DocumentKind::Markdown;
    let is_code = opened.kind == DocumentKind::Code;
    let mode = Memo::new(move |_| document.mode());
    let is_reading = move || mode.get() == MarkdownMode::Read;
    let is_written = move || is_note && !is_reading();
    let is_full = move || app.pane(pane).is_some_and(|pane| pane.view.content_width == ContentWidth::FullWidth);
    follow_jumps(editor, mode);
    Effect::new(move || {
        if is_reading() {
            editor.armed.set(None);
        }
    });

    let font = Memo::new(move |_| font_class(app));

    view! {
        <div
            class=move || format!("note {}", font.get())
            class:full-width=is_full
            class:code=is_code
            class:wrapped=move || is_code && !editor.has_long_lines()
            style=("--text-size", move || app.settings.with(|settings| format!("{}px", settings.notes.size)))
            style=("--readable-width", move || app.settings.with(|settings| format!("{}px", settings.notes.readable_width)))
        >
            <FindBar
                find=editor.find
                step=move |by| editor.step_match(by)
                enter=move |()| editor.submit_find()
                leave=move |()| editor.leave_find()
                replacing=Replacing {
                    is_possible: Signal::derive(move || editor.can_replace()),
                    replace: Callback::new(move |is_all| editor.replace(is_all)),
                }
            />
            <Problems document />
            <Show when=move || is_written() && app.settings.with(|settings| settings.notes.formula_library)>
                <Library editor />
            </Show>
            <Show when=move || is_written() && app.settings.with(|settings| settings.notes.diagram_library)>
                <DiagramLibrary editor />
            </Show>
            <div class="writing" class:hidden=is_reading on:scroll=move |_| editor.scrolled()>
                <EditorView editor />
            </div>
            {is_note.then(|| view! {
                <div class="reading" class:hidden=move || !is_reading()>
                    <Preview editor />
                </div>
            })}
            <Show when=is_written>
                <ArmedPill editor />
                <ProblemBar editor />
            </Show>
            <Show when=move || is_note && !app.is_floating() && app.settings.with(|settings| settings.notes.show_status)>
                <WordPill editor />
            </Show>
            {(opened.kind == DocumentKind::Json && !app.is_floating()).then(|| view! { <JsonButtons editor /> })}
            {editor.is_rich().then(|| view! {
                <RichPanel editor />
                <LockPill document />
            })}
            {(!is_note && !is_code).then(|| view! { <ModePill editor /> })}
            {(is_code && !app.is_floating()).then(|| view! { <CodePill editor /> })}
        </div>
    }
    .into_any()
}

/// The class with the letters that were chosen in the settings.
pub(super) fn font_class(app: App) -> &'static str {
    app.settings.with(|settings| match settings.notes.font {
        NoteFont::System => "",
        NoteFont::Serif => "serif",
        NoteFont::Monospace => "monospace",
    })
}

/// Reading, there are no lines, only the section a line is in.
fn go_to_section(editor: Editor, line: usize) {
    let heading = editor.document.rendered.with_untracked(|note| {
        note.headings.iter().take_while(|heading| heading.line <= line).last().map(|heading| heading.slug.clone())
    });
    if let Some(slug) = heading {
        scroll_to(editor, &slug);
    }
}

/// To the paragraph that `[[Note#^name]]` means.
///
/// Swift: WorkspaceSessionController+MarkdownLinks.swift
fn go_to_block(editor: Editor, name: &str, is_reading: bool) {
    let document = editor.document;
    let line = document
        .text
        .with_untracked(|text| live::excerpt::find(text, name).map(|range| text[..range.start].matches('\n').count()));
    match line {
        Some(line) if is_reading => {
            editor.unfold_line(line);
            scroll_to_line(editor, line);
        }
        Some(line) => editor.go_to_line(line),
        None => {
            let name = document.path.with_untracked(|path| file_name(path).to_owned());
            document.app.tell(format!("The linked paragraph is no longer in “{name}”."));
        }
    }
}

fn follow_jumps(editor: Editor, mode: Memo<MarkdownMode>) {
    let document = editor.document;
    Effect::new(move || {
        // Headings are known once the note has been rendered.
        let is_ready = document.rendered.with(|note| !note.html.is_empty()) || document.kind != DocumentKind::Markdown;
        if !is_ready || document.replaced.get() == 0 {
            return;
        }
        let Some(jump) = document.app.take_jump(document.pane) else { return };
        if untrack(|| document.json.is_spread()) && matches!(jump, Jump::Match { .. } | Jump::Place(_)) {
            // Places are those in the file.
            document.show_json(false);
        }
        // The text and its rendering are put on the page in between.
        set_timeout(
            move || match jump {
                Jump::Heading(slug) => match slug.strip_prefix('^') {
                    Some(name) => go_to_block(editor, name, mode.get_untracked() == MarkdownMode::Read),
                    None => go_to_heading(editor, &slug),
                },
                Jump::Match { hit, .. } if mode.get_untracked() == MarkdownMode::Edit => {
                    editor.find.close();
                    let envelope = document.envelope.get_untracked();
                    editor.show(document.text.with_untracked(|text| envelope.place_in(text, hit.range)));
                }
                Jump::Match { hit, .. } => {
                    editor.find.close();
                    if let Some(Place::Line(line)) = hit.place {
                        go_to_section(editor, line);
                    }
                }
                Jump::Place(Place::Line(line)) if mode.get_untracked() == MarkdownMode::Read => {
                    go_to_section(editor, line);
                }
                Jump::Place(Place::Line(line)) => editor.go_to_line(line),
                Jump::Top(line) => scroll_to_line(editor, line),
                Jump::Place(_) | Jump::Passage(_) | Jump::Mark { .. } | Jump::Back(_) => {}
            },
            std::time::Duration::from_millis(150),
        );
    });
}
