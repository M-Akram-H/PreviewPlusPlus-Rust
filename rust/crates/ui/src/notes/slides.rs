//! Presents a note over the whole screen, one slide at a time. The server cuts it into slides.
//!
//! All of them are on the page at once, so formulas and diagrams are drawn once and turning a slide is instant.
//!
//! Swift: SlidesWindow.swift, MarkdownSlidesView.swift

use super::{editor::Editor, editor::show_copied, embeds::Embeds, links::follow, preview::typeset, view::font_class};
use crate::{
    book::theme_name,
    browser::{closest, copy_text, on_first_key, take_keyboard},
    print::load_pictures,
};
use leptos::{ev, html, prelude::*, task::spawn_local};
use model::markdown::RenderRequest;
use wasm_bindgen::JsCast;
use web_sys::{HtmlElement, HtmlMediaElement, KeyboardEvent};

/// What a click means something to, other than the next slide.
const CONTROLS: &str = "button, input, summary, video, audio, .pdf-embed, a";
/// The text of a full slide becomes smaller until it fits, in so many steps of a twentieth.
const SMALLER: u8 = 11;

/// What is on the screen.
#[derive(Clone, Copy)]
struct Show {
    editor: Editor,
    /// Nothing until the server has answered.
    slides: RwSignal<Vec<String>>,
    index: RwSignal<usize>,
    page: NodeRef<html::Div>,
}

#[component]
pub fn Slides(editor: Editor) -> impl IntoView {
    let (document, app) = (editor.document, editor.document.app);
    let show = Show { editor, slides: RwSignal::default(), index: RwSignal::new(0), page: NodeRef::new() };
    fill_screen(show);
    on_first_key(move |event| {
        if show.key(&event) {
            event.prevent_default();
            event.stop_immediate_propagation();
        }
    });
    let request =
        RenderRequest { path: document.path.get_untracked(), text: document.text.get_untracked(), is_block: false };
    spawn_local(async move {
        match document.project.slides(&request).await {
            Ok(slides) if slides.is_empty() => {
                show.end();
                app.tell("This note is empty, so there is nothing to present.".to_owned());
            }
            Ok(slides) => {
                show.slides.try_set(slides);
            }
            Err(error) => {
                show.end();
                app.report(error);
            }
        }
    });

    let embeds = Embeds::new();
    Effect::new(move || {
        let Some(page) = show.page.get() else { return };
        let is_dark = document.is_dark.get();
        let html = show.slides.with(|slides| slides.iter().map(section).collect::<String>());
        if html.is_empty() {
            return;
        }
        spawn_local(async move {
            typeset(&page, &html, is_dark).await;
            show.place();
            // Formulas, diagrams and pictures change how much fits.
            load_pictures(&page).await;
            if show.index.try_get_untracked().is_some() {
                embeds.settle(editor, &page);
                show.place();
            }
        });
    });
    Effect::new(move || {
        show.index.track();
        show.place();
    });
    let resized = window_event_listener(ev::resize, move |_| show.place());
    on_cleanup(move || resized.remove());
    // The PDF on a slide can be opened, which leads back to the window.
    let front = app.focused_pane();
    Effect::new(move || {
        if app.session.with(|session| session.focused().map(|pane| pane.id)) != front {
            show.end();
        }
    });

    let place = move || {
        let count = show.slides.with(Vec::len);
        (count > 1).then(|| format!("{} / {count}", show.index.get() + 1))
    };
    let before = StoredValue::new_local(leptos::prelude::document().active_element());
    on_cleanup(move || {
        // What had the keyboard before gets it back.
        before.try_with_value(|before| {
            if let Some(element) = before.as_ref().and_then(|element| element.dyn_ref::<HtmlElement>()) {
                let _ = element.focus();
            }
        });
    });
    Effect::new(move || {
        if let Some(page) = show.page.get() {
            take_keyboard((*page).clone(), |_| {});
        }
    });
    view! {
        <div
            class=move || format!("note slides {}", font_class(app))
            data-theme=move || theme_name(document.is_dark.get())
            role="dialog"
            aria-modal="true"
            aria-label=move || format!("Slide {} of {}", show.index.get() + 1, show.slides.with(Vec::len))
            on:click=move |event| show.clicked(&event)
        >
            <div class="note-page rendered" tabindex="-1" node_ref=show.page></div>
            <span class="slide-place">{place}</span>
        </div>
    }
}

