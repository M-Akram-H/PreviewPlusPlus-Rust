//! Records into a note while one goes on writing, or does something else
//! (Swift: NoteRecorder.swift).
//!
//! One window listens to the microphone and sends what it hears to the server, which has the file. All windows show
//! that something is being recorded, and can stop it.

use super::{App, holds::Stake};
use crate::{api, browser, notes::Moment};
use leptos::{prelude::*, task::spawn_local};
use model::{
    app::ErrorCode,
    document::DocumentKind,
    recording::{NewRecording, Recording, RecordingWish},
};
use std::{collections::VecDeque, time::Duration};

/// A server that does not answer gets this many chances, one every second.
const ATTEMPTS: usize = 60;

#[derive(Clone, Copy)]
pub struct Recorder {
    /// What is recorded in the whole app, and when this window has heard of it.
    now: RwSignal<Option<(Recording, f64)>>,
    /// Set while this window listens to the microphone.
    here: StoredValue<Option<Sending>, LocalStorage>,
    is_starting: StoredValue<bool>,
}

/// The way to the server. Everything arrives in the order in which it happened.
#[derive(Default)]
struct Sending {
    waiting: VecDeque<Order>,
    pieces: usize,
    is_working: bool,
}

enum Order {
    Sound(Vec<u8>),
    Pause(bool),
}

impl Recorder {
    pub fn new() -> Self {
        Self { now: RwSignal::default(), here: StoredValue::new_local(None), is_starting: StoredValue::new(false) }
    }

    pub fn is_running(self) -> bool {
        self.now.with(Option::is_some)
    }

    pub fn is_paused(self) -> bool {
        self.now.with(|now| now.as_ref().is_some_and(|(recording, _)| recording.is_paused))
    }

    /// The name of its note.
    pub fn note(self) -> Option<String> {
        self.now.with(|now| now.as_ref().map(|(recording, _)| recording.note_name().to_owned()))
    }

    /// How long it is right now, in milliseconds. That changes without a signal.
    pub fn length(self) -> u64 {
        self.now.with(|now| {
            let Some((recording, known)) = now else { return 0 };
            let since = if recording.is_paused { 0.0 } else { (browser::clock() - known).max(0.0) };
            recording.milliseconds + since as u64
        })
    }

    fn is_here(self) -> bool {
        self.here.with_value(Option::is_some)
    }
}

impl App {
    /// "Record Audio", and "Stop Recording" while there is one.
    pub fn toggle_recording(self) {
        if untrack(|| self.recorder.is_running()) {
            self.wish_for_recording(RecordingWish::Stop);
        } else {
            spawn_local(self.record());
        }
    }

    /// From a button in any window.
    pub fn wish_for_recording(self, wish: RecordingWish) {
        if self.recorder.is_here() {
            return self.recording_wanted(wish);
        }
        spawn_local(async move {
            if let Err(error) = api::wish_for_recording(wish).await {
                self.report(error);
            }
        });
    }

    async fn record(self) {
        let note = untrack(|| self.focused_note()).filter(|note| note.document.kind == DocumentKind::Markdown);
        let recorder = self.recorder;
        let Some(document) = note.map(|note| note.document).filter(|_| !recorder.is_starting.get_value()) else {
            return;
        };
        let new = NewRecording {
            window: self.window,
            workspace: document.project.0,
            path: document.path.get_untracked(),
            name: Moment::now().format("[Recording] YYYY-MM-DD HH.mm.ss"),
        };
        recorder.is_starting.set_value(true);
        // What is heard before the server is ready waits for it.
        recorder.here.set_value(Some(Sending { is_working: true, ..Default::default() }));
        let started = self.start_listening(&new).await;
        recorder.is_starting.set_value(false);
        if let Err(problem) = started {
            recorder.here.set_value(None);
            return self.fail(format!("Could not start recording. {problem}"));
        }
        self.send_sound().await;
    }

