//! The panel with all diagrams and building blocks.

use crate::{
    notes::editor::Editor,
    widgets::{Glyph, IconButton},
};
use leptos::{ev, html, prelude::*, task::spawn_local};
use mermaid::{
    Kind, diagram_at,
    library::{Item, groups, search},
    read,
};
use wasm_bindgen::prelude::*;

const MAX_FOUND: usize = 40;

#[wasm_bindgen(module = "/js/typeset.js")]
extern "C" {
    /// Draws the Mermaid in the `data-mermaid` of all elements below `root`.
    #[wasm_bindgen(js_name = drawSmallDiagrams)]
    async fn draw_small_diagrams(root: &web_sys::HtmlElement, is_dark: bool);
}

#[component]
pub fn DiagramLibrary(editor: Editor) -> impl IntoView {
    let app = editor.document.app;
    let query = RwSignal::new(String::new());
    let panel = NodeRef::<html::Section>::new();
    // What the cursor is in. Its building blocks are the ones that are needed.
    let kind = Memo::new(move |_| {
        let cursor = editor.document.cursor.get()?;
        editor.document.text.with(|text| kind_at(text, cursor.min(text.len())))
    });
    let chosen = RwSignal::new(0_usize);
    Effect::new(move || chosen.set(kind.get().and_then(group_of).unwrap_or(0)));
    Effect::new(move || {
        chosen.track();
        query.track();
        let is_dark = editor.document.is_dark.get();
        // The buttons are on the page by then, but were not seen yet.
        request_animation_frame(move || {
            if let Some(panel) = panel.try_get_untracked().flatten() {
                spawn_local(async move { draw_small_diagrams(&panel, is_dark).await });
            }
        });
    });
    let insert_first = move |event: ev::KeyboardEvent| match event.key().as_str() {
        "Enter" => {
            if let Some(item) = search(&query.get_untracked(), kind.get_untracked()).first() {
                editor.insert_diagram(item, None);
            }
        }
        "Escape" => editor.focus(),
        _ => {}
    };
    view! {
        <section class="library diagrams" aria-label="Diagrams" node_ref=panel>
            <div class="library-head">
                <div class="library-tabs" role="tablist">
                    {groups().iter().enumerate().map(|(index, group)| {
                        let is_chosen = move || chosen.get() == index && query.with(|query| query.trim().is_empty());
                        view! {
                            <button
                                type="button"
                                role="tab"
                                class="library-tab"
                                class:active=is_chosen
                                aria-selected=move || is_chosen().to_string()
                                on:mousedown=|event| event.prevent_default()
                                on:click=move |_| { query.set(String::new()); chosen.set(index) }
                            >{group.name}</button>
                        }
                    }).collect_view()}
                </div>
                <input
                    type="search"
                    class="library-search"
                    placeholder="Search, such as “decision” or “plan”"
                    aria-label="Search diagrams"
                    prop:value=query
                    on:input=move |event| query.set(event_target_value(&event))
                    on:keydown=insert_first
                />
                <IconButton glyph=Glyph::Close label="Close" press=move |_| {
                    app.change_settings(|settings| settings.notes.diagram_library = false);
                    editor.focus();
                } />
            </div>
            <div class="library-body" on:mousedown=|event| event.prevent_default()>
                {move || {
                    let query = query.get();
                    if query.trim().is_empty() {
                        view! { <Sections editor index=chosen.get() /> }.into_any()
                    } else {
                        view! { <Found editor query kind=kind.get() /> }.into_any()
                    }
                }}
            </div>
        </section>
    }
}

pub fn kind_at(text: &str, cursor: usize) -> Option<Kind> {
    let diagram = diagram_at(text, cursor)?;
    read(&text[diagram.content]).kind
}

/// The tab with the building blocks for a kind of diagram.
fn group_of(kind: Kind) -> Option<usize> {
    let has_parts = |item: &Item| item.kind() == kind && !item.is_whole();
    groups().iter().position(|group| group.sections.iter().flat_map(|section| &section.items).any(has_parts))
}

#[component]
fn Sections(editor: Editor, index: usize) -> impl IntoView {
    let sections = groups()[index].sections.iter();
    sections
        .map(|section| {
            view! {
                <h3 class="library-title">{section.title}</h3>
                <div class="library-items">
                    {section.items.iter().map(|item| view! { <ItemButton editor item /> }).collect_view()}
                </div>
            }
        })
        .collect_view()
}

#[component]
fn Found(editor: Editor, query: String, kind: Option<Kind>) -> impl IntoView {
    let found = search(&query, kind);
    if found.is_empty() {
        let words = "Nothing found. Try another word, such as “arrow” or “chart”.";
        return view! { <p class="library-empty">{words}</p> }.into_any();
    }
    view! {
        <div class="library-items">
            {found.into_iter().take(MAX_FOUND).map(|item| view! { <ItemButton editor item /> }).collect_view()}
        </div>
    }
    .into_any()
}

#[component]
fn ItemButton(editor: Editor, item: &'static Item) -> impl IntoView {
    view! {
        <button
            type="button"
            class="library-item"
            title=item.example()
            on:click=move |_| editor.insert_diagram(item, None)
        >
            <span class="diagram-picture" data-mermaid=item.example()></span>
            <span class="library-name">{item.label()}</span>
        </button>
    }
}

#[cfg(test)]
mod tests {
    /// Without a place of its own, Mermaid draws at the end of the page, and the app jumps for every picture.
    #[test]
    fn mermaid_never_draws_on_the_page_itself() {
        let script = include_str!("../../../js/typeset.js");
        let calls: Vec<_> = script.lines().filter(|line| line.contains("mermaid.render(")).collect();
        assert!(!calls.is_empty());
        assert!(calls.iter().all(|call| call.contains("placeToDraw()")), "{calls:?}");
    }
}
