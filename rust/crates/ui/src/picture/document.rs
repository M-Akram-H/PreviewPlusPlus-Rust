use super::{editing::Steps, held::Held};
use crate::{api::Project, browser::use_size, find::Find, state::App, widgets::Stage};
use leptos::{html, prelude::*};
use model::{
    pdf::{PageMatch, TextLine},
    picture::{Crop, PictureState},
    session::Zoom,
};
use uuid::Uuid;

/// Around the picture, in CSS pixels.
const MARGIN: f64 = 8.0;

/// One view of a picture.
#[derive(Clone, Copy)]
pub struct PictureDocument {
    pub app: App,
    pub project: Project,
    pub pane: Uuid,
    pub path: Memo<String>,
    pub zoom: Memo<Zoom>,
    /// Quarter turns of the view, clockwise.
    pub turns: Memo<u8>,
    /// Size of the picture itself. Zero until it has arrived.
    pub natural: RwSignal<(f64, f64)>,
    /// Size of the room it has.
    pub room: Signal<(f64, f64)>,
    pub area: NodeRef<html::Div>,
    /// Size of the picture as it is shown.
    pub shown: Memo<(f64, f64)>,
    pub stage: Stage,
    /// While the zoom changes.
    pub(super) held: StoredValue<Option<Held>>,
    /// The words in the picture, counted in its pixels.
    pub lines: RwSignal<Vec<TextLine>>,
    pub find: Find,
    pub matches: RwSignal<Vec<PageMatch>>,
    /// The match that is to be shown as soon as it is found.
    pub(super) goal: StoredValue<Option<usize>>,
    /// Counts up when there is another picture in the file.
    pub(super) version: RwSignal<usize>,
    /// `None` until the server has looked at the file.
    pub state: RwSignal<Option<PictureState>>,
    pub(super) steps: StoredValue<Steps>,
    /// While a change is on its way to the file.
    pub(super) is_busy: StoredValue<bool>,
    pub is_cropping: RwSignal<bool>,
    /// The part of the turned picture to keep.
    pub(super) crop: RwSignal<Crop>,
}

impl PictureDocument {
    pub fn new(app: App, project: Project, pane: Uuid, path: Memo<String>) -> Self {
        let area = NodeRef::new();
        let zoom = Memo::new(move |_| app.pane(pane).and_then(|pane| pane.view.zoom).unwrap_or(Zoom::FitPage));
        let turns = Memo::new(move |_| app.pane(pane).map_or(0, |pane| pane.view.turns));
        let natural = RwSignal::new((0.0, 0.0));
        let room = use_size(area);
        let shown = Memo::new(move |_| {
            let (width, height) = turned(natural.get(), turns.get());
            let factor = factor(zoom.get(), (width, height), room.get());
            (width * factor, height * factor)
        });
        let picture = Self {
            app,
            project,
            pane,
            path,
            zoom,
            turns,
            natural,
            room,
            area,
            shown,
            stage: Stage::new(area, room, shown.into()),
            held: StoredValue::new(None),
            lines: RwSignal::default(),
            find: Find::new(app),
            matches: RwSignal::default(),
            goal: StoredValue::new(None),
            version: RwSignal::new(0),
            state: RwSignal::new(None),
            steps: StoredValue::default(),
            is_busy: StoredValue::new(false),
            is_cropping: RwSignal::new(false),
            crop: RwSignal::new(Crop::WHOLE),
        };
        picture.keep_place();
        picture
    }

    /// 1 shows the picture in its own size.
    pub fn factor(self) -> f64 {
        factor(self.zoom.get(), turned(self.natural.get(), self.turns.get()), self.room.get())
    }

    /// What is `at` a place in the view stays there, or else what is in the middle.
    pub fn zoom_by(self, by: f64, at: Option<(f64, f64)>) {
        let before = untrack(|| self.factor());
        self.hold(at);
        self.set_zoom(Zoom::step(before, by, &[]));
        if untrack(|| self.factor()) == before {
            self.held.set_value(None);
        }
    }

    pub fn set_zoom(self, zoom: Zoom) {
        self.app.update_view(self.pane, |view| view.zoom = Some(zoom));
    }

    /// Turns the view, not the file.
    pub fn turn(self, by: i8) {
        self.crop.set(Crop::WHOLE);
        self.app.update_view(self.pane, |view| view.turns = (view.turns as i8 + by).rem_euclid(4) as u8);
    }
}

/// The size of a turned picture. Standing on its side, it is as wide as it was high.
pub(super) fn turned((width, height): (f64, f64), turns: u8) -> (f64, f64) {
    if turns % 2 == 1 { (height, width) } else { (width, height) }
}

fn factor(zoom: Zoom, (width, height): (f64, f64), room: (f64, f64)) -> f64 {
    let fits_width = (room.0 - 2.0 * MARGIN) / width.max(1.0);
    let fits_height = (room.1 - 2.0 * MARGIN) / height.max(1.0);
    match zoom {
        Zoom::Scale(factor) => factor,
        Zoom::FitWidth => fits_width,
        Zoom::FitPage => fits_width.min(fits_height),
    }
    .clamp(Zoom::MIN, Zoom::MAX)
}
