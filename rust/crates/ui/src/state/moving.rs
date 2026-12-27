//! Tabs that leave for another window, and those that come from one
//! (Swift: AppCoordinator+TabTransfer.swift, WorkspaceSessionController+TabTransfer.swift).
//!
//! The windows are pages of their own, so the document is opened again over there. What is in no file goes with it as
//! luggage.

use super::{App, OpenDocument, Side};
use crate::{api, browser, notes::Status};
use leptos::{ev, prelude::*, task::spawn_local};
use model::{
    moving::{Destination, Luggage, MovingTab, TabMove, TabMoved, TabWish, WindowPoint},
    session::Pane,
    window::Start,
    workspace::{NewSolo, Workspace, WorkspaceKind},
};
use std::time::Duration;
use uuid::Uuid;

/// The pointer comes into a window about when a tab is let go above it. In milliseconds.
const JUST_NOW: f64 = 400.0;
/// How often to look whether it has come, and how many times.
const LOOK: Duration = Duration::from_millis(20);
const LOOKS: usize = 20;

/// A tab that waits to be taken in, by its ticket.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arriving {
    pub ticket: Uuid,
    /// Where it was dropped.
    pub at: Option<(f64, f64)>,
    /// The place among the tabs, if it is known already.
    pub index: Option<usize>,
}

#[derive(Clone, Copy)]
pub struct MovingTabs {
    /// The strip knows the places of the tabs, so it says where this one goes.
    pub arriving: RwSignal<Option<Arriving>>,
    /// Where a tab from another window is held above this one.
    pub over: RwSignal<Option<(f64, f64)>>,
    /// What a pane brought along that has not opened yet.
    luggage: StoredValue<Option<(Uuid, Luggage)>>,
    /// Where the pointer was seen last, and when.
    pointer: StoredValue<((f64, f64), f64)>,
}

impl MovingTabs {
    pub fn new() -> Self {
        Self {
            arriving: RwSignal::new(None),
            over: RwSignal::new(None),
            luggage: StoredValue::new(None),
            pointer: StoredValue::new(((0.0, 0.0), 0.0)),
        }
    }

    /// Keeps in mind where the pointer is.
    pub(super) fn follow_pointer(self) {
        let handle = window_event_listener(ev::pointermove, move |event| {
            self.pointer.set_value((browser::pointer(&event), js_sys::Date::now()));
            // A button held in another window would keep the pointer there.
            self.is_over(None);
        });
        on_cleanup(move || handle.remove());
    }

    pub(super) fn arrives(self, ticket: Uuid, at: Option<WindowPoint>, index: Option<usize>) {
        self.is_over(None);
        self.arriving.set(Some(Arriving { ticket, at: at.map(|at| (at.x, at.y)), index }));
    }

    pub(super) fn is_over(self, at: Option<WindowPoint>) {
        let at = at.map(|at| (at.x, at.y));
        if self.over.get_untracked() != at {
            self.over.set(at);
        }
    }
}

impl App {
    // The window that a tab leaves.

    /// Whether a tab would gain anything from a new window. The only one of a Solo window has that already.
    pub fn may_leave_for_new_window(self) -> bool {
        !(self.is_solo() && self.session.with(|session| session.panes().count() == 1))
    }

    /// The only way a document changes windows. It leaves when the other window has it, and not before.
    pub fn move_tab(self, pane: Uuid, to: Destination) {
        spawn_local(async move {
            let Some(place) = untrack(|| self.current_workspace()) else { return };
            let Some(tab) = self.packed(pane, &place).await else { return };
            let file = tab.pane.path.clone();
            let moved = match api::move_tab(&TabMove { from: self.window, to, tab }).await {
                Ok(moved) => moved,
                Err(error) => return self.report(error),
            };
            let is_gone = match moved {
                TabMoved::Taken => true,
                TabMoved::Open(start) => self.has_opened(start).await,
                TabMoved::Nowhere => false,
                TabMoved::Refused(reason) => {
                    self.fail(reason);
                    false
                }
            };
            if is_gone {
                self.let_tab_go(pane, &place, file).await;
            }
        });
    }

