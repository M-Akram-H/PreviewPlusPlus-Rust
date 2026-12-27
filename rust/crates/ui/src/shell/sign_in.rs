//! The sign-in page of the browser version.
//!
//! A sign-in can run out while somebody works. So the page lies in front of the window, which stays as it is behind it,
//! with everything that is not saved yet. What the server has refused is sent again afterwards.

use crate::{api, browser};
use leptos::{ev, html, prelude::*, task::spawn_local};
use model::app::APP_NAME;

#[component]
pub fn SignIn() -> impl IntoView {
    view! {
        <Show when=api::needs_password>
            <SignInPage />
        </Show>
    }
}

#[component]
fn SignInPage() -> impl IntoView {
    let page = NodeRef::<html::Dialog>::new();
    let field = NodeRef::<html::Input>::new();
    let problem = RwSignal::new(String::new());
    let is_checking = RwSignal::new(false);
    // Nothing behind it can be reached with the mouse or the keyboard, which only the browser can promise.
    let show = move || {
        if let Some(page) = page.get_untracked() {
            let _ = page.show_modal();
        }
        if let Some(field) = field.get_untracked() {
            let _ = field.focus();
        }
    };
    let before = StoredValue::new_local(browser::focused_element());
    Effect::new(move || {
        page.track();
        browser::before_it_shows(show);
    });
    on_cleanup(move || {
        if let Some(element) = before.try_get_value().flatten() {
            // It can only have the keyboard back once the page is gone.
            browser::before_it_shows(move || drop(element.focus()));
        }
        // What was refused as well, but nobody has heard of.
        browser::fetch_missing_pictures();
    });
    let submit = move |event: ev::SubmitEvent| {
        event.prevent_default();
        let password = field.get_untracked().map(|field| field.value()).unwrap_or_default();
        is_checking.set(true);
        spawn_local(async move {
            let result = api::login(&password).await;
            is_checking.try_set(false);
            if let Err(error) = result {
                problem.try_set(error.message);
            }
        });
    };
    view! {
        <dialog
            class="sign-in"
            aria-label="Sign in"
            tabindex="-1"
            node_ref=page
            // The shortcuts of the app would change what is behind it.
            on:keydown=|event| event.stop_propagation()
            on:cancel=|event: ev::Event| event.prevent_default()
            on:close=move |_| show()
        >
            <form on:submit=submit>
                <img src="/icon.png" alt="" width="72" height="72" />
                <h1>{APP_NAME}</h1>
                <label>
                    "Password"
                    <input type="password" name="password" autocomplete="current-password" required node_ref=field />
                </label>
                <button type="submit" class="primary" disabled=is_checking>"Sign in"</button>
                <p class="problem" role="alert">{problem}</p>
            </form>
        </dialog>
    }
}
