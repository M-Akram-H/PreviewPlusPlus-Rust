use crate::{
    Config, QuickPlace, documents::Documents, floating::FloatingWindows, moving::MovingTabs, projects::Projects,
    recordings::Recordings, relinking::Relinking, trashed::Trashed, windows::Windows,
};
use library::{Folder, LibraryError};
use model::{
    event::ServerEvent,
    workspace::{Workspace, WorkspaceColor},
};
use std::sync::Mutex;
use storage::{StorageError, Store};
use tokio::sync::broadcast;

/// Everything the routes share.
pub struct App {
    pub(crate) config: Config,
    pub(crate) store: Store,
    pub(crate) projects: Projects,
    pub(crate) documents: Documents,
    pub(crate) windows: Windows,
    pub(crate) floating: FloatingWindows,
    pub(crate) moving: MovingTabs,
    pub(crate) trashed: Trashed,
    pub(crate) relinking: Relinking,
    pub(crate) recordings: Recordings,
    pub(crate) events: broadcast::Sender<ServerEvent>,
    /// What was said before any window listened.
    pub(crate) waiting: Mutex<Vec<ServerEvent>>,
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("The documents folder cannot be used: {0}")]
    Documents(LibraryError),
}

impl App {
    /// Whether the graphics card may draw the windows, as the settings say.
    pub fn wants_graphics_card(&self) -> bool {
        self.store.settings().map_or(true, |settings| settings.graphics_card)
    }

    /// Whether a new window has its left island open, as the settings say.
    pub fn opens_left_island(&self) -> bool {
        self.store.settings().map_or(true, |settings| settings.views.show_left)
    }

    pub fn new(config: Config) -> Result<Self, StartError> {
        let store = Store::open(&storage::database(&config.data))?;
        if let Some(documents) = &config.documents {
            // Failing now, with a reason, beats an app in which nothing can be opened.
            let folder = Folder::open(documents).map_err(StartError::Documents)?;
            if store.workspaces()?.is_empty() {
                store.save_workspace(&first_workspace(&folder))?;
            }
        }
        let (events, _) = broadcast::channel(256);
        let documents = Documents::new(config.data.join("ocr"));
        let recordings = Recordings::new(&config.data);
        let windows = events.clone();
        config.updater.listen(move |update| drop(windows.send(ServerEvent::UpdateChanged { update })));
        let app = Self {
            config,
            store,
            projects: Projects::new(events.clone()),
            documents,
            windows: Windows::default(),
            floating: FloatingWindows::default(),
            moving: MovingTabs::default(),
            trashed: Trashed::default(),
            relinking: Relinking::default(),
            recordings,
            events,
            waiting: Mutex::default(),
        };
        app.store.leave_windows_behind()?;
        app.put_away_solo_windows()?;
        Ok(app)
    }

    pub(crate) fn announce(&self, event: ServerEvent) {
        if matches!(event, ServerEvent::WorkspacesChanged | ServerEvent::SettingsChanged { .. }) {
            self.update_icon_menu();
        }
        // Nobody listening is not a problem.
        let _ = self.events.send(event);
    }

    /// The workspaces that the user wants there, in the order of the list.
    pub(crate) fn update_icon_menu(&self) {
        let (Ok(settings), Ok(mut places)) = (self.store.settings(), self.store.workspaces()) else { return };
        places.retain(|place| settings.icon_workspaces.contains(&place.id));
        let places = places.into_iter().map(|Workspace { id, name, .. }| QuickPlace { id, name }).collect();
        self.config.host.show_in_icon_menu(places);
    }
}

/// Shows the documents folder right away instead of asking for the only folder there is.
fn first_workspace(documents: &Folder) -> Workspace {
    Workspace::folder("Documents", library::path_text(documents.root()), WorkspaceColor::default())
}
