use super::{Glyph, Icon, PopupAt, named};
use leptos::prelude::*;

/// A button that shows only an icon. Its label appears as a tooltip and is read aloud.
#[component]
pub fn IconButton(
    #[prop(into)] glyph: Signal<Glyph>,
    #[prop(into)] label: Signal<String>,
    #[prop(into, optional)] active: Signal<bool>,
    #[prop(into, optional)] disabled: Signal<bool>,
    /// The menu that it opens. The tooltip would lie on top of that.
    #[prop(optional)]
    menu: Option<PopupAt>,
    /// Shows the name in large letters, as buttons in the bars of the window do. Dialogs would cover that.
    #[prop(optional)]
    in_bar: bool,
    /// Its shortcut, in a bar.
    #[prop(into, optional)]
    keys: Signal<Option<String>>,
    /// More about it, in a bar.
    #[prop(into, optional)]
    detail: Signal<Option<String>>,
    #[prop(into)] press: Callback<web_sys::MouseEvent>,
) -> impl IntoView {
    let tooltip = move || (!in_bar && menu.is_none_or(|menu| menu.get().is_none())).then(|| label.get());
    view! {
        <button
            type="button"
            class="icon-button"
            class:active=active
            title=tooltip
            aria-label=label
            aria-pressed=move || active.get().then_some("true")
            disabled=disabled
            on:click=move |event| press.run(event)
            {..named(move || in_bar.then(|| label.get()), move || keys.get(), move || detail.get())}
        >
            <Icon glyph />
        </button>
    }
}
