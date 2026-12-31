//! An opened PDF.

use crate::{
    PageImage, PdfError, RenderOptions, Result, annotations, forms, highlights,
    navigation::{bookmarks, labels, links, outline},
    render, rights,
    space::PageSpace,
    text,
};
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf, object::Dict, page::Page};
use lopdf::LoadOptions;
use model::{
    highlights::Highlight,
    pdf::{Annotation, FormField, OutlineItem, PageLink, PageSize, PdfRights, TextLine},
};
use std::sync::{Arc, OnceLock};

/// Cheap to share between threads: the bytes are never modified.
pub struct PdfFile {
    bytes: Arc<Vec<u8>>,
    parsed: Pdf,
    password: String,
    /// Read when somebody asks for them.
    rights: OnceLock<PdfRights>,
}

/// What is known about a file as a whole.
pub struct Structure {
    /// One name per page, or nothing when the pages are simply counted.
    pub labels: Vec<String>,
    pub outline: Vec<OutlineItem>,
    /// One for each bookmarked page, in page order.
    pub bookmarks: Vec<OutlineItem>,
    pub fields: Vec<FormField>,
}

impl PdfFile {
    pub fn open(bytes: Arc<Vec<u8>>) -> Result<Self> {
        Self::unlock(bytes, "")
    }

    /// Opens a file that can only be read with a password. Others open as well.
    pub fn unlock(bytes: Arc<Vec<u8>>, password: &str) -> Result<Self> {
        let parsed = Pdf::new_with_password(bytes.clone(), password).map_err(|error| match error {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) if password.is_empty() => PdfError::Locked,
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => PdfError::WrongPassword,
            LoadPdfError::Decryption(_) | LoadPdfError::Invalid => PdfError::Unreadable,
        })?;
        if parsed.pages().is_empty() {
            return Err(PdfError::Unreadable);
        }
        Ok(Self { bytes, parsed, password: password.to_owned(), rights: OnceLock::new() })
    }

    /// What its owner lets others do with it. With the owner's password, that is everything.
    pub fn rights(&self) -> PdfRights {
        *self.rights.get_or_init(|| {
            // This name is never compressed, so most files do not have to be taken apart for the answer.
            let name = b"/Encrypt";
            let is_protected = self.bytes.windows(name.len()).any(|part| part == name);
            if is_protected { rights::read(&self.bytes, &self.password) } else { PdfRights::default() }
        })
    }

    pub fn bytes(&self) -> &Arc<Vec<u8>> {
        &self.bytes
    }

    pub fn page_count(&self) -> usize {
        self.parsed.pages().len()
    }

    pub fn page_sizes(&self) -> Vec<PageSize> {
        self.parsed.pages().iter().map(|page| PageSpace::of(page).size()).collect()
    }

    pub fn render(&self, page: usize, options: RenderOptions) -> Result<PageImage> {
        Ok(render::page(self.page(page)?, options))
    }

    pub fn text(&self, page: usize) -> Result<Vec<TextLine>> {
        Ok(text::lines(self.page(page)?))
    }

    pub fn annotations(&self) -> Result<Vec<Annotation>> {
        annotations::read_all(&self.document()?, &self.spaces())
    }

    /// Everything that was marked or written, with its words.
    pub fn highlights(&self) -> Result<Vec<Highlight>> {
        highlights::read(self)
    }

    /// The whole picture of a picture annotation.
    pub fn annotation_picture(&self, id: &str) -> Result<PageImage> {
        annotations::whole_picture(self.document()?, id)
    }

    /// What the page shows for an annotation, without what is around it.
    pub fn annotation_look(&self, id: &str, options: RenderOptions) -> Result<PageImage> {
        annotations::look(self.document()?, &self.spaces(), id, options)
    }

    /// Everything that describes the file as a whole. The file is only taken apart once for all of it.
    pub fn structure(&self) -> Structure {
        let Ok(document) = self.document() else {
            return Structure { labels: Vec::new(), outline: Vec::new(), bookmarks: Vec::new(), fields: Vec::new() };
        };
        Structure {
            labels: labels::read(&document, self.page_count()),
            outline: outline::read(&document),
            bookmarks: bookmarks::read(&document),
            fields: forms::read(&document, &self.spaces()),
        }
    }

    pub fn outline(&self) -> Vec<OutlineItem> {
        self.document().map(|document| outline::read(&document)).unwrap_or_default()
    }

    /// One for each bookmarked page, in page order.
    pub fn bookmarks(&self) -> Vec<OutlineItem> {
        self.document().map(|document| bookmarks::read(&document)).unwrap_or_default()
    }

    /// The links on all pages, in reading order.
    pub fn links(&self) -> Result<Vec<PageLink>> {
        let document = self.document()?;
        let spaces = self.spaces();
        Ok(document.page_iter().enumerate().flat_map(|page| links::read(&document, page, &spaces)).collect())
    }

    /// This tells without reading all of the file.
    pub(crate) fn has_outline(&self) -> bool {
        let xref = self.parsed.xref();
        let catalog = xref.get::<Dict<'_>>(xref.root_id());
        catalog.and_then(|catalog| catalog.get::<Dict<'_>>("Outlines")).is_some()
    }

    pub(crate) fn page(&self, index: usize) -> Result<&Page<'_>> {
        self.parsed.pages().get(index).ok_or(PdfError::NoSuchPage(index))
    }

    pub(crate) fn spaces(&self) -> Vec<PageSpace> {
        self.parsed.pages().iter().map(PageSpace::of).collect()
    }

    /// The same file in editable form.
    pub(crate) fn document(&self) -> Result<lopdf::Document> {
        let options = LoadOptions::with_password(&self.password);
        Ok(lopdf::Document::load_mem_with_options(&self.bytes, options)?)
    }
}
