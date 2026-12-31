//! Changes to picture files.

use super::{
    Project,
    request::{Result, get, post},
};
use model::{
    document::FileVersion,
    picture::{PictureEdit, PictureSaved, PictureState},
};

impl Project {
    pub async fn picture_state(self, path: &str) -> Result<PictureState> {
        get(&self.about("picture/state", path)).await
    }

    pub async fn edit_picture(self, path: &str, edit: &PictureEdit) -> Result<PictureSaved> {
        post(&self.about("picture/edit", path), edit).await
    }

    pub async fn undo_picture(self, path: &str, base: &FileVersion) -> Result<PictureState> {
        post(&self.about("picture/undo", path), base).await
    }

    pub async fn redo_picture(self, path: &str, base: &FileVersion) -> Result<PictureState> {
        post(&self.about("picture/redo", path), base).await
    }
}
