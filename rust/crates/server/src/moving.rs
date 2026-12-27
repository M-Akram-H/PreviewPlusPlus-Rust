//! Hands a tab from one window to another, or to a new one (Swift: AppCoordinator+TabTransfer.swift).
//!
//! The window that has the tab asks for the move, and lets go of it only when it hears that the other one has it.
//! Until then the tab waits here under a ticket.

use crate::{
    App,
    error::{AppError, Result},
    routes::blocking,
};
use model::{
    app::ErrorCode,
    event::ServerEvent,
    file::is_absolute,
    moving::{Arrival, Destination, MovingTab, OtherWindow, TabMove, TabMoved, WindowPoint},
    session::Pane,
    window::Start,
    workspace::NewSolo,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::{sync::oneshot, time::timeout};
use uuid::Uuid;

/// How long a window may take to put a tab in its place.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long the window under the pointer has to notice that it is there.
const FLIGHT: Duration = Duration::from_millis(500);
/// How long a tab waits for a new window, which may have to start a browser engine first.
const START: Duration = Duration::from_secs(120);

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under {
    Window(WindowPoint),
    /// None of the app's windows.
    Nothing,
    /// The system does not tell, as on Wayland.
    Unknown,
}

#[derive(Default)]
pub struct MovingTabs(Mutex<HashMap<Uuid, Ticket>>);

struct Ticket {
    arrival: Arrival,
    /// The window under the pointer says so here, while the tab is in the air.
    claim: Option<oneshot::Sender<WindowPoint>>,
    /// The window that gets the tab, and where its answer goes.
    answer: Option<(Uuid, oneshot::Sender<TabMoved>)>,
}

impl MovingTabs {
    fn lock(&self) -> MutexGuard<'_, HashMap<Uuid, Ticket>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, arrival: Arrival) -> Uuid {
        let id = Uuid::new_v4();
        self.lock().insert(id, Ticket { arrival, claim: None, answer: None });
        id
    }
}

impl App {
    /// Everything that can fail is checked before the window hears that the tab may leave.
    pub(crate) async fn move_tab(self: &Arc<Self>, TabMove { from, to, tab }: TabMove) -> Result<TabMoved> {
        if !tab.pane.is_file() || !is_absolute(&tab.pane.path) {
            return Err(AppError::new(ErrorCode::Unsupported, "The graph stays in its workspace."));
        }
        let ticket = self.moving.put(Arrival { place: None, tab: tab.clone() });
        let moved = self.bring(ticket, from, to, tab).await;
        self.moving.lock().remove(&ticket);
        moved
    }

    async fn bring(self: &Arc<Self>, ticket: Uuid, from: Uuid, to: Destination, tab: MovingTab) -> Result<TabMoved> {
        let (is_dropped, may_open) = match to {
            Destination::Window { id, index } => return Ok(self.give(ticket, from, id, None, index).await),
            Destination::NewWindow => (false, true),
            Destination::Pointer { may_open } => {
                if let Some(at) = self.window_under_pointer(ticket, from).await {
                    return Ok(self.give(ticket, from, at.window, Some(at), None).await);
                }
                (true, may_open)
            }
        };
        if !may_open {
            return Ok(TabMoved::Nowhere);
        }
        let app = self.clone();
        let start = blocking(move || app.prepare_window(tab)).await?;
        if !self.config.host.is_available() {
            return Ok(TabMoved::Open(start));
        }
        if is_dropped {
            self.config.host.open_window_here(start, from);
        } else {
            self.config.host.open_window(start);
        }
        Ok(TabMoved::Taken)
    }

    /// Asks the system, or else the windows themselves.
    async fn window_under_pointer(self: &Arc<Self>, ticket: Uuid, from: Uuid) -> Option<WindowPoint> {
        match self.under_pointer().await {
            // The window that the tab has just left would be a wrong answer.
            Under::Window(at) if at.window != from => return Some(at),
            Under::Nothing => return None,
            Under::Window(_) | Under::Unknown => {}
        }
        let (claim, claimed) = oneshot::channel();
        self.moving.lock().get_mut(&ticket)?.claim = Some(claim);
        self.announce(ServerEvent::TabInTheAir { from, ticket });
        timeout(FLIGHT, claimed).await.ok()?.ok()
    }