    /// Saves what can be saved, and takes the rest along.
    async fn packed(self, id: Uuid, place: &Workspace) -> Option<MovingTab> {
        let before = untrack(|| self.pane(id)).filter(Pane::is_file)?;
        if self.saved(id).await == Some(Status::Unsaved) {
            self.fail(format!("“{}” is still being saved.", before.title()));
            return None;
        }
        let document = untrack(|| self.document(id));
        if let Some(OpenDocument::Book(book)) = document {
            // Nobody has told the way back where in the chapter the reader is.
            self.histories.update_untracked(|all| all.entry(id).or_default().follow(book.location()));
        }
        let luggage = match document {
            Some(document) => document.pack().await,
            None => Luggage::default(),
        };
        let places = self.histories.with_untracked(|all| all.get(&id).cloned()).unwrap_or_default();
        let pane = untrack(|| self.pane(id))?;
        let path = place.absolute(&pane.path);
        let places = places.with_names(|path| place.absolute(path));
        Some(MovingTab { pane: Pane { path, ..pane }, luggage: Luggage { places, ..luggage } })
    }

    /// Only a browser's own page can open another one, if it is allowed to.
    async fn has_opened(self, start: Start) -> bool {
        if browser::open_tab(&format!("/?{}", start.query())) {
            return true;
        }
        self.fail("The browser did not allow another window. The tab stays here.");
        if let Start::Moved(ticket) = start
            && let Ok(arrival) = api::arriving_tab(ticket).await
            && let Some(place) = arrival.place
        {
            // Nobody needs the place that was made for it.
            let _ = api::remove_workspace(place).await;
        }
        false
    }

    /// Another window has the document now. That is not a closing, so nothing leads back to it.
    async fn let_tab_go(self, pane: Uuid, place: &Workspace, file: String) {
        self.give_up_words(pane);
        self.session.update(|session| drop(session.take_out(pane)));
        self.histories.update(|all| drop(all.remove(&pane)));
        if self.workspace.get_untracked() != Some(place.id) {
            return;
        }
        self.session_saved().await;
        if place.kind != WorkspaceKind::Solo {
            return;
        }
        let is_elsewhere = self
            .session
            .with_untracked(|session| session.panes().any(|pane| pane.is_file() && place.absolute(&pane.path) == file));
        let mut files = place.files.clone();
        if !is_elsewhere && files.contains(&file) {
            files.retain(|known| *known != file);
            if let Err(error) = api::unlist_files(place.id, vec![file]).await {
                return self.report(error);
            }
            self.refresh_workspaces().await;
            self.refresh_tree().await;
        }
        // A Solo window that still lists a file is not empty.
        if self.session.with_untracked(|session| session.tabs.is_empty()) && files.is_empty() && !place.has_folder() {
            self.close_window();
        }
    }

    // The window that a tab comes to.

    /// A tab from the list of another window was dropped here. Only that window can pack its things.
    pub fn wish_for_tab(self, wish: TabWish) {
        spawn_local(async move {
            if let Err(error) = api::wish_for_tab(&wish).await {
                self.report(error);
            }
        });
    }

    /// Says that the pointer is here, if it is. The system may not tell where a tab was let go.
    pub(super) async fn claim_tab(self, ticket: Uuid) {
        let begun = js_sys::Date::now();
        for _ in 0..LOOKS {
            let ((x, y), seen) = self.moving.pointer.get_value();
            if begun - seen < JUST_NOW {
                let at = WindowPoint { window: self.window, x, y };
                // It may be another window's by now.
                let _ = api::claim_tab(ticket, at).await;
                return;
            }
            browser::pause(LOOK).await;
        }
    }

    /// Takes in a tab. `index` is its place among the others, `None` the last one.
    pub fn take_tab(self, ticket: Uuid, index: Option<usize>) {
        spawn_local(async move {
            let Ok(arrival) = api::arriving_tab(ticket).await else { return };
            let moved = self.take_in(arrival.tab, index).await;
            // Without an answer the other window keeps the tab, and says so.
            let _ = api::answer_tab(ticket, self.window, &moved).await;
            if moved == TabMoved::Taken {
                browser::come_to_front();
            }
        });
    }

