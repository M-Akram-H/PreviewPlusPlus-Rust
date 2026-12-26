//! The bar at the right, as beside every document. The canvas has nothing that could scroll by itself.

use super::view::View;
use crate::widgets::{Extent, ScrollBar};
use leptos::prelude::*;

#[component]
pub fn Scrollbar(view: View) -> impl IntoView {
    let shell = view.shell;
    let history = Memo::new(move |_| {
        shell.changes.track();
        shell.read(|screen| if screen.is_alternate() { (0, screen.rows()) } else { (screen.history(), screen.rows()) })
    });
    let extent = move || {
        let (history, rows) = history.get();
        let above = shell.above.get().min(history);
        Extent { all: (history + rows) as f64, shown: rows as f64, start: (history - above) as f64 }
    };
    let go = move |start: f64| {
        let history = history.get_untracked().0;
        shell.above.set(history.saturating_sub(start.round() as usize));
    };
    let length = Signal::derive(move || view.size.get().1);
    view! { <ScrollBar extent=Signal::derive(extent) length go=Callback::new(go) /> }
}
