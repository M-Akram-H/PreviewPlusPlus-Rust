//! Prints text and JSON files as they are shown, and rich text with its look: black on white and as wide as the paper
//! (Swift: PlainTextPrinting.swift).

use super::{dom::make, printer};
use crate::notes::{Editor, rich_html};
use leptos::prelude::*;
use model::file::file_name;

pub fn print_text(editor: Editor) {
    let document = editor.document;
    let title = file_name(&document.path.get_untracked()).to_owned();
    let content = if editor.is_rich() {
        let content = make("div", "print-rich");
        let runs = document.rich.runs.get_untracked();
        let html = document.text.with_untracked(|text| untrack(|| rich_html(text, &runs, false, document.app.fonts)));
        content.set_inner_html(&html);
        content
    } else {
        let content = make("pre", "print-text");
        content.set_text_content(Some(&document.text.get_untracked()));
        content
    };
    printer::print_flowing(content.into(), &title);
}
