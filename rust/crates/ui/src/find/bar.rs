use super::{Find, FindOptionsControls, flip_option};
use crate::{
    browser::{self, Debounce},
    commands::Command,
    state::use_app,
    widgets::{Glyph, Icon, IconButton},
};
use leptos::{ev, html, prelude::*};

/// What a document does that can be changed (Swift: replaceRow in WorkspaceWindowView+Find.swift).
#[derive(Clone, Copy)]
pub struct Replacing {
    /// Whether it can be changed right now.
    pub is_possible: Signal<bool>,
    /// Replaces the match that is shown, or all of them if asked to.
    pub replace: Callback<bool>,
}

/// `step` shows the next match (`1`) or the one before (`-1`). A document may have its own idea of
/// what `enter` does, and of what is left to do when the bar closes.
#[component]
pub fn FindBar(
    find: Find,
    #[prop(into)] step: Callback<isize>,
    /// What the bar says while the document is looked through.
    #[prop(default = "Scanning…")]
    busy: &'static str,
    #[prop(optional, into)] enter: Option<Callback<()>>,
    #[prop(optional, into)] leave: Option<Callback<()>>,
    #[prop(optional)] replacing: Option<Replacing>,
) -> impl IntoView {
    let enter = enter.unwrap_or_else(|| Callback::new(move |()| step.run(1)));
    let leave = leave.unwrap_or_else(|| Callback::new(move |()| find.close()));
    view! {
        <Show when=move || find.is_open.get()>
            <OpenBar find busy step enter leave replacing />
        </Show>
    }
}

#[component]
fn OpenBar(
    find: Find,
    busy: &'static str,
    step: Callback<isize>,
    enter: Callback<()>,
    leave: Callback<()>,
    replacing: Option<Replacing>,
) -> impl IntoView {
    let field = NodeRef::<html::Input>::new();
    let pause = Debounce::new(180);
    Effect::new(move || {
        if let Some(field) = field.get()
            && find.takes_keys.get_value()
        {
            browser::take_keyboard(field.clone().into(), move |_| field.select());
        }
    });
    let count = move || match (find.query.with(|query| query.trim().is_empty()), find.total.get()) {
        _ if find.problem.with(Option::is_some) => "Invalid".to_owned(),
        (true, _) => String::new(),
        (_, None) => busy.to_owned(),
        (_, Some(0)) => "0 matches".to_owned(),
        (_, Some(total)) => format!("{} / {total}", find.current.get() + 1),
    };
    let on_key = move |event: ev::KeyboardEvent| {
        match event.key().to_lowercase().as_str() {
            "enter" if event.shift_key() => step.run(-1),
            "enter" => enter.run(()),
            "escape" => leave.run(()),
            _ if flip_option(find.options, &event) => {}
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
    };
    let on_input = move |event| {
        let query = event_target_value(&event);
        pause.run(move || find.query.set(query));
    };
    let cannot_step = Signal::derive(move || find.total.get().unwrap_or(0) == 0);
    let can_replace = Memo::new(move |_| replacing.is_some_and(|replacing| replacing.is_possible.get()));
    view! {
        <div class="floating-bar find-bar" role="search">
          <div class="find-row" on:keydown=on_key>
            <Show when=move || can_replace.get() fallback=|| view! { <Icon glyph=Glyph::Search /> }>
                <ReplaceSwitch find />
            </Show>
            <input
                type="text"
                aria-label="Find in Document"
                placeholder="Find in Document…"
                autocomplete="off"
                spellcheck="false"
                node_ref=field
                prop:value=find.query
                on:input=on_input
            />
            <FindOptionsControls options=find.options />
            <span class="find-count" aria-live="polite" title=move || find.problem.get()>{count}</span>
            <IconButton glyph=Glyph::ChevronUp label="Previous (Shift+Enter)" disabled=cannot_step press=move |_| step.run(-1) />
            <IconButton glyph=Glyph::ChevronDown label="Next (Enter)" disabled=cannot_step press=move |_| step.run(1) />
            <IconButton glyph=Glyph::Close label="Close (Esc)" press=move |_| leave.run(()) />
          </div>
            {replacing.map(|Replacing { replace, .. }| view! {
                <Show when=move || can_replace.get() && find.is_replacing.get()>
                    <ReplaceRow find replace is_disabled=cannot_step leave />
                </Show>
            })}
        </div>
    }
}

/// Stands where the magnifier is in other documents.
#[component]
fn ReplaceSwitch(find: Find) -> impl IntoView {
    let app = use_app();
    let glyph = Signal::derive(move || if find.is_replacing.get() { Glyph::ChevronDown } else { Glyph::ChevronRight });
    let label = Signal::derive(move || {
        let keys = Command::FindAndReplace.shown_shortcut(app).unwrap_or_default();
        if find.is_replacing.get() { "Hide Replace".to_owned() } else { format!("Show Replace ({keys})") }
    });
    view! { <IconButton glyph label press=move |_| find.is_replacing.update(|is_shown| *is_shown ^= true) /> }
}

#[component]
fn ReplaceRow(find: Find, replace: Callback<bool>, is_disabled: Signal<bool>, leave: Callback<()>) -> impl IntoView {
    let on_key = move |event: ev::KeyboardEvent| {
        match event.key().as_str() {
            // The field keeps the keyboard, so that Enter goes from match to match.
            "Enter" if !is_disabled.get_untracked() => replace.run(false),
            "Enter" => {}
            "Escape" => leave.run(()),
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
    };
    view! {
        <div class="find-row replace-row">
            <input
                type="text"
                aria-label="Replace With"
                placeholder="Replace with…"
                autocomplete="off"
                spellcheck="false"
                prop:value=find.replacement
                on:input=move |event| find.replacement.set(event_target_value(&event))
                on:keydown=on_key
            />
            <button
                type="button"
                title="Replace this match and go to the next (Enter)"
                disabled=is_disabled
                on:click=move |_| replace.run(false)
            >"Replace"</button>
            <button type="button" disabled=is_disabled on:click=move |_| replace.run(true)>"Replace All"</button>
        </div>
    }
}
