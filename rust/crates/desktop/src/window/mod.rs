//! The windows and their life from start to finish.

mod floating;
mod frame;
mod graphics;
mod memory;
mod microphone;
pub mod page;
mod pointer;
mod printer;
mod view;

use crate::{backend::Backend, files, floating::Floating, host::Desktop, restart};
use floating::FloatingWindows;
use frame::{Shown, Wish as FrameWish};
pub use graphics::Graphics;
use memory::{Memory, Size};
use model::{
    app::APP_ID,
    floating::FloatingSize,
    window::{Start, Wish},
};
use server::Under;
use std::{
    path::PathBuf,
    sync::{Arc, mpsc::Sender},
    time::{Duration, Instant},
};
use tao::{
    dpi::PhysicalPosition,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
};
use update::{Install, Updater};
use uuid::Uuid;
use view::View;
use wry::WebContext;

/// What pages and other threads can ask of the windows, which they know by the ids in their addresses.
#[derive(Debug)]
pub enum Request {
    Open(Start),
    /// Opens a window as large as another one, with its first tab under the pointer.
    OpenHere(Start, Uuid),
    UnderPointer(Sender<Under>),
    /// Shows a document in a small window above all others.
    Float {
        id: Uuid,
        title: String,
        size: FloatingSize,
        others: usize,
    },
    FloatingGone(Uuid),
    Focus(Uuid),
    /// What the page of a window says at once when it is asked whether it may be closed. A page
    /// that says no is busy saving, and closes the window or keeps it a moment later.
    Answer(Uuid, bool),
    /// Closes a window whose page has nothing left to lose.
    Close(Uuid),
    /// The user wants to keep the window after all.
    Keep(Uuid),
    ShowTitle(Uuid, String),
    /// Somebody used the title bar, which is a part of the page.
    Frame(Uuid, FrameWish),
    #[cfg(target_os = "linux")]
    Shown(Uuid, Shown),
    /// Another window has the keyboard, or this one has it back.
    #[cfg(windows)]
    Behind(Uuid, bool),
    /// The printer has all it needs from the page.
    Printed(Uuid),
    /// Files are being dragged over the window.
    Carried(Uuid, Vec<PathBuf>),
    /// Puts files on the clipboard, which belongs to the thread of the windows.
    CopyFiles(Vec<PathBuf>),
    CopiedFiles(Sender<Vec<PathBuf>>),
    /// On Windows, what is shown about files belongs to the thread of the windows as well.
    #[cfg(windows)]
    ShowInfo(Vec<PathBuf>),
    /// Closes the app and starts the updated one, with the same windows.
    Restart,
}

/// Ties the windows to their menu entry, `packaging/fedora/com.previewplusplus.app.desktop`, and so to its icon.
#[cfg(target_os = "linux")]
const DESKTOP_ID: &str = "com.previewplusplus.app";
/// How long a page gets to send what was typed last.
const FAREWELL: Duration = Duration::from_millis(400);
/// The sizes of the windows are written down when nobody has changed them for this long.
const SETTLED: Duration = Duration::from_secs(1);
/// A page that does not answer in this time never will.
const PATIENCE: Duration = Duration::from_secs(3);

/// Shows the app until the user closes the last window. `updated_from` is the version before an update, and
/// `appimage` the file that the app was started from, if it was one.
pub fn run(
    data: PathBuf,
    wishes: Vec<Wish>,
    updated_from: Option<String>,
    appimage: Option<PathBuf>,
) -> anyhow::Result<()> {
    let events = event_loop();
    let graphics = Graphics::new(&data);
    let host = Arc::new(Desktop {
        windows: events.create_proxy(),
        graphics: graphics.clone(),
        #[cfg(target_os = "linux")]
        menu: appimage.clone().and_then(crate::appimage::Menu::of),
        in_icon_menu: Default::default(),
    });
    let cache = dirs::cache_dir().unwrap_or_else(|| data.clone()).join(APP_ID);
    let install = Install::here(cache, appimage);
    let program = install.program().map(PathBuf::from);
    let updater = Updater::new(&data, install);
    let backend = Backend::start(data.clone(), host, updater, |app| {
        app.fulfil(wishes);
        app.offer_to_continue();
        if let Some(from) = &updated_from {
            app.say_updated(from);
        }
    })?;
    if !backend.app.wants_graphics_card() {
        graphics.do_without();
    }
    let mut shell = Shell {
        graphics,
        memory: Memory::load(&data),
        context: WebContext::new(Some(data.join("browser"))),
        proxy: events.create_proxy(),
        backend: Some(backend),
        views: Vec::new(),
        floating: FloatingWindows::default(),
        leaving: Vec::new(),
        restart: None,
        has_begun: false,
        resized: None,
        program,
        data,
    };
    events.run(move |event, target, flow| {
        if let Event::WindowEvent { event: WindowEvent::Resized(_), .. } = &event {
            shell.resized = Some(Instant::now());
        }
        match event {
            Event::UserEvent(request) => shell.answer(request, target),
            Event::WindowEvent { event: WindowEvent::CloseRequested, window_id, .. } => shell.ask_to_close(window_id),
            #[cfg(target_os = "linux")]
            Event::WindowEvent { event: WindowEvent::Focused(is_focused), window_id, .. } => {
                if let Some(view) = shell.views.iter_mut().find(|view| view.window.id() == window_id) {
                    view.show(Shown { is_behind: !is_focused, ..view.shown });
                }
            }
            #[cfg(windows)]
            Event::WindowEvent { event: WindowEvent::Resized(_), window_id, .. } => {
                if let Some(view) = shell.views.iter_mut().find(|view| view.window.id() == window_id) {
                    view.show(frame::look(&view.window, view.shown));
                }
            }
            _ => {}
        }
        *flow = shell.next_step();
    })
}

