//! The form on a page: fields to type into, menus, boxes and buttons (Swift: PDFPageOverlayView.swift, "drawFormFields",
//! and what PDFKit does on macOS).
//!
//! What is in a field is a part of the picture of the page. Only while something else is entered does the window show
//! it by itself, in the way in which the server is going to draw it.

use crate::pdf::{text_box::position, viewer::Viewer};
use leptos::{ev, prelude::*, wasm_bindgen::JsCast};
use model::pdf::{AnnotationShape, FieldKind, FieldOption, FieldValue, FormField, Rgba};

/// How high a line of text is, compared with its letters.
const LINE: f64 = 1.15;
/// The usual size of letters in long texts, in points.
const USUAL: f64 = 12.0;

/// All that a field needs while it is on the page.
#[derive(Clone, Copy)]
struct Field {
    viewer: Viewer,
    scale: Memo<f64>,
    id: StoredValue<String>,
    /// With what was entered last.
    now: Memo<FormField>,
    /// The picture of the page does not show it, or shows something else.
    is_live: Memo<bool>,
    has_focus: RwSignal<bool>,
}

#[component]
pub fn FormFields(index: usize, viewer: Viewer, scale: Memo<f64>) -> impl IntoView {
    let document = viewer.document;
    let fields = Memo::new(move |_| document.fields(index));
    // Notes and text boxes of the reader lie on top of the form, and can be taken away again.
    let covers = Memo::new(move |_| {
        document.annotations.with(|all| {
            let here = all.iter().filter(|annotation| annotation.page == index);
            here.filter(|annotation| is_solid(&annotation.shape)).map(|a| a.bounds).collect::<Vec<_>>()
        })
    });
    let field = move |first: FormField| {
        let id = first.id.clone();
        let known = Memo::new(move |before: Option<&FormField>| {
            let now = fields.with(|fields| fields.iter().find(|field| field.id == first.id).cloned());
            // The view disappears a moment after its field.
            now.or_else(|| before.cloned()).unwrap_or_else(|| first.clone())
        });
        let entered = Memo::new(move |_| known.with(|field| document.entered(field)));
        let has_focus = RwSignal::new(false);
        let is_live = Memo::new(move |_| has_focus.get() || entered.with(|(field, is_new)| *is_new || !field.is_drawn));
        let now = Memo::new(move |_| entered.with(|(field, _)| field.clone()));
        let field = Field { viewer, scale, id: StoredValue::new(id), now, is_live, has_focus };
        let is_covered = move || {
            let center = now.with(|field| field.bounds.center());
            covers.with(|covers| covers.iter().any(|cover| cover.contains(center)))
        };
        view! {
            <div
                class="form-field"
                class:shaded=move || now.with(FormField::is_for_filling_in)
                class:covered=is_covered
                class:live=move || is_live.get()
                title=move || now.with(|field| field.label.clone())
                style=move || position(now.with(|field| field.bounds), scale.get())
            >
                {control(field)}
            </div>
        }
    };
    view! {
        <div class="form" class:passive=move || viewer.tool.with(Option::is_some)>
            <For each=move || fields.get() key=|field| field.id.clone() let(first)>{field(first)}</For>
        </div>
    }
}

const fn is_solid(shape: &AnnotationShape) -> bool {
    matches!(shape, AnnotationShape::TextBox { .. } | AnnotationShape::Picture { .. } | AnnotationShape::Note { .. })
}

fn control(field: Field) -> AnyView {
    match field.now.with_untracked(|field| field.kind.clone()) {
        FieldKind::Text { is_long: true, .. } => view! { <Paragraphs field /> }.into_any(),
        FieldKind::Text { is_secret, .. } => view! { <Line field is_secret options=Vec::new() /> }.into_any(),
        FieldKind::Choice { options, can_type: true, .. } => {
            view! { <Line field is_secret=false options /> }.into_any()
        }
        FieldKind::Choice { options, is_menu, is_multiple, .. } => {
            view! { <Options field options is_menu is_multiple /> }.into_any()
        }
        FieldKind::Check { .. } => view! { <Tick field role="checkbox" /> }.into_any(),
        FieldKind::Radio { .. } => view! { <Tick field role="radio" /> }.into_any(),
        FieldKind::Button => {
            let label = field.label();
            view! { <button type="button" aria-label=label on:click=move |_| field.enter(FieldValue::Pressed)></button> }
                .into_any()
        }
    }
}

