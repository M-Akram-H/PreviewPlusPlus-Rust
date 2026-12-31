//! "Outgoing Links": where the links of the open note lead.

use super::{Folding, Hint};
use crate::{
    notes::follow_target,
    state::use_app,
    widgets::{Glyph, Icon},
};
use leptos::{ev, prelude::*};
use model::{
    document::DocumentKind,
    file::{file_name, file_stem},
    markdown::RenderedLink,
    settings::NoteList,
};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Outgoing {
    /// As it is written.
    target: String,
    title: String,
    /// `None` when there is no such file yet.
    path: Option<String>,
}

/// Each place once, in the order they appear.
///
/// Swift: outgoingLinks in WorkspaceLinkIndex+Links.swift
fn outgoing(links: &[RenderedLink], own: &str) -> Vec<Outgoing> {
    let mut seen = HashSet::new();
    let to_place = |link: &RenderedLink| {
        let title = match &link.path {
            Some(path) if path == own => return None,
            Some(path) if DocumentKind::detect(path) == Some(DocumentKind::Markdown) => file_stem(path).to_owned(),
            Some(path) => file_name(path).to_owned(),
            None => link.target.split('#').next().unwrap_or_default().trim().to_owned(),
        };
        let place = link.path.clone().unwrap_or_else(|| format!("?{}", title.to_lowercase()));
        let is_new = !title.is_empty() && seen.insert(place);
        is_new.then(|| Outgoing { target: link.target.clone(), title, path: link.path.clone() })
    };
    links.iter().filter(|link| !link.is_external).filter_map(to_place).collect()
}

#[component]
pub fn OutgoingLinks() -> impl IntoView {
    let app = use_app();
    let links = Memo::new(move |_| {
        let Some(editor) = app.focused_note() else { return Vec::new() };
        let path = editor.document.path.get();
        editor.document.rendered.with(|note| outgoing(&note.links, &path))
    });
    let row = move |link: Outgoing| {
        let hint = link.path.clone().unwrap_or_else(|| format!("“{}” does not exist yet", link.title));
        let glyph = if link.path.is_some() { Glyph::ArrowUpRight } else { Glyph::Plus };
        let is_missing = link.path.is_none();
        let go = move |event: ev::MouseEvent| {
            if let Some(editor) = untrack(|| app.focused_note()) {
                follow_target(editor.document, &link.target, event.ctrl_key() || event.meta_key());
            }
        };
        view! {
            <li>
                <button type="button" class="link-row" class:missing=is_missing title=hint on:click=go>
                    <Icon glyph=glyph />
                    <span>{link.title}</span>
                </button>
            </li>
        }
    };
    view! {
        <Folding title="OUTGOING LINKS" list=NoteList::Outgoing count=Signal::derive(move || Some(links.with(Vec::len)))>
            <ul class="mentions">{move || links.get().into_iter().map(row).collect_view()}</ul>
            <Hint when=Signal::derive(move || links.with(Vec::is_empty)) text="This note does not link to anything yet." />
        </Folding>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_is_listed_once() {
        let link = |target: &str, path: Option<&str>| RenderedLink {
            target: target.into(),
            path: path.map(str::to_owned),
            ..Default::default()
        };
        let links = [
            link("Algebra", Some("x/Algebra.md")),
            link("x/Algebra.md#part", Some("x/Algebra.md")),
            link("#Here", Some("Own.md")),
            link("Later#Idea", None),
            link("later", None),
            link("slides.pdf#page=2", Some("slides.pdf")),
            RenderedLink { target: "https://example.com".into(), is_external: true, ..Default::default() },
        ];
        let found = outgoing(&links, "Own.md");
        assert_eq!(
            found.iter().map(|link| link.title.as_str()).collect::<Vec<_>>(),
            ["Algebra", "Later", "slides.pdf"]
        );
        assert_eq!((found[1].target.as_str(), &found[1].path), ("Later#Idea", &None));
    }
}
