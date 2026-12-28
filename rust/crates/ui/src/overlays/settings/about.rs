//! "About" (Swift: AboutPreviewSectionView in SettingsView.swift)

use leptos::prelude::*;
use model::app::APP_NAME;

#[component]
pub fn About() -> impl IntoView {
    view! {
        <div class="about">
            <img src="/icon.png" alt="" width="92" height="92" />
            <strong>{APP_NAME}</strong>
            <span class="about-version">{format!("v{}", env!("CARGO_PKG_VERSION"))}</span>
            <p>"Built by Vaasu Changotra"</p>
            // Written out here, not fetched, so that it works offline.
            <div class="about-credits">
                "and Contributors:"
                <ul>
                    <li>
                        <Website address="https://github.com/wushugene" name="Eugene Moy" />
                        ": translation, pods, and intense bug hunting"
                    </li>
                    <li>
                        <Website address="https://github.com/M-Akram-H" name="M-Akram-HL" />
                        ": maintaining the "
                        <Website address="https://github.com/M-Akram-H/PreviewPlusPlus-Rust" name="Windows and Linux version" />
                    </li>
                </ul>
            </div>
            <div class="about-links">
                <Website address="https://cptchangotra.github.io" name="cptchangotra.github.io" />
                <Website address="https://github.com/CptChangotra/PreviewPlusPlus" name="github.com/CptChangotra/PreviewPlusPlus" />
            </div>
        </div>
    }
}

/// Opens in the browser, never in the app.
#[component]
fn Website(address: &'static str, name: &'static str) -> impl IntoView {
    view! { <a href=address target="_blank" rel="noopener noreferrer" title=address>{name}</a> }
}