    async fn under_pointer(self: &Arc<Self>) -> Under {
        let app = self.clone();
        // The desktop answers from another thread.
        tokio::task::spawn_blocking(move || app.config.host.under_pointer()).await.unwrap_or(Under::Unknown)
    }

    /// The pointer is over this window, where a tab was let go. The first one gets it.
    pub(crate) fn claim_tab(&self, ticket: Uuid, at: WindowPoint) {
        let claim = self.moving.lock().get_mut(&ticket).and_then(|ticket| ticket.claim.take());
        // Too late is not worth a message.
        let _ = claim.map(|claim| claim.send(at));
    }

    /// Asks a window to take the tab in.
    async fn give(
        &self,
        ticket: Uuid,
        from: Uuid,
        target: Uuid,
        at: Option<WindowPoint>,
        index: Option<usize>,
    ) -> TabMoved {
        if target == from || !self.windows.is_listening(target) || self.floating.find(target).is_some() {
            return TabMoved::Nowhere;
        }
        let (answer, answered) = oneshot::channel();
        if let Some(ticket) = self.moving.lock().get_mut(&ticket) {
            ticket.answer = Some((target, answer));
        }
        self.announce(ServerEvent::TabArrives { window: target, ticket, at, index });
        let Ok(Ok(moved)) = timeout(PATIENCE, answered).await else {
            return TabMoved::Refused("The other window does not answer.".into());
        };
        if moved == TabMoved::Taken {
            self.config.host.focus_window(target);
        }
        moved
    }

    /// What arrives. A new window gets it once, because nobody waits for its answer.
    pub(crate) fn arriving_tab(&self, ticket: Uuid) -> Option<Arrival> {
        let mut waiting = self.moving.lock();
        let is_for_new = waiting.get(&ticket)?.arrival.place.is_some();
        if is_for_new {
            return waiting.remove(&ticket).map(|ticket| ticket.arrival);
        }
        waiting.get(&ticket).map(|ticket| ticket.arrival.clone())
    }

    /// What a window has made of a tab that was given to it.
    pub(crate) fn tab_answered(&self, ticket: Uuid, window: Uuid, moved: TabMoved) {
        let mut waiting = self.moving.lock();
        let Some(ticket) = waiting.get_mut(&ticket) else { return };
        if let Some((_, answer)) = ticket.answer.take_if(|(target, _)| *target == window) {
            let _ = answer.send(moved);
        }
    }

    /// A Solo window with nothing but this tab, just as it was. A page that starts with the answer shows it.
    fn prepare_window(self: &Arc<Self>, mut tab: MovingTab) -> Result<Start> {
        let solo = self.solo(NewSolo { files: vec![tab.pane.path.clone()], ..Default::default() })?;
        let mut session = self.store.session(solo.id)?.unwrap_or_default();
        session.tabs.clear();
        let path = solo.files.first().map_or_else(|| tab.pane.path.clone(), |file| solo.local(file));
        tab.pane = Pane { path, ..tab.pane };
        session.take_in(tab.pane.clone(), None);
        self.store.save_session(solo.id, &session)?;
        let ticket = self.moving.put(Arrival { place: Some(solo.id), tab });
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let app = self.clone();
            runtime.spawn(async move {
                tokio::time::sleep(START).await;
                app.moving.lock().remove(&ticket);
            });
        }
        Ok(Start::Moved(ticket))
    }

    /// A tab is held outside of its window. Shows in the window below where it would go. Returns whether the system
    /// can tell which one that is.
    pub(crate) async fn tab_held(self: &Arc<Self>, from: Uuid) -> bool {
        let at = match self.under_pointer().await {
            Under::Window(at) if at.window == from || self.floating.find(at.window).is_some() => None,
            Under::Window(at) => Some(at),
            Under::Nothing => None,
            Under::Unknown => return false,
        };
        self.announce(ServerEvent::TabOver { at });
        true
    }

    /// No tab is held any more.
    pub(crate) fn tab_let_go(&self) {
        self.announce(ServerEvent::TabOver { at: None });
    }

    /// The other open windows, the oldest first.
    pub(crate) fn other_windows(&self, than: Uuid) -> Result<Vec<OtherWindow>> {
        let others = self.windows.by_age().into_iter();
        let others = others.filter(|(id, _)| *id != than && self.floating.find(*id).is_none());
        others.map(|(id, place)| Ok(OtherWindow { id, title: self.window_title(place)? })).collect()
    }
}
