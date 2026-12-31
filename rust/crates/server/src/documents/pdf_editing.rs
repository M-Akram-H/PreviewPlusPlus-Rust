//! Changing PDFs on disk.

use super::{Documents, history::Direction, pdf_cache::OpenPdf};
use crate::{error::Result, projects::Project};
use library::LibraryError;
use model::{
    document::FileVersion,
    pdf::{PdfEdit, PdfInfo},
};
use pdf::Structure;
use std::sync::{Arc, PoisonError};

impl Documents {
    pub fn pdf(&self, project: &Project, path: &str) -> Result<Arc<OpenPdf>> {
        self.pdfs.get(&project.folder.existing(path)?)
    }

    pub fn pdf_info(&self, project: &Project, path: &str) -> Result<PdfInfo> {
        let open = self.pdf(project, path)?;
        let real = project.folder.existing(path)?;
        let histories = self.histories.lock().unwrap_or_else(PoisonError::into_inner);
        let (can_undo, can_redo) = histories.state(&real, &open.version);
        let Structure { labels, outline, bookmarks, fields } = open.file.structure();
        Ok(PdfInfo {
            version: open.version.clone(),
            pages: open.file.page_sizes(),
            labels,
            outline,
            bookmarks,
            fields,
            rights: open.file.rights(),
            can_undo,
            can_redo,
        })
    }

    /// Remembers the password of a file until the app is closed.
    pub fn unlock_pdf(&self, project: &Project, path: &str, password: &str) -> Result<()> {
        self.pdfs.unlock(&project.folder.existing(path)?, password)
    }

    pub fn edit_pdf(&self, project: &Project, path: &str, base: &FileVersion, edit: &PdfEdit) -> Result<PdfInfo> {
        let open = self.pdf(project, path)?;
        if open.version != *base {
            return Err(LibraryError::Conflict.into());
        }
        let source = match edit {
            PdfEdit::ImportPages { source, .. } => Some(self.pdf(project, source)?),
            _ => None,
        };
        let edited = pdf::edit::apply(&open.file, edit, source.as_ref().map(|source| &source.file))?;
        let real = project.folder.existing(path)?;
        let version = library::replace(&project.folder, path, base, &edited)?;
        let before = (&open.version, open.file.bytes().clone());
        self.histories.lock().unwrap_or_else(PoisonError::into_inner).record(&real, before, version.clone());
        self.carry_recognized(&open, project, path, &version);
        self.pdf_info(project, path)
    }

    pub fn step_pdf(&self, project: &Project, path: &str, base: &FileVersion, direction: Direction) -> Result<PdfInfo> {
        let open = self.pdf(project, path)?;
        let version = self.step_file(project, path, open.file.bytes().clone(), base, direction)?;
        self.carry_recognized(&open, project, path, &version);
        self.pdf_info(project, path)
    }

    /// Recognised text stays valid as long as the pages are the same ones.
    fn carry_recognized(&self, before: &OpenPdf, project: &Project, path: &str, version: &FileVersion) {
        if self.pdf(project, path).is_ok_and(|after| after.file.page_sizes() == before.file.page_sizes()) {
            self.recognized.carry(&before.version, version);
        }
    }
}
