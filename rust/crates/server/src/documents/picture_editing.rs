//! Turned and cropped pictures (Swift: WorkspaceSessionController+ImageEditing.swift).

use super::{Direction, Documents};
use crate::{error::Result, projects::Project};
use library::{LibraryError, read_bytes, version_of};
use model::{
    document::FileVersion,
    file::{file_stem, parent_of},
    picture::{PictureEdit, PictureSaved, PictureState},
};
use std::sync::{Arc, PoisonError};

impl Documents {
    pub fn picture_state(&self, project: &Project, path: &str) -> Result<PictureState> {
        let real = project.folder.existing(path)?;
        let version = version_of(&read_bytes(&project.folder, path)?);
        let (can_undo, can_redo) = self.histories.lock().unwrap_or_else(PoisonError::into_inner).state(&real, &version);
        Ok(PictureState { version, can_undo, can_redo })
    }

    /// Writes the picture as it is shown. Undo brings the old file back.
    pub fn edit_picture(&self, project: &Project, path: &str, edit: &PictureEdit) -> Result<PictureSaved> {
        let before = read_bytes(&project.folder, path)?;
        if version_of(&before) != edit.base {
            return Err(LibraryError::Conflict.into());
        }
        let edited = pictures::edit(path, &before, edit.turns, edit.crop)?;
        if !edited.keeps_format {
            let name = format!("{}.png", file_stem(path));
            return Ok(PictureSaved::AsCopy(library::write_new(
                &project.folder,
                parent_of(path),
                &name,
                &edited.bytes,
            )?));
        }
        let real = project.folder.existing(path)?;
        let version = library::replace(&project.folder, path, &edit.base, &edited.bytes)?;
        let mut histories = self.histories.lock().unwrap_or_else(PoisonError::into_inner);
        histories.record(&real, (&edit.base, Arc::new(before)), version);
        drop(histories);
        self.picture_state(project, path).map(PictureSaved::InPlace)
    }

    pub fn step_picture(
        &self,
        project: &Project,
        path: &str,
        base: &FileVersion,
        direction: Direction,
    ) -> Result<PictureState> {
        let left = Arc::new(read_bytes(&project.folder, path)?);
        self.step_file(project, path, left, base, direction)?;
        self.picture_state(project, path)
    }
}
