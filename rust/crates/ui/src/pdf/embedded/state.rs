//! What a small viewer shows, and which part of it.

use super::fit::{allowed, fitting, is_upright};
use crate::{
    api::Project,
    browser::{before_it_shows, use_size},
    pdf::{
        geometry::{
            held::{Held, middle, staying},
            layout::{Anchor, Layout},
            selection::{SelectedPage, Selection, Texts, selected},
        },
        sharpness::{best, pixels_per_point, sharpness},
    },
    state::App,
    widgets::Stage,
};
use leptos::{html, prelude::*, task::spawn_local};
use model::{
    app::ErrorCode,
    pdf::{PageLink, PageLinkTarget, PdfInfo},
    session::{PdfLayout, Zoom},
};
use std::collections::HashSet;

/// Air above the first page. The pages of a document keep a little more on their sides.
const START: f64 = 6.0;

#[derive(Clone, Copy)]
pub struct Embedded {
    pub app: App,
    pub project: Project,
    pub path: StoredValue<String>,
    /// The page the note asks for.
    first: usize,
    pub info: RwSignal<Option<PdfInfo>>,
    pub problem: RwSignal<Option<String>>,
    pub viewport: NodeRef<html::Div>,
    pub size: Signal<(f64, f64)>,
    /// `None` for as long as the page fits.
    zoom: RwSignal<Option<f64>>,
    pub layout: Memo<Layout>,
    pub top: RwSignal<f64>,
    /// Where the reader is, whatever the size of the pages.
    anchor: StoredValue<Anchor>,
    /// How far right they look, as a share of the width of the pages.
    middle: StoredValue<f64>,
    /// While the zoom changes.
    held: StoredValue<Option<Held>>,
    pub stage: Stage,
    /// What the pictures of the pages are made for, in CSS pixels per point.
    sharpness: Signal<f64>,
    pub texts: RwSignal<Texts>,
    asked: StoredValue<HashSet<usize>>,
    pub links: RwSignal<Vec<PageLink>>,
    pub selection: RwSignal<Option<Selection>>,
    pub highlights: RwSignal<Vec<SelectedPage>>,
}

/// What comes back when the note is drawn again, which replaces the viewer.
#[derive(Clone)]
pub struct Remembered {
    anchor: Anchor,
    zoom: Option<f64>,
    info: Option<PdfInfo>,
    texts: Texts,
    links: Vec<PageLink>,
    highlights: Vec<SelectedPage>,
}

impl Embedded {
    pub fn new(app: App, project: Project, path: String, first: usize, before: Option<Remembered>) -> Self {
        let start = Anchor::start_of(first);
        let before = before.unwrap_or(Remembered {
            anchor: start,
            zoom: None,
            info: None,
            texts: Texts::new(),
            links: Vec::new(),
            highlights: Vec::new(),
        });
        let viewport = NodeRef::new();
        let size = use_size(viewport);
        let info = RwSignal::new(before.info);
        let zoom = RwSignal::new(before.zoom);
        let layout = Memo::new(move |_| {
            let size = size.get();
            info.with(|info| {
                let pages = info.as_ref().map(|info| info.pages.as_slice()).unwrap_or_default();
                let Some(page) = pages.get(first).or(pages.last()) else { return Layout::default() };
                let scale = zoom.get().unwrap_or_else(|| fitting(*page, size));
                Layout::new(pages, PdfLayout::Continuous, Zoom::Scale(scale), size, START, 0)
            })
        });
        let pages = Memo::new(move |_| layout.with(|layout| (layout.width, layout.height)));
        let scale = Memo::new(move |_| layout.with(|layout| layout.scale));
        let embedded = Self {
            app,
            project,
            path: StoredValue::new(path),
            first,
            info,
            problem: RwSignal::new(None),
            viewport,
            size,
            zoom,
            layout,
            top: RwSignal::new(0.0),
            anchor: StoredValue::new(before.anchor),
            middle: StoredValue::new(0.5),
            held: StoredValue::new(None),
            stage: Stage::new(viewport, size, pages.into()),
            sharpness: sharpness(scale),
            asked: StoredValue::new(before.texts.keys().copied().collect()),
            texts: RwSignal::new(before.texts),
            links: RwSignal::new(before.links),
            selection: RwSignal::new(None),
            highlights: RwSignal::new(before.highlights),
        };
        embedded.load();
        embedded.follow_file();
        embedded.keep_place();
        embedded
    }

    pub fn remembered(self) -> Remembered {
        Remembered {
            anchor: self.anchor.get_value(),
            zoom: self.zoom.get_untracked(),
            info: self.info.get_untracked(),
            texts: self.texts.get_untracked(),
            links: self.links.get_untracked(),
            highlights: self.highlights.get_untracked(),
        }
    }

    fn load(self) {
        let path = self.path.get_value();
        spawn_local(async move {
            match self.project.pdf_info(&path).await {
                Ok(info) => {
                    let known = self.info.try_get_untracked().flatten().map(|known| known.version);
                    self.problem.try_set(None);
                    if known.as_ref() == Some(&info.version) {
                        return;
                    }
                    if known.is_some() {
                        self.forget_text();
                    }
                    self.info.try_set(Some(info));
                    if let Ok(links) = self.project.pdf_links(&path).await {
                        self.links.try_set(links);
                    }
                }
                Err(error) => {
                    let problem = match error.code {
                        ErrorCode::NotFound => format!("PDF not found: {path}"),
                        ErrorCode::Locked => "Locked PDF".to_owned(),
                        _ => error.message,
                    };
                    self.info.try_set(None);
                    self.problem.try_set(Some(problem));
                }
            }
        });
    }

