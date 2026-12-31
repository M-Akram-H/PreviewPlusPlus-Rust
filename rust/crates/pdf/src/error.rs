pub type Result<T> = std::result::Result<T, PdfError>;

#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("This file is not a readable PDF.")]
    Unreadable,
    #[error("This PDF is protected with a password.")]
    Locked,
    #[error("Incorrect password. Try again.")]
    WrongPassword,
    #[error("This PDF is read-only or locked.")]
    ReadOnly,
    #[error("This PDF doesn’t allow changes to its pages.")]
    FixedPages,
    #[error("A password-protected PDF can’t be redacted.")]
    Protected,
    #[error("That field is no longer in the form.")]
    NoSuchField,
    #[error("The PDF has no page {}.", .0 + 1)]
    NoSuchPage(usize),
    #[error("A PDF needs at least one page.")]
    LastPage,
    #[error("That annotation no longer exists.")]
    NoSuchAnnotation,
    #[error("The picture could not be read.")]
    BadPicture,
    #[error("That file is not an image Preview++ can read.")]
    UnknownPicture,
    #[error("No signature was found in that image.")]
    NoSignature,
    #[error("A marked area is not on a visible part of the page.")]
    BadRedaction,
    #[error("The PDF could not be changed: {0}")]
    Structure(#[from] lopdf::Error),
    #[error("The PDF could not be written: {0}")]
    Write(#[from] std::io::Error),
}
