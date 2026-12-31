//! What the owner of a protected PDF lets others do with it.

use lopdf::{Document, LoadOptions, Permissions};
use model::pdf::PdfRights;

pub fn read(bytes: &[u8], password: &str) -> PdfRights {
    let nothing = PdfRights {
        can_annotate: false,
        can_fill: false,
        can_change_pages: false,
        can_copy: false,
        is_protected: true,
    };
    let Ok(document) = Document::load_mem_with_options(bytes, LoadOptions::with_password(password)) else {
        return nothing;
    };
    let Some(state) = &document.encryption_state else {
        // What cannot be decrypted cannot be written either.
        return if document.is_encrypted() { nothing } else { PdfRights::default() };
    };
    if is_owners(bytes, password) {
        return PdfRights { is_protected: true, ..PdfRights::default() };
    }
    let allows = |permission| state.permissions().contains(permission);
    PdfRights {
        can_annotate: allows(Permissions::ANNOTABLE),
        can_fill: allows(Permissions::ANNOTABLE) || allows(Permissions::FILLABLE),
        can_change_pages: allows(Permissions::MODIFIABLE) || allows(Permissions::ASSEMBLABLE),
        can_copy: allows(Permissions::COPYABLE),
        is_protected: true,
    }
}

/// Without a password the file stays encrypted, and then the password can be checked.
fn is_owners(bytes: &[u8], password: &str) -> bool {
    !password.is_empty()
        && Document::load_mem(bytes).is_ok_and(|document| document.authenticate_owner_password(password).is_ok())
}
