//! "AI"

use super::form::{Caption, Pick, Section, Toggle};
use crate::state::use_app;
use leptos::prelude::*;
use model::ask::AskSite;

#[component]
pub fn Ai() -> impl IntoView {
    let app = use_app();
    view! {
        <Section title="AI Features">
            <Toggle label="Enable AI Features" get=|s| s.ask_enabled set=|s, on| s.enable_ask(on) />
            <Show when=move || app.settings.with(|settings| settings.ask_enabled)>
                <Pick
                    label="Ask opens"
                    options=AskSite::ALL.map(|site| (site, site.label()))
                    get=|s| s.ask_site.unwrap_or_default()
                    set=|s, site| s.choose_ask_site(site)
                />
            </Show>
            <Caption text="Ask copies your document, or the chapter if it is long, together with the text you selected, and opens the site in your browser. Nothing is sent until you paste it." />
        </Section>
    }
}
