//! Asks for the password of a PDF (Swift: LockedPDFView in WorkspaceWindowComponents.swift).

use super::document::PdfDocument;
use crate::{
    browser,
    widgets::{Glyph, Icon},
};
use leptos::{ev, html, prelude::*, task::spawn_local};
use model::app::ErrorCode;

#[component]
pub fn LockedPdf(document: PdfDocument) -> impl IntoView {
    let field = NodeRef::<html::Input>::new();
    let is_checking = RwSignal::new(false);
    let answer = RwSignal::new("Enter the document password to view this PDF.".to_owned());
    Effect::new(move || {
        if let Some(field) = field.get() {
            browser::take_keyboard(field.into(), |_| {});
        }
    });
    let submit = move |event: ev::SubmitEvent| {
        event.prevent_default();
        let Some(field) = field.get_untracked() else { return };
        let password = field.value();
        if password.is_empty() || is_checking.get_untracked() {
            return;
        }
        is_checking.set(true);
        spawn_local(async move {
            let unlocked = document.unlock(&password).await;
            is_checking.try_set(false);
            if let Err(error) = unlocked {
                field.select();
                let is_wrong = error.code == ErrorCode::Locked;
                answer.try_set(if is_wrong { "Incorrect password. Try again.".into() } else { error.message });
            }
        });
    };
    view! {
        <form class="unavailable" on:submit=submit>
            <Icon glyph=Glyph::Lock />
            <h2>"Password Required"</h2>
            <p role="status">{answer}</p>
            <input type="password" autocomplete="off" placeholder="Password" aria-label="Password" node_ref=field />
            <button type="submit" disabled=is_checking>"Unlock"</button>
        </form>
    }
}
