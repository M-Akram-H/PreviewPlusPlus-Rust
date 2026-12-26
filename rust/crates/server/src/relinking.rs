//! Keeps links between notes working when the app renames, moves or tags a file or folder.
//!
//! The notes are changed on the disk, and the windows that show them read them again. Somebody may be writing in one of
//! them at that moment. What they save next still has the old links, so it is changed on its way to the disk.
//!
//! Swift: AppCoordinator+LinkUpdates.swift

use crate::{App, error::Result};
use library::{Folder, path_text};
use links::{Index, Moves, Rewriter, Rewritten};
use model::{
    document::FileVersion,
    event::ServerEvent,
    file::{SavedText, below, file_name},
    link::LinkUpdate,
};
use std::{
    collections::{HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

/// Nobody writes for that long without saving.
const MOST_REMEMBERED: usize = 1000;

#[derive(Default)]
pub struct Relinking {
    turn: Mutex<()>,
    known: Mutex<Known>,
}

#[derive(Default)]
struct Known {
    /// The old and new absolute paths of everything that was renamed, oldest first.
    moves: Vec<(String, String)>,
    notes: VecDeque<Relinked>,
}

/// A note whose links the app has changed.
struct Relinked {
    /// Where it is now.
    file: String,
    library: Folder,
    before: FileVersion,
    after: FileVersion,
    /// The first of the moves that the version before did not know.
    first_move: usize,
}

impl Relinking {
    /// For whoever renames something, until the links are right again. The next one has to start from there.
    pub fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Known {
    /// Returns the number of this move.
    fn moved(&mut self, from: &str, to: &str) -> usize {
        for note in &mut self.notes {
            if let Some(rest) = below(&note.file, from) {
                note.file = format!("{to}{rest}");
            }
        }
        self.moves.push((from.to_owned(), to.to_owned()));
        self.moves.len() - 1
    }

    fn remember(&mut self, note: Relinked) {
        for earlier in &mut self.notes {
            if earlier.file == note.file && earlier.after == note.before {
                earlier.after = note.after.clone();
            }
        }
        self.notes.push_back(note);
        if self.notes.len() > MOST_REMEMBERED {
            self.notes.pop_front();
        }
    }
}

impl App {
    /// Changes the links to something that is at `to` now, in all places that contain it.
    pub(crate) fn relink(&self, from: &str, to: &str) -> LinkUpdate {
        let first_move = self.relinking.known().moved(from, to);
        let mut update = LinkUpdate::default();
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut written: Vec<String> = Vec::new();
        for library in self.projects.libraries() {
            let Some(moves) = moves_in(&library, &[(from.to_owned(), to.to_owned())]) else { continue };
            // Places can be nested. A note in both is changed once.
            let plan = self.projects.with_index_of(&library, |index| plan(&library, index, &moves, &mut seen));
            let Ok(plan) = plan.inspect_err(|error| tracing::warn!("links are not updated: {error:?}")) else {
                continue;
            };
            for (note, planned) in plan {
                let mut has_failed = planned.as_ref().is_none_or(|(rewritten, _)| rewritten.broken > 0);
                if let Some((rewritten, before)) = planned.filter(|(rewritten, _)| rewritten.updated > 0) {
                    // Whoever saves this note has to wait until it is known what became of it.
                    let mut known = self.relinking.known();
                    match write(&library, &note, &before, &rewritten.text) {
                        Ok(after) => {
                            let file = path_text(library.root().join(&note));
                            written.push(file.clone());
                            known.remember(Relinked { file, library: library.clone(), before, after, first_move });
                            update.links += rewritten.updated;
                            update.notes += 1;
                        }
                        Err(_) => has_failed = true,
                    }
                }
                update.failed.extend(has_failed.then(|| file_name(&note).to_owned()));
            }
        }
        if !written.is_empty() {
            // Nobody may be watching right now, since every place has just been closed.
            self.announce(ServerEvent::LinksChanged { files: written });
        }
        update
    }

    /// Saves a text that was written before the app changed the links in the file. `None` if that is not why the file
    /// is another one now.
    pub(crate) fn save_relinked(
        &self,
        folder: &Folder,
        path: &str,
        base: &FileVersion,
        text: &str,
    ) -> Result<Option<SavedText>> {
        let file = path_text(folder.existing(path)?);
        let mut known = self.relinking.known();
        let Some(note) = known.notes.iter().find(|note| note.file == file && note.before == *base) else {
            return Ok(None);
        };
        let (library, after) = (note.library.clone(), note.after.clone());
        let moves = moves_in(&library, &known.moves[note.first_move..]).unwrap_or_default();
        let name = library.relative(Path::new(&file)).unwrap_or_default();
        let rewritten =
            self.projects.with_index_of(&library, |index| Rewriter::new(index, &moves).rewrite(text, &name))?;
        let new = rewritten.map_or_else(|| text.to_owned(), |rewritten| rewritten.text);
        let version = library::replace_text(folder, path, &after, &new)?;
        for note in known.notes.iter_mut().filter(|note| note.file == file && note.after == after) {
            note.after = version.clone();
        }
        Ok(Some(SavedText { version, text: Some(new).filter(|new| new != text) }))
    }
}

/// The notes with links to change, and what becomes of them. `None` for those that cannot be read.
type Plan = Vec<(String, Option<(Rewritten, FileVersion)>)>;

fn plan(library: &Folder, index: &Index, moves: &Moves, seen: &mut HashSet<PathBuf>) -> Plan {
    let rewriter = Rewriter::new(index, moves);
    let notes = rewriter.notes().into_iter().filter(|note| seen.insert(library.root().join(note)));
    let planned = notes.filter_map(|note| {
        let Ok(file) = library::read_text(library, &note) else { return Some((note, None)) };
        let rewritten = rewriter.rewrite(&file.text, &note)?;
        Some((note, Some((rewritten, file.version))))
    });
    planned.collect()
}

/// Moves by the names that the index of a folder uses. `None` if they do not concern it: what comes from outside has no
/// links to it yet, and its own ones began somewhere else.
fn moves_in(library: &Folder, moves: &[(String, String)]) -> Option<Moves> {
    let inside = |path: &String| Path::new(path).strip_prefix(library.root()).ok().map(path_text);
    let moves: Moves = moves.iter().filter_map(|(from, to)| Some((inside(from)?, inside(to)?))).collect();
    (moves != Moves::default()).then_some(moves)
}

/// A file that its owner has protected stays as it is.
fn write(library: &Folder, note: &str, version: &FileVersion, text: &str) -> library::Result<FileVersion> {
    if library.existing(note)?.metadata()?.permissions().readonly() {
        return Err(library::LibraryError::PermissionDenied);
    }
    library::replace_text(library, note, version, text)
}
