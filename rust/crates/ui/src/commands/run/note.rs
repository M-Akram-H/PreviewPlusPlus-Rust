use super::super::Command;
use crate::{
    notes::{Editor, Format, RichFormat, RichPanelKind},
    print,
    state::Overlay,
};
use leptos::prelude::untrack;
use model::{
    document::DocumentKind,
    session::{ContentWidth, MarkdownMode},
    settings::NoteSettings,
};

/// One press of "Zoom In", in pixels.
const TEXT_STEP: i16 = 2;

impl Command {
    pub(super) fn run_in_note(self, editor: Editor) {
        let document = editor.document;
        let (app, pane) = (document.app, document.pane);
        let resize = |by: i16| {
            app.change_settings(|settings| {
                let size = i16::from(settings.notes.size) + by;
                let (least, most) = NoteSettings::SIZES;
                settings.notes.size = size.clamp(least.into(), most.into()) as u8;
            });
        };
        match self {
            Self::Undo => editor.undo(),
            Self::Redo => editor.redo(),
            Self::Save => document.save_and_tell(),
            Self::SaveAs => document.save_as(),
            Self::Find => editor.open_find(),
            Self::FindAndReplace => editor.open_replace(),
            Self::FindNext => editor.step_match(1),
            Self::FindPrevious => editor.step_match(-1),
            Self::ZoomIn => resize(TEXT_STEP),
            Self::ZoomOut => resize(-TEXT_STEP),
            Self::ActualSize | Self::FitWidth => {
                app.change_settings(|settings| settings.notes.size = NoteSettings::default().size);
            }
            Self::ContentWidth => {
                app.update_view(pane, |view| view.content_width = ContentWidth::other(view.content_width));
            }
            // There are only two views of a note, so back and forth are the same.
            Self::ToggleReadOnly | Self::PreviousViewMode | Self::NextViewMode => {
                let other = match untrack(|| document.mode()) {
                    MarkdownMode::Edit => MarkdownMode::Read,
                    MarkdownMode::Read => MarkdownMode::Edit,
                };
                app.show_note_as(pane, other);
            }
            Self::AutoFormat => editor.auto_format(),
            Self::Bold if editor.is_rich() => editor.toggle_rich(RichFormat::Bold),
            Self::Italic if editor.is_rich() => editor.toggle_rich(RichFormat::Italic),
            Self::Underline => editor.toggle_rich(RichFormat::Underline),
            Self::ShowFonts => editor.show_rich_panel(RichPanelKind::Fonts),
            Self::TextColor => editor.show_rich_panel(RichPanelKind::Color),
            Self::Bold => editor.format(Format::Bold),
            Self::Italic => editor.format(Format::Italic),
            Self::InlineCode => editor.format(Format::InlineCode),
            Self::PutAround(signs) => editor.format(Format::Around(signs)),
            Self::CodeBlock => editor.code_block(),
            Self::Checklist => editor.checklist(),
            Self::InsertTable => editor.table(),
            Self::InsertLink => editor.link(),
            Self::MoveToNewNote => editor.move_to_new_note(),
            Self::ToggleFold => editor.toggle_fold_here(),
            Self::FoldAll => editor.fold_all(),
            Self::UnfoldAll => editor.unfold_all(),
            Self::PresentSlides => app.show_overlay(Overlay::Slides),
            Self::Print if document.kind == DocumentKind::Markdown => app.show_overlay(Overlay::Print),
            Self::Print => print::print_text(editor),
            _ => {}
        }
    }
}