    async fn start_listening(self, new: &NewRecording) -> Result<(), String> {
        let send = move |sound| self.queue(Order::Sound(sound));
        let ended = move || self.recording_wanted(RecordingWish::Stop);
        browser::record(send, ended).await?;
        if let Err(error) = api::start_recording(new).await {
            browser::stop_recording().await;
            return Err(error.message);
        }
        Ok(())
    }

    /// The button of another window was pressed, or one of this window.
    pub(super) fn recording_wanted(self, wish: RecordingWish) {
        spawn_local(async move {
            match wish {
                RecordingWish::Stop => self.stop_recording().await,
                RecordingWish::Pause | RecordingWish::Resume => {
                    let is_paused = wish == RecordingWish::Pause;
                    browser::pause_recording(is_paused).await;
                    self.queue(Order::Pause(is_paused));
                }
            }
        });
    }

    /// Ends the recording if it is this window that makes it. The server then puts it into its note.
    pub(super) async fn stop_recording(self) {
        // While the browser still asks for the microphone, nothing has been heard yet.
        if !self.recorder.is_here() || self.recorder.is_starting.get_value() {
            return;
        }
        let _hold = self.hold(Stake::Work, "The recording is still being saved.");
        browser::stop_recording().await;
        while self.recorder.here.with_value(|here| here.as_ref().is_some_and(|sending| sending.is_working)) {
            browser::pause(Duration::from_millis(20)).await;
        }
        if self.recorder.here.try_update_value(Option::take).flatten().is_none() {
            // Someone else has ended it meanwhile.
            return;
        }
        // The note gets another line, so what was typed last has to be in the file.
        self.save_all_notes().await;
        if let Err(error) = api::end_recording().await {
            self.report(error);
        }
    }

    pub(super) fn recording_changed(self, recording: Option<Recording>) {
        let is_ours = recording.as_ref().is_some_and(|recording| recording.window == self.window);
        self.recorder.now.set(recording.map(|recording| (recording, browser::clock())));
        if is_ours && !self.recorder.is_here() {
            // The page was loaded again, and does not listen any more.
            spawn_local(async move { drop(api::end_recording().await) });
        }
    }

    fn queue(self, order: Order) {
        let is_idle = self.recorder.here.try_update_value(|here| {
            let Some(sending) = here else { return false };
            sending.waiting.push_back(order);
            !std::mem::replace(&mut sending.is_working, true)
        });
        if is_idle == Some(true) {
            spawn_local(self.send_sound());
        }
    }

    /// Sends what is waiting, one after the other.
    async fn send_sound(self) {
        let next = || {
            self.recorder.here.try_update_value(|here| {
                let sending = here.as_mut()?;
                let order = sending.waiting.pop_front();
                sending.is_working = order.is_some();
                sending.pieces += usize::from(matches!(order, Some(Order::Sound(_))));
                Some((order?, sending.pieces))
            })
        };
        while let Some((order, piece)) = next().flatten() {
            if let Err(problem) = self.send_order(&order, piece).await {
                // The server has ended it, or is gone.
                self.recorder.here.set_value(None);
                browser::stop_recording().await;
                return self.fail(problem);
            }
        }
    }

    async fn send_order(self, order: &Order, piece: usize) -> Result<(), String> {
        let mut problem = String::new();
        for _ in 0..ATTEMPTS {
            let sent = match order {
                Order::Sound(sound) => api::add_sound(self.window, piece, sound).await,
                Order::Pause(is_paused) => api::pause_recording(self.window, *is_paused).await,
            };
            match sent {
                Ok(()) => return Ok(()),
                Err(error) if error.code == ErrorCode::NotFound => return Err("The recording has ended.".to_owned()),
                Err(error) => problem = error.message,
            }
            browser::pause(Duration::from_secs(1)).await;
        }
        // Whatever has arrived is kept.
        let _ = api::end_recording().await;
        Err(format!("The recording has ended. {problem}"))
    }
}