fn event_loop() -> EventLoop<Request> {
    let mut builder = EventLoopBuilder::with_user_event();
    #[cfg(target_os = "linux")]
    tao::platform::unix::EventLoopBuilderExtUnix::with_app_id(&mut builder, DESKTOP_ID);
    builder.build()
}

struct Shell {
    data: PathBuf,
    /// What an update replaces.
    program: Option<PathBuf>,
    memory: Memory,
    /// The windows share what the browser engine keeps.
    context: WebContext,
    graphics: Graphics,
    proxy: EventLoopProxy<Request>,
    /// Gone once the app is closing for good.
    backend: Option<Backend>,
    views: Vec<View>,
    floating: FloatingWindows,
    /// To the user these are closed. Their pages are still sending what was typed last.
    leaving: Vec<(View, Instant)>,
    /// What the updated app is to show, while this one makes way for it.
    restart: Option<Vec<Uuid>>,
    /// The first window opens a moment after the app has started.
    has_begun: bool,
    /// When a window last got another size that is not written down yet.
    resized: Option<Instant>,
}

impl Shell {
    fn answer(&mut self, request: Request, target: &EventLoopWindowTarget<Request>) {
        match request {
            Request::Open(start) => self.open(start, self.memory.size_for(start.place()), None, target),
            Request::OpenHere(start, like) => {
                // One that fills the screen is no example.
                let like = self.view(like).and_then(|view| Size::of(&view.window, view.shown.is_full));
                let size = like.unwrap_or_default();
                let has_island = self.backend.as_ref().is_none_or(|backend| backend.app.opens_left_island());
                self.open(start, size, pointer::place_for(size, has_island, target), target);
            }
            Request::UnderPointer(answer) => {
                // The asker may have given up.
                let _ = answer.send(pointer::window_at_pointer(self.views.iter().map(|view| (view.id, &view.window))));
            }
            Request::Float { id, title, size, others } => self.float(id, title, size, others),
            Request::FloatingGone(id) => {
                self.floating.close(id);
                self.backend.iter().for_each(|backend| backend.app.window_closed(id));
            }
            // A page that floats has nothing to lose.
            Request::Close(id) if self.floating.close(id) => {}
            Request::Focus(id) => self.view(id).into_iter().for_each(|view| view.focus()),
            Request::ShowTitle(id, title) => self.view(id).into_iter().for_each(|view| view.window.set_title(&title)),
            Request::Frame(id, FrameWish::Close) => {
                self.view(id).map(|view| view.window.id()).into_iter().for_each(|window| self.ask_to_close(window))
            }
            Request::Frame(id, FrameWish::Print(order)) => {
                let proxy = self.proxy.clone();
                let done = move || drop(proxy.send_event(Request::Printed(id)));
                self.view(id).into_iter().for_each(|view| view.print(&order, done.clone()));
            }
            Request::Printed(id) => self.view(id).into_iter().for_each(|view| view.printed()),
            Request::Frame(id, wish) => {
                if let Some(view) = self.view(id) {
                    view.follow(wish);
                }
            }
            Request::Carried(id, paths) => self.view(id).into_iter().for_each(|view| view.carry(&paths)),
            #[cfg(target_os = "linux")]
            Request::Shown(id, shown) => self.view(id).into_iter().for_each(|view| view.show(shown)),
            #[cfg(windows)]
            Request::Behind(id, is_behind) => {
                self.view(id).into_iter().for_each(|view| view.show(Shown { is_behind, ..view.shown }))
            }
            #[cfg(windows)]
            Request::ShowInfo(paths) => files::show_info(&paths),
            Request::CopyFiles(paths) => files::copy(&paths),
            Request::CopiedFiles(answer) => files::ask_for_copied(answer),
            Request::Answer(id, false) => self.view(id).into_iter().for_each(|view| view.asked = None),
            Request::Answer(id, true) | Request::Close(id) if self.restart.is_none() => self.close(id),
            Request::Answer(id, true) | Request::Close(id) => {
                self.view(id).into_iter().for_each(|view| (view.is_ready, view.asked) = (true, None));
                // Either all of them go or none.
                if self.views.iter().all(|view| view.is_ready) {
                    self.close_all();
                }
            }
            Request::Keep(id) => {
                self.restart = None;
                for view in &mut self.views {
                    (view.is_ready, view.asked) = (false, None);
                }
                self.view(id).into_iter().for_each(|view| view.focus());
            }
            Request::Restart => {
                let backend = self.backend.as_ref();
                let places = self.views.iter().filter_map(|view| backend?.app.place_in(view.id)).collect();
                self.restart = Some(places);
                self.views.iter_mut().for_each(|view| view.ask(&self.proxy));
            }
        }
    }