impl Field {
    fn label(self) -> String {
        self.now.with_untracked(|field| field.label.clone())
    }

    fn enter(self, value: FieldValue) {
        // A button works with what was written until now.
        self.viewer.document.finish_typing();
        self.id.with_value(|id| self.viewer.document.fill(id, value));
    }

    fn written(self) -> String {
        self.now.with(|field| match &field.kind {
            FieldKind::Text { value, .. } => value.clone(),
            FieldKind::Choice { options, chosen, .. } => {
                let chosen = chosen.first().cloned().unwrap_or_default();
                let option = options.iter().find(|option| option.value == chosen);
                option.map_or(chosen, |option| option.label.clone())
            }
            _ => String::new(),
        })
    }

    fn type_in(self, text: String) {
        let value = self.now.with_untracked(|field| match &field.kind {
            FieldKind::Choice { options, .. } => {
                let option = options.iter().find(|option| option.label == text);
                FieldValue::Chosen(vec![option.map_or(text.clone(), |option| option.value.clone())])
            }
            _ => FieldValue::Text(text.clone()),
        });
        self.id.with_value(|id| self.viewer.document.type_in(id, value));
    }

    /// The letters, as the server draws them.
    fn css(self) -> String {
        let is_live = self.is_live.get();
        let (viewer, scale) = (self.viewer, self.scale.get());
        self.now.with(|field| {
            let FormField { style, bounds, kind, .. } = field;
            let is_long =
                matches!(kind, FieldKind::Text { is_long: true, .. } | FieldKind::Choice { is_menu: false, .. });
            let size = match style.size {
                size if size > 0.0 => size,
                _ if is_long => USUAL,
                _ => fitting(&self.written(), bounds.width - 4.0, bounds.height),
            };
            let paper = if is_live { viewer.shown(Rgba::WHITE) } else { "transparent".into() };
            let ink = if is_live { viewer.shown(style.color) } else { "transparent".into() };
            let cells = match kind {
                // Letters of the same width, each in the middle of its cell.
                FieldKind::Text { has_cells: true, max_length: Some(cells), .. } => {
                    let (cell, letter) = (bounds.width / *cells as f64, size * 0.6);
                    let gap = (cell - letter).max(0.0) * scale;
                    format!("font-family: monospace; letter-spacing: {gap:.3}px; padding: 0 0 0 {:.3}px;", gap / 2.0)
                }
                _ => format!("padding: 0 {:.3}px;", 2.0 * scale),
            };
            format!(
                "{} font-size: {:.3}px; text-align: {}; background: {paper}; color: {ink}; caret-color: {}; {cells}",
                viewer.app.fonts.css(&style.font),
                size * scale,
                style.align.css(),
                viewer.shown(style.color),
            )
        })
    }

    fn focus(self, has_focus: bool) {
        self.has_focus.try_set(has_focus);
        if !has_focus {
            self.viewer.document.finish_typing();
        }
    }
}

/// As large as the field allows, like the server's rule. Letters are about half as wide as high.
fn fitting(text: &str, width: f64, height: f64) -> f64 {
    let by_height = (height - 2.0) / LINE;
    let letters = text.chars().count() as f64;
    by_height.min(width / (letters * 0.5).max(1.0)).max(4.0)
}

/// Escape and Enter end the writing. The document's own keys have no meaning here.
fn end_with(event: &ev::KeyboardEvent, ends: bool) {
    if event.is_composing() || !ends {
        return;
    }
    event.prevent_default();
    event.stop_propagation();
    if let Some(field) = crate::browser::closest(event.target(), "input, textarea") {
        let _ = field.unchecked_into::<web_sys::HtmlElement>().blur();
    }
}

