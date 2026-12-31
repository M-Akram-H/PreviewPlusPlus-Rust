//! PDFs with a password (Swift: PDFFormTests.swift, "Password-protected PDFs").

use crate::support::{document, page_texts, plain};
use lopdf::{Dictionary, Document, EncryptionState, EncryptionVersion, Object, Permissions, StringFormat};
use model::pdf::{AnnotationShape, InkColor, PageStyle, PdfEdit, Point, Rect, RedactionMark};
use pdf::{PdfError, PdfFile};
use std::sync::Arc;

fn protected(reader: &str, permissions: Permissions) -> Vec<u8> {
    let file = document(&["Secret words"], Dictionary::new);
    let mut document = Document::load_mem(file.bytes()).unwrap();
    let id = Object::String(b"0123456789abcdef".to_vec(), StringFormat::Hexadecimal);
    document.trailer.set("ID", vec![id.clone(), id]);
    let version = EncryptionVersion::V2 {
        document: &document,
        owner_password: "owner",
        user_password: reader,
        key_length: 128,
        permissions,
    };
    let state = EncryptionState::try_from(version).unwrap();
    document.encrypt(&state).unwrap();
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}

fn note() -> PdfEdit {
    let shape = AnnotationShape::Note { at: Point { x: 50.0, y: 50.0 }, text: "Remember".into() };
    PdfEdit::AddAnnotation { id: "note".into(), page: 0, color: InkColor::Blue, shape }
}

fn unlock(bytes: &[u8], password: &str) -> Result<PdfFile, PdfError> {
    PdfFile::unlock(Arc::new(bytes.to_vec()), password)
}

#[test]
fn an_unlocked_file_can_be_changed_and_keeps_its_passwords() {
    let bytes = protected("reader", Permissions::all());
    assert!(matches!(unlock(&bytes, ""), Err(PdfError::Locked)));
    assert!(matches!(unlock(&bytes, "wrong"), Err(PdfError::WrongPassword)));
    let file = unlock(&bytes, "owner").unwrap();
    let edited = pdf::edit::apply(&file, &note(), None).unwrap();
    let edited = unlock(&edited, "owner").unwrap();
    let edited = pdf::edit::apply(&edited, &PdfEdit::InsertPage { at: 1, style: PageStyle::Blank }, None).unwrap();

    assert!(matches!(unlock(&edited, ""), Err(PdfError::Locked)), "it must still ask for its password");
    assert!(matches!(unlock(&edited, "wrong"), Err(PdfError::WrongPassword)));
    for password in ["reader", "owner"] {
        let saved = unlock(&edited, password).unwrap();
        assert_eq!(page_texts(&saved), ["Secret words", ""], "{password}");
        assert_eq!(saved.annotations().unwrap()[0].shape.text(), "Remember");
    }
    assert!(!edited.windows(6).any(|part| part == b"Secret" || part == b"Rememb"));
}

#[test]
fn what_the_owner_does_not_allow_is_refused() {
    let page = PdfEdit::InsertPage { at: 1, style: PageStyle::Blank };
    let notes_only = unlock(&protected("", Permissions::ANNOTABLE), "").unwrap();
    assert!(notes_only.rights().can_annotate && notes_only.rights().can_fill && !notes_only.rights().can_copy);
    assert!(pdf::edit::apply(&notes_only, &note(), None).is_ok());
    assert!(matches!(pdf::edit::apply(&notes_only, &page, None), Err(PdfError::FixedPages)));

    let print_only = unlock(&protected("", Permissions::PRINTABLE), "").unwrap();
    assert!(matches!(pdf::edit::apply(&print_only, &note(), None), Err(PdfError::ReadOnly)));

    let readers = unlock(&protected("reader", Permissions::PRINTABLE), "reader").unwrap();
    assert!(!readers.rights().can_annotate);
    let owners = unlock(&protected("reader", Permissions::PRINTABLE), "owner").unwrap();
    assert!(owners.rights().can_annotate && owners.rights().can_change_pages, "the owner may do everything");
}

#[test]
fn a_protected_file_cannot_be_redacted() {
    let file = unlock(&protected("", Permissions::all()), "").unwrap();
    let marks = [RedactionMark { page: 0, rect: Rect { x: 10.0, y: 10.0, width: 50.0, height: 50.0 } }];
    assert!(matches!(pdf::redact::export(&file, &marks), Err(PdfError::Protected)));
}

#[test]
fn pages_of_an_unlocked_file_can_be_copied_into_another() {
    let source = unlock(&protected("reader", Permissions::all()), "reader").unwrap();
    let edit = PdfEdit::ImportPages { source: "source.pdf".into(), at: 1, pages: vec![] };
    let merged = pdf::edit::apply(&plain(&["one"]), &edit, Some(&source)).unwrap();
    assert_eq!(page_texts(&crate::support::open(merged)), ["one", "Secret words"]);
}