    async fn take_in(self, MovingTab { pane, luggage }: MovingTab, index: Option<usize>) -> TabMoved {
        let title = pane.title().to_owned();
        if self.overlay.with_untracked(Option::is_some) {
            return TabMoved::Refused("The other window has a dialog open. Close it first.".into());
        }
        let Some(place) = self.place_for_tab().await else {
            return TabMoved::Refused(format!("The other window has no place for “{title}”."));
        };
        let (file, path) = (pane.path.clone(), place.local(&pane.path));
        let is_it = |known: &&Pane| known.is_file() && known.path == path;
        if let Some(known) = self.session.with_untracked(|session| session.panes().find(is_it).map(|pane| pane.id)) {
            return self.go_on_with(known, &title, luggage.words.is_some()).await;
        }
        // A group takes in everything that is opened in it, and other places what is not theirs.
        let is_group = place.kind == WorkspaceKind::Group;
        let is_listed = place.files.contains(&file) || !is_group && place.has_all(std::slice::from_ref(&file));
        if !is_listed && !self.put_all_on_list(&place, vec![file]).await {
            return TabMoved::Refused(format!("The other window could not take in “{title}”."));
        }
        if untrack(|| self.is_phone()) {
            // The list of files covers the document there.
            self.open_island(Side::Left, false);
        }
        self.unpack(pane.id, luggage, &place);
        self.session.update(|session| session.take_in(Pane { path, ..pane }, index));
        TabMoved::Taken
    }

    /// What this window shows. If that is nothing yet, it becomes a Solo window.
    async fn place_for_tab(self) -> Option<Workspace> {
        // Files that were waiting for a workspace open in here.
        let waiting = self.countdown.get_untracked().and_then(|countdown| countdown.choice).map(|(solo, _)| solo);
        self.stop_countdown();
        if let Some(waiting) = waiting {
            self.enter(waiting).await;
        } else if self.workspace.get_untracked().is_none() {
            self.open_solo(NewSolo::default()).await;
        }
        untrack(|| self.current_workspace())
    }

    /// The file is open here already, so this view of it stays and the other one goes.
    async fn go_on_with(self, pane: Uuid, title: &str, brings_words: bool) -> TabMoved {
        let document = untrack(|| self.document(pane));
        self.saved(pane).await;
        if self.status_of(pane).is_some_and(|status| status.is_unsaved()) {
            return TabMoved::Refused(format!("“{title}” has unsaved changes in the other window."));
        }
        if brings_words {
            return TabMoved::Refused(format!("“{title}” is not saved. Decide what to do with it first."));
        }
        self.session.update(|session| session.show(pane));
        match document {
            Some(OpenDocument::Note(note)) => note.document.load(),
            Some(OpenDocument::Pdf(viewer)) => viewer.document.refresh(),
            _ => {}
        }
        TabMoved::Taken
    }

    /// This window was opened for a tab.
    pub(super) async fn begin_with_tab(self, ticket: Uuid) {
        let Ok(arrival) = api::arriving_tab(ticket).await else { return };
        if let Some(place) = arrival.place.and_then(|place| untrack(|| self.place(place))) {
            self.unpack(arrival.tab.pane.id, arrival.tab.luggage, &place);
            self.enter(place.id).await;
        }
    }

    fn unpack(self, pane: Uuid, mut luggage: Luggage, place: &Workspace) {
        let places = std::mem::take(&mut luggage.places).with_names(|path| place.local(path));
        self.histories.update(|all| drop(all.insert(pane, places)));
        self.moving.luggage.set_value(Some((pane, luggage)));
    }

    /// Hands a document what it brought along, once.
    pub fn take_luggage(self, pane: Uuid) -> Option<Luggage> {
        let is_mine = |waiting: &mut (Uuid, Luggage)| waiting.0 == pane;
        self.moving.luggage.try_update_value(|waiting| waiting.take_if(is_mine)).flatten().map(|(_, luggage)| luggage)
    }
}