fn section(slide: &String) -> String {
    format!("<section class=\"slide\"><div class=\"rendered\">{slide}</div></section>")
}

/// The window fills the screen while slides are shown, and then goes back to what it was.
fn fill_screen(show: Show) {
    let app = show.editor.document.app;
    if untrack(|| app.is_full_screen()) {
        return;
    }
    app.toggle_full_screen();
    // A browser takes the Escape key for itself, and only leaves full screen.
    Effect::new(move |was_full: Option<bool>| {
        let is_full = app.is_full_screen();
        if was_full == Some(true) && !is_full {
            show.end();
        }
        is_full
    });
    on_cleanup(move || {
        if untrack(|| app.is_full_screen()) {
            app.toggle_full_screen();
        }
    });
}

impl Show {
    fn end(self) {
        self.editor.document.app.close_overlay();
    }

    fn go(self, to: usize) {
        let last = self.slides.with_untracked(Vec::len).saturating_sub(1);
        self.index.set(to.min(last));
    }

    fn step(self, by: isize) {
        self.go(self.index.get_untracked().saturating_add_signed(by));
    }

    /// Whether the key means something here. Before the slide sees it, as a clicked video would keep the arrows.
    fn key(self, event: &KeyboardEvent) -> bool {
        let key = event.key();
        if event.ctrl_key() && !event.alt_key() && key.eq_ignore_ascii_case("w") {
            self.end();
            return true;
        }
        if event.ctrl_key() || event.alt_key() || event.meta_key() {
            return false;
        }
        match key.as_str() {
            "ArrowRight" | "ArrowDown" | "PageDown" | "Enter" => self.step(1),
            "ArrowLeft" | "ArrowUp" | "PageUp" | "Backspace" => self.step(-1),
            "Home" => self.go(0),
            "End" => self.go(usize::MAX),
            " " => self.step(if event.shift_key() { -1 } else { 1 }),
            "Escape" => self.end(),
            _ => return false,
        }
        true
    }

    fn clicked(self, event: &ev::MouseEvent) {
        if let Some(button) = closest(event.target(), ".copy-code") {
            let code = button.parent_element().and_then(|block| block.query_selector("code").ok().flatten());
            copy_text(&code.and_then(|code| code.text_content()).unwrap_or_default());
            return show_copied(&button);
        }
        if let Some(link) = closest(event.target(), "a[href]") {
            event.prevent_default();
            let address = link.get_attribute("href").unwrap_or_default();
            // Other documents would open behind the slides.
            if ["http:", "https:", "mailto:"].iter().any(|start| address.starts_with(start)) {
                follow(self.editor.document, &link, false);
            }
            return;
        }
        if closest(event.target(), "input").is_some() {
            return event.prevent_default();
        }
        let is_selecting = window().get_selection().ok().flatten().is_some_and(|selection| !selection.is_collapsed());
        if closest(event.target(), CONTROLS).is_none() && !is_selecting {
            self.step(1);
        }
    }

    /// Brings the slide to the screen and makes it fit.
    fn place(self) {
        let (Some(Some(page)), Some(index)) = (self.page.try_get_untracked(), self.index.try_get_untracked()) else {
            return;
        };
        for player in elements::<HtmlMediaElement>(&page, "video, audio") {
            let _ = player.pause();
        }
        for (number, slide) in elements::<HtmlElement>(&page, ".slide").into_iter().enumerate() {
            let _ = slide.class_list().toggle_with_force("shown", number == index);
            if number == index {
                fit(&slide);
            }
        }
    }
}

fn fit(slide: &HtmlElement) {
    for step in 0..=SMALLER {
        let _ = slide.style().set_property("--fit", &format!("{}", 1.0 - f64::from(step) / 20.0));
        if slide.scroll_height() <= slide.client_height() + 1 {
            break;
        }
    }
}

fn elements<E: JsCast>(root: &HtmlElement, selector: &str) -> Vec<E> {
    let Ok(found) = root.query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|index| found.get(index)?.dyn_into().ok()).collect()
}