    /// The words may be elsewhere in a new version.
    fn forget_text(self) {
        self.selection.try_set(None);
        self.highlights.try_set(Vec::new());
        self.asked.try_update_value(HashSet::clear);
        self.texts.try_set(Texts::new());
    }

    fn follow_file(self) {
        Effect::new(move || {
            let is_changed = self.app.changed.with(|paths| self.path.with_value(|path| paths.contains(path)));
            if is_changed {
                self.load();
            }
        });
    }

    /// Whatever changes the size of the pages leaves the reader where they were.
    fn keep_place(self) {
        Effect::new(move || {
            self.layout.track();
            let is_ready = self.viewport.with(Option::is_some) && self.info.with(Option::is_some);
            if is_ready && self.size.get().1 > 0.0 {
                before_it_shows(move || self.settle());
            }
        });
    }

    fn settle(self) {
        let Some(place) = self.layout.try_with_untracked(|layout| self.staying(layout)) else { return };
        self.stage.resized(place);
        if self.held.try_update_value(Option::take).flatten().is_some() {
            self.moved();
        } else {
            self.top.set(place.1);
        }
    }

    fn staying(self, layout: &Layout) -> (f64, f64) {
        staying(
            layout,
            self.held.get_value(),
            self.anchor.get_value(),
            self.middle.get_value(),
            self.size.get_untracked().0,
        )
    }

    /// The pages to draw, by where they will be scrolled to if they have a new size.
    pub fn visible(self) -> Vec<usize> {
        self.top.track();
        let height = self.size.get().1;
        self.layout.with(|layout| layout.visible(self.staying(layout).1, height))
    }

    pub fn scrolled(self) {
        if self.stage.scrolled() {
            self.moved();
        }
    }

    /// Called when the wheel turns to scroll.
    pub fn turned(self, event: &web_sys::WheelEvent) {
        self.stage.turned(event, move || self.moved());
    }

    /// Goes to a place on the pages, as the scroll bars ask for.
    pub fn scroll_to(self, place: (f64, f64)) {
        self.stage.go_to(place);
        self.moved();
    }

    fn moved(self) {
        let ((left, top), width) = (self.stage.place(), self.size.get_untracked().0);
        self.layout.with_untracked(|layout| {
            self.anchor.set_value(layout.anchor(top));
            self.middle.set_value(middle(layout, left, width));
        });
        self.top.set(top);
    }

    fn go_to(self, page: usize) {
        self.anchor.set_value(Anchor::start_of(page));
        let top = self.layout.with_untracked(|layout| layout.top_of(page));
        self.stage.go_to((self.stage.place().0, top));
        self.moved();
    }

    pub fn follow(self, link: &PageLinkTarget) {
        match link {
            PageLinkTarget::Page { page, .. } => self.go_to(*page),
            PageLinkTarget::Url(address) => crate::browser::open_externally(address),
        }
    }

    /// "3 / 12"
    pub fn place(self) -> Option<String> {
        let count = self.info.with(|info| info.as_ref().map(|info| info.pages.len()))?;
        let page = self.layout.with(|layout| layout.page_at(self.top.get(), self.size.get().1));
        Some(format!("{} / {count}", page + 1))
    }

    /// The picture to show of a page.
    pub fn picture(self, page: usize) -> Memo<Option<String>> {
        let address = move |scale| {
            self.info.with(|info| {
                let version = &info.as_ref()?.version;
                Some(self.path.with_value(|path| self.project.page_url(path, page, scale, false, version, &[])))
            })
        };
        best(Memo::new(move |_| pixels_per_point(self.sharpness.get()).and_then(address)), address)
    }

    pub fn scale(self) -> f64 {
        self.layout.with(|layout| layout.scale)
    }

    /// What is `at` a place in the view stays there, or else what is in the middle.
    pub fn zoom_by(self, factor: f64, at: Option<(f64, f64)>) {
        let current = untrack(|| self.scale());
        let next = allowed(current * factor);
        if next == current {
            return;
        }
        // A wheel may turn several times before the pages have moved. The first time counts.
        if self.held.with_value(Option::is_none) {
            self.held.set_value(self.hold(at));
        }
        self.zoom.set(Some(next));
    }

    fn hold(self, at: Option<(f64, f64)>) -> Option<Held> {
        let (width, height) = self.size.get_untracked();
        let at = at.unwrap_or((width / 2.0, height / 2.0));
        self.layout.with_untracked(|layout| Held::new(layout, self.stage.place(), at))
    }

    pub fn fit(self) {
        let page = self.info.with_untracked(|info| info.as_ref()?.pages.get(self.first).copied());
        if page.is_some_and(is_upright) {
            self.go_to(self.first);
        }
        self.zoom.set(None);
    }

    /// Fetches the words of a page, once.
    pub fn read_page(self, page: usize) {
        if self.asked.try_update_value(|asked| asked.insert(page)) != Some(true) {
            return;
        }
        let path = self.path.get_value();
        spawn_local(async move {
            if let Ok(lines) = self.project.pdf_text(&path, page).await {
                self.texts.try_update(|texts| texts.insert(page, lines));
            }
        });
    }

    pub fn selected(self) -> Vec<SelectedPage> {
        let Some(selection) = self.selection.get() else { return Vec::new() };
        self.texts.with(|texts| selected(texts, selection))
    }
}
