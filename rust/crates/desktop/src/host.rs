//! What the server may ask the desktop to do.

#[cfg(target_os = "linux")]
use crate::appimage::Menu;
use crate::{
    files, icon_menu,
    window::{Graphics, Request},
};
use model::{document::DocumentKind, file::OtherApp, floating::FloatingSize, window::Start};
use rfd::FileDialog;
use server::{Host, QuickPlace, Under};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError, mpsc},
    time::Duration,
};
use tao::event_loop::EventLoopProxy;
use uuid::Uuid;

/// How long another program may take to say what it put on the clipboard.
const PATIENCE: Duration = Duration::from_secs(5);

/// The windows answer this at once, unless one of them is being moved by the system.
const GLANCE: Duration = Duration::from_secs(1);

pub struct Desktop {
    pub windows: EventLoopProxy<Request>,
    pub graphics: Graphics,
    /// Only for an AppImage.
    #[cfg(target_os = "linux")]
    pub menu: Option<Menu>,
    /// What the menu of the icon shows, once it is known.
    pub in_icon_menu: Mutex<Option<Vec<QuickPlace>>>,
}

impl Desktop {
    fn ask(&self, request: Request) {
        // Fails only while the app is closing.
        let _ = self.windows.send_event(request);
    }
}

impl Host for Desktop {
    fn is_available(&self) -> bool {
        true
    }

    fn pick_folder(&self, title: &str, start: Option<&Path>) -> Option<PathBuf> {
        dialog(title, start).pick_folder()
    }

    fn pick_files(&self, title: &str, start: Option<&Path>) -> Vec<PathBuf> {
        let extensions: Vec<&str> = DocumentKind::FILES.iter().flat_map(|kind| kind.extensions()).copied().collect();
        // Code has more endings than a filter can show, and some files have none.
        let dialog = dialog(title, start).add_filter("All files", &["*"]);
        dialog.add_filter("Documents", &extensions).pick_files().unwrap_or_default()
    }

    fn reveal(&self, paths: &[PathBuf]) {
        files::reveal(paths);
    }

    fn show_info(&self, paths: &[PathBuf]) {
        #[cfg(target_os = "linux")]
        files::show_info(paths);
        #[cfg(windows)]
        self.ask(Request::ShowInfo(paths.to_vec()));
    }

    fn apps_for(&self, path: &Path) -> Vec<OtherApp> {
        files::apps_for(path)
    }

    fn open_with(&self, path: &Path, app: &str) {
        files::open_with(path, app);
    }

    fn open_terminal(&self, folder: &Path) {
        files::open_terminal(folder);
    }

    fn copy_files(&self, paths: Vec<PathBuf>) {
        self.ask(Request::CopyFiles(paths));
    }

    fn copied_files(&self) -> Vec<PathBuf> {
        let (answer, copied) = mpsc::channel();
        self.ask(Request::CopiedFiles(answer));
        copied.recv_timeout(PATIENCE).unwrap_or_default()
    }

    fn open_window(&self, start: Start) {
        self.ask(Request::Open(start));
    }

    fn open_window_here(&self, start: Start, like: Uuid) {
        self.ask(Request::OpenHere(start, like));
    }

    fn under_pointer(&self) -> Under {
        let (answer, under) = mpsc::channel();
        self.ask(Request::UnderPointer(answer));
        under.recv_timeout(GLANCE).unwrap_or(Under::Unknown)
    }

    fn open_floating(&self, id: Uuid, title: &str, size: FloatingSize, others: usize) {
        self.ask(Request::Float { id, title: title.to_owned(), size, others });
    }

    fn focus_window(&self, window: Uuid) {
        self.ask(Request::Focus(window));
    }

    fn close_window(&self, window: Uuid) {
        self.ask(Request::Close(window));
    }

    fn keep_window(&self, window: Uuid) {
        self.ask(Request::Keep(window));
    }

    fn restart(&self) {
        self.ask(Request::Restart);
    }

    fn is_in_menu(&self) -> Option<bool> {
        #[cfg(target_os = "linux")]
        return self.menu.as_ref().map(Menu::is_there);
        #[cfg(not(target_os = "linux"))]
        None
    }

    #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
    fn put_in_menu(&self, is_wanted: bool) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        if let Some(menu) = &self.menu {
            return if is_wanted { menu.add() } else { menu.remove() };
        }
        Ok(())
    }

    fn show_in_icon_menu(&self, places: Vec<QuickPlace>) {
        let mut shown = self.in_icon_menu.lock().unwrap_or_else(PoisonError::into_inner);
        if shown.as_ref() == Some(&places) {
            return;
        }
        #[cfg(target_os = "linux")]
        let done = match &self.menu {
            Some(menu) => menu.show(&places),
            None => icon_menu::show(&places),
        };
        #[cfg(not(target_os = "linux"))]
        let done = icon_menu::show(&places);
        if let Err(error) = done {
            tracing::warn!("The menu of the app's icon stays as it was: {error}");
        }
        *shown = Some(places);
    }

    fn draws_slowly(&self) -> bool {
        self.graphics.is_slow()
    }
}

fn dialog(title: &str, start: Option<&Path>) -> FileDialog {
    let dialog = FileDialog::new().set_title(title);
    match start.filter(|start| start.is_dir()) {
        Some(start) => dialog.set_directory(start),
        None => dialog,
    }
}
