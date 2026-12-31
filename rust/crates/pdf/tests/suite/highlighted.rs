//! The list of what was marked, with its words (Swift: WorkspaceHighlightsTests.swift).

use crate::support::{document, edited, open, plain};
use lopdf::{Document, Object, dictionary};
use model::{
    highlights::HighlightKind,
    pdf::{AnnotationShape, InkColor, MarkupStyle, PdfEdit, Point, Rect, TextBoxStyle},
    search::Place,
};
use pdf::PdfFile;

/// One page with these lines, 20 points apart.
fn paper(lines: &[&str]) -> PdfFile {
    plain(&[&lines.join(") Tj 0 -20 Td (")])
}

fn add(file: &PdfFile, color: InkColor, shape: AnnotationShape) -> PdfFile {
    let id = format!("{}", file.annotations().unwrap().len());
    edited(file, PdfEdit::AddAnnotation { id, page: 0, color, shape })
}

/// Marks these words as another program would, with one annotation per line and without their text.
fn mark(file: &PdfFile, style: MarkupStyle, color: InkColor, parts: &[&str]) -> PdfFile {
    let lines = file.text(0).unwrap();
    parts.iter().fold(open(file.bytes().to_vec()), |file, part| {
        let wanted: Vec<_> = part.split(' ').collect();
        let area = lines.iter().find_map(|line| {
            let words = line.words.windows(wanted.len());
            let mut same = words.filter(|words| words.iter().map(|word| word.text.as_str()).eq(wanted.iter().copied()));
            same.next().and_then(|words| words.iter().map(|word| word.bounds).reduce(|all, word| all.union(&word)))
        });
        let lines = vec![area.unwrap_or_else(|| panic!("{part} is not on the page"))];
        add(&file, color, AnnotationShape::Markup { style, lines, text: String::new() })
    })
}

fn excerpts(file: &PdfFile) -> Vec<String> {
    file.highlights().unwrap().into_iter().map(|highlight| highlight.excerpt).collect()
}

#[test]
fn only_what_has_words_is_listed() {
    let file = plain(&["Egrets follow cattle"]);
    assert!(file.highlights().unwrap().is_empty());
    let at = Point { x: 40.0, y: 40.0 };
    let rect = Rect { x: 40.0, y: 200.0, width: 80.0, height: 30.0 };
    let file = add(&file, InkColor::Blue, AnnotationShape::Note { at, text: "Wades at dawn".into() });
    let file = add(&file, InkColor::Blue, AnnotationShape::Ink { strokes: vec![vec![at, at]], width: 1.0 });
    let style = TextBoxStyle::default();
    let file = add(&file, InkColor::Blue, AnnotationShape::TextBox { rect, text: "Nest count".into(), style });
    let file = mark(&file, MarkupStyle::Highlight, InkColor::Yellow, &["follow cattle"]);

    let found = file.highlights().unwrap();
    let kinds: Vec<_> = found.iter().map(|highlight| (highlight.kind, highlight.excerpt.as_str())).collect();
    let expected = [
        (HighlightKind::StickyNote, "Wades at dawn"),
        (HighlightKind::TextBox, "Nest count"),
        (HighlightKind::Highlight, "follow cattle"),
    ];
    assert_eq!(kinds, expected);
    assert!(found.iter().all(|highlight| highlight.place == Place::Page(0)));
}

#[test]
fn a_highlight_over_several_lines_is_one_entry() {
    let file = paper(&[
        "Egrets follow cattle across",
        "wet meadows and pick off",
        "the insects they disturb.",
        "Herons hunt alone at dawn.",
    ]);
    let yellow = |file: &PdfFile, parts: &[&str]| mark(file, MarkupStyle::Highlight, InkColor::Yellow, parts);
    let file = yellow(&file, &["cattle across", "wet meadows and pick off", "the insects"]);
    let file = yellow(&file, &["Herons hunt"]);
    let file = yellow(&file, &["at dawn."]);
    let file = mark(&file, MarkupStyle::Underline, InkColor::Yellow, &["Egrets follow cattle across", "wet meadows"]);
    assert_eq!(file.annotations().unwrap().len(), 7);
    let expected = [
        "cattle across wet meadows and pick off the insects",
        "Herons hunt",
        "at dawn.",
        "Egrets follow cattle across wet meadows",
    ];
    assert_eq!(excerpts(&file), expected);
}

#[test]
fn separate_highlights_on_neighbouring_lines_stay_separate() {
    let file = paper(&["Egrets follow cattle across", "wet meadows and pick off", "the insects they disturb."]);
    // The next line in another colour, and then a line whose highlight stops short of its end.
    let file = mark(&file, MarkupStyle::Highlight, InkColor::Yellow, &["cattle across"]);
    let file = mark(&file, MarkupStyle::Highlight, InkColor::Green, &["wet meadows", "the insects"]);
    assert_eq!(excerpts(&file), ["cattle across", "wet meadows", "the insects"]);
}

#[test]
fn the_same_words_twice_are_two_entries_that_keep_their_names() {
    let file = mark(&plain(&["Egrets"]), MarkupStyle::Highlight, InkColor::Yellow, &["Egrets", "Egrets"]);
    let ids = |file: &PdfFile| file.highlights().unwrap().into_iter().map(|entry| entry.id).collect::<Vec<_>>();
    let before = ids(&file);
    assert_ne!(before[0], before[1]);
    let at = Point { x: 40.0, y: 40.0 };
    let after = ids(&add(&file, InkColor::Blue, AnnotationShape::Note { at, text: "New".into() }));
    assert_eq!(after[..2], before);
}

/// Without a text below it, a highlight says what its author wrote, or at least what it is.
#[test]
fn a_highlight_on_a_picture_has_no_words_of_its_own() {
    let note = |contents: &str| {
        dictionary! {
            "Type" => "Annot", "Subtype" => "Highlight", "Contents" => Object::string_literal(contents),
            "Rect" => vec![50.into(), 50.into(), 90.into(), 70.into()],
            "QuadPoints" => vec![50.into(), 70.into(), 90.into(), 70.into(), 50.into(), 50.into(), 90.into(), 50.into()],
        }
    };
    let page = || dictionary! { "Annots" => vec![Object::from(note("A comment")), note("").into()] };
    assert_eq!(excerpts(&document(&["Text"], page)), ["A comment", "Highlight"]);
}

/// Nobody has to type a password to read this file, but its owner does not want its text to be copied.
#[test]
fn files_that_forbid_copying_can_be_read() {
    let file = protected(&mark(&plain(&["Do not copy"]), MarkupStyle::Highlight, InkColor::Yellow, &["not copy"]));
    assert_eq!(excerpts(&file), ["not copy"]);
    assert!(!file.rights().can_copy);
}

fn protected(file: &PdfFile) -> PdfFile {
    let mut document = Document::load_mem(file.bytes()).unwrap();
    document.trailer.set("ID", vec![Object::string_literal("a"), Object::string_literal("a")]);
    let version = lopdf::EncryptionVersion::V2 {
        document: &document,
        owner_password: "owner",
        user_password: "",
        key_length: 128,
        permissions: lopdf::Permissions::PRINTABLE,
    };
    let state = lopdf::EncryptionState::try_from(version).unwrap();
    document.encrypt(&state).unwrap();
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    open(bytes)
}