#[component]
fn Line(field: Field, is_secret: bool, options: Vec<FieldOption>) -> impl IntoView {
    let most = field.now.with_untracked(|field| match field.kind {
        FieldKind::Text { max_length, .. } => max_length,
        _ => None,
    });
    let list = (!options.is_empty()).then(|| field.id.with_value(|id| format!("options-{id}")));
    view! {
        <input
            type=if is_secret { "password" } else { "text" }
            autocomplete="off"
            aria-label=field.label()
            maxlength=most.map(|most| most.to_string())
            list=list.clone()
            style=move || field.css()
            prop:value=move || field.written()
            on:input=move |event| field.type_in(event_target_value(&event))
            on:focus=move |_| field.focus(true)
            on:blur=move |_| field.focus(false)
            on:keydown=move |event| end_with(&event, matches!(event.key().as_str(), "Enter" | "Escape"))
        />
        {list.map(|id| view! {
            <datalist id=id>
                {options.into_iter().map(|option| view! { <option value=option.label></option> }).collect_view()}
            </datalist>
        })}
    }
}

#[component]
fn Paragraphs(field: Field) -> impl IntoView {
    view! {
        <textarea
            aria-label=field.label()
            style=move || field.css()
            prop:value=move || field.written()
            on:input=move |event| field.type_in(event_target_value(&event))
            on:focus=move |_| field.focus(true)
            on:blur=move |_| field.focus(false)
            on:keydown=move |event| end_with(&event, event.key() == "Escape")
        ></textarea>
    }
}

/// A menu, or a list that shows all of its options.
#[component]
fn Options(field: Field, options: Vec<FieldOption>, is_menu: bool, is_multiple: bool) -> impl IntoView {
    let is_chosen = move |value: &str| {
        field.now.with(|field| match &field.kind {
            FieldKind::Choice { chosen, .. } => chosen.iter().any(|chosen| chosen == value),
            _ => false,
        })
    };
    let choose = move |event: ev::Event| {
        let list = event_target::<web_sys::HtmlSelectElement>(&event);
        let chosen = list.selected_options();
        let values = (0..chosen.length()).filter_map(|index| chosen.item(index)?.get_attribute("value"));
        field.enter(FieldValue::Chosen(values.collect()));
    };
    let has_nothing = move || {
        field.now.with(
            |field| matches!(&field.kind, FieldKind::Choice { chosen, .. } if chosen.iter().all(String::is_empty)),
        )
    };
    let rows = (!is_menu).then_some("2");
    view! {
        <select
            aria-label=field.label()
            multiple=is_multiple
            size=rows
            style=move || field.css()
            on:change=choose
            on:focus=move |_| field.focus(!is_menu)
            on:blur=move |_| field.focus(false)
        >
            // A menu would show its first option otherwise, as if somebody had chosen it.
            {is_menu.then(|| view! { <option value="" selected=has_nothing></option> })}
            {options
                .into_iter()
                .filter(|option| !(is_menu && option.value.is_empty()))
                .map(|option| {
                    let value = option.value.clone();
                    view! { <option value=option.value prop:selected=move || is_chosen(&value)>{option.label}</option> }
                })
                .collect_view()}
        </select>
    }
}

/// A box to tick, or one of several round buttons.
#[component]
fn Tick(field: Field, role: &'static str) -> impl IntoView {
    let state = Memo::new(move |_| {
        field.now.with(|field| match field.kind {
            FieldKind::Check { is_on } => (is_on, true),
            FieldKind::Radio { is_on, can_be_off } => (is_on, can_be_off),
            _ => (false, false),
        })
    });
    let press = move |_| {
        let (is_on, can_be_off) = state.get_untracked();
        if !is_on || can_be_off {
            field.enter(FieldValue::On(!is_on));
        }
    };
    view! {
        <button
            type="button"
            role=role
            aria-label=field.label()
            aria-checked=move || state.get().0.to_string()
            on:click=press
        ></button>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_fit_into_their_field() {
        assert!((fitting("", 200.0, 25.0) - 20.0).abs() < 0.01, "as high as the field");
        assert!((fitting("twenty letters, about", 100.0, 25.0) - 9.52).abs() < 0.01, "or as wide");
        assert_eq!(fitting(&"long ".repeat(100), 100.0, 25.0), 4.0);
    }
}