    fn view(&mut self, id: Uuid) -> Option<&mut View> {
        self.views.iter_mut().find(|view| view.id == id)
    }

    fn open(
        &mut self,
        start: Start,
        size: Size,
        place: Option<PhysicalPosition<f64>>,
        target: &EventLoopWindowTarget<Request>,
    ) {
        let Some(backend) = &self.backend else { return };
        self.has_begun = true;
        match View::open(start, size, place, target, backend, &mut self.context, &self.graphics, &self.proxy) {
            Ok(view) => {
                view.focus();
                self.views.push(view);
            }
            Err(error) => tracing::error!("The window did not open: {error:#}"),
        }
    }

    fn float(&mut self, id: Uuid, title: String, size: FloatingSize, others: usize) {
        let Some(backend) = &self.backend else { return };
        let address = backend.entrance(id, Start::Floating(id));
        let uses_card = self.graphics.uses_card();
        let floating = Floating { origin: backend.origin(), address, title, size, others, uses_card };
        if let Err(error) = self.floating.open(id, &floating, &self.proxy) {
            tracing::error!("The floating window did not open: {error}");
            backend.app.window_closed(id);
        }
    }

    fn ask_to_close(&mut self, window: tao::window::WindowId) {
        let Some(view) = self.views.iter_mut().find(|view| view.window.id() == window) else { return };
        view.ask(&self.proxy);
    }

    fn close(&mut self, id: Uuid) {
        let Some(index) = self.views.iter().position(|view| view.id == id) else { return };
        let view = self.views.remove(index);
        let place = self.backend.as_ref().and_then(|backend| backend.app.place_in(id));
        self.memory.remember(place, &view.window, view.shown.is_full);
        view.window.set_visible(false);
        self.leaving.push((view, Instant::now() + FAREWELL));
    }

    fn close_all(&mut self) {
        for id in self.views.iter().map(|view| view.id).collect::<Vec<_>>() {
            self.close(id);
        }
    }

    /// Does what is due, and says when to look again.
    fn next_step(&mut self) -> ControlFlow {
        let now = Instant::now();
        let silent = |view: &View| view.asked.is_some_and(|asked| asked + PATIENCE <= now);
        for id in self.views.iter().filter(|view| silent(view)).map(|view| view.id).collect::<Vec<_>>() {
            self.close(id);
        }
        let (gone, leaving) = std::mem::take(&mut self.leaving).into_iter().partition(|(_, until)| *until <= now);
        self.leaving = leaving;
        for (view, _) in gone {
            let id = view.id;
            // Closes the page's connection first, so that the server can tell that it is gone.
            drop(view);
            if let Some(backend) = &self.backend {
                backend.app.window_closed(id);
            }
        }
        if self.views.is_empty() && self.leaving.is_empty() && self.has_begun {
            return self.leave();
        }
        if self.resized.is_some_and(|resized| resized + SETTLED <= now) {
            self.resized = None;
            self.note_sizes();
        }
        let answers = self.views.iter().filter_map(|view| Some(view.asked? + PATIENCE));
        let settled = self.resized.map(|resized| resized + SETTLED);
        let next = self.leaving.iter().map(|(_, until)| *until).chain(answers).chain(settled).min();
        next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
    }

    /// After a crash the windows are as large as they were.
    fn note_sizes(&mut self) {
        for view in &self.views {
            let place = self.backend.as_ref().and_then(|backend| backend.app.place_in(view.id));
            self.memory.remember(place, &view.window, view.shown.is_full);
        }
        self.memory.save(&self.data);
    }

    fn leave(&mut self) -> ControlFlow {
        self.memory.save(&self.data);
        if let Some(backend) = self.backend.take() {
            backend.stop();
        }
        if let (Some(places), Some(program)) = (self.restart.take(), &self.program) {
            restart::start_successor(program, &self.data, &places);
        }
        ControlFlow::Exit
    }
}
