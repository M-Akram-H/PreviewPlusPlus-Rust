//! `ppp search`, and the book highlights of `ppp annotations` (Swift: DocumentCommandsTests.swift).

use lopdf::{Document, Object, Stream, dictionary};
use model::{
    book::{BookMark, MarkKind},
    pdf::InkColor,
};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    process::{Command, Output},
};
use storage::Store;
use tempfile::TempDir;
use zip::{ZipWriter, write::SimpleFileOptions};

/// A folder with documents, and another one for the app's data.
struct Desk {
    documents: TempDir,
    data: TempDir,
}

impl Desk {
    fn new() -> Self {
        Self { documents: tempfile::tempdir().unwrap(), data: tempfile::tempdir().unwrap() }
    }

    fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        fs::write(self.documents.path().join(name), content).unwrap();
    }

    fn run(&self, arguments: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ppp"));
        command.current_dir(&self.documents).args(arguments).env("PREVIEWPLUSPLUS_DATA", self.data.path());
        command.output().unwrap()
    }

    fn json(&self, arguments: &[&str]) -> Value {
        let output = self.run(arguments);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn found(&self, arguments: &[&str]) -> Vec<String> {
        self.json(arguments)["matches"].as_array().unwrap().iter().map(name).collect()
    }
}

/// The name of the file that something was found in.
fn name(entry: &Value) -> String {
    Path::new(entry["path"].as_str().unwrap()).file_name().unwrap().to_str().unwrap().to_owned()
}

/// One page per text.
fn pdf(texts: &[&str]) -> Vec<u8> {
    let mut document = Document::with_version("1.7");
    let root = document.new_object_id();
    let font = document.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
    let mut page = |text: &&str| -> Object {
        let content = format!("BT /F 20 Tf 50 500 Td ({text}) Tj ET").into_bytes();
        let content = document.add_object(Stream::new(dictionary! {}, content));
        document.add_object(dictionary! { "Type" => "Page", "Parent" => root, "Contents" => content }).into()
    };
    let pages: Vec<Object> = texts.iter().map(&mut page).collect();
    let pages = dictionary! {
        "Type" => "Pages",
        "Count" => pages.len() as i64,
        "Kids" => pages,
        "MediaBox" => vec![0.into(), 0.into(), 400.into(), 600.into()],
        "Resources" => dictionary! { "Font" => dictionary! { "F" => font } },
    };
    document.set_object(root, pages);
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    document.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}

/// The last chapter is missing from the file.
fn write_book(path: &Path, chapters: &[&str]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    let mut add = |name: &str, text: &str| {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    let container = r#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#;
    add("META-INF/container.xml", container);
    let entries = |entry: fn(usize) -> String| (0..=chapters.len()).map(entry).collect::<String>();
    let items = entries(|index| format!(r#"<item id="c{index}" href="{index}.xhtml"/>"#));
    let spine = entries(|index| format!(r#"<itemref idref="c{index}"/>"#));
    add("book.opf", &format!("<package><manifest>{items}</manifest><spine>{spine}</spine></package>"));
    for (index, text) in chapters.iter().enumerate() {
        add(&format!("{index}.xhtml"), &format!("<html><body><p>{text}</p></body></html>"));
    }
    zip.finish().unwrap();
}

#[test]
fn every_format_says_where_the_match_is() {
    let desk = Desk::new();
    desk.write("note.md", "First\nSecond\nThe Glowworm hides");
    desk.write("windows.txt", "one\r\nglowworm");
    desk.write("data.json", "{\n  \"animal\": \"glowworm\"\n}");
    desk.write("rich.rtf", r"{\rtf1 Title\par A glowworm}");
    desk.write("slides.pdf", pdf(&["Nothing here", "A glowworm on page two"]));
    write_book(&desk.documents.path().join("book.epub"), &["Nothing here", "A glowworm in chapter two"]);

    let report = desk.json(&["search", "glowworm"]);
    let found = |file: &str| {
        let matches = report["matches"].as_array().unwrap();
        let mut found = matches.iter().filter(|found| name(found) == file);
        let only = found.next().unwrap_or_else(|| panic!("{file} is missing")).clone();
        assert!(found.next().is_none());
        only
    };
    assert_eq!(report["matches"].as_array().unwrap().len(), 6);
    assert_eq!(found("note.md")["line"], 3);
    assert_eq!(found("note.md")["kind"], "markdown");
    assert_eq!(found("note.md")["snippet"], "First Second The Glowworm hides");
    assert_eq!(found("windows.txt")["line"], 2);
    assert_eq!(found("data.json")["line"], 2);
    assert_eq!(found("rich.rtf")["line"], 2);
    assert_eq!(found("slides.pdf")["page"], 2);
    assert!(found("slides.pdf").get("line").is_none());
    assert_eq!(found("book.epub")["chapter"], 2);
    assert_eq!(report["truncated"], false);
    // A chapter that cannot be read does not hide the others.
    assert_eq!(report["unreadable"].as_array().unwrap().len(), 1);
    assert!(report["unreadable"][0]["reason"].as_str().unwrap().starts_with("Chapter 3: "));
}

#[test]
fn words_match_across_a_line_break_but_not_inside_another_phrase() {
    let desk = Desk::new();
    desk.write("wrapped.md", "spaced\n   repetition");
    desk.write("joined.md", "spacedrepetition");
    desk.write("literal.txt", "a.b");
    desk.write("pattern.txt", "axb");
    assert_eq!(desk.found(&["search", " Spaced  repetition "]), ["wrapped.md"]);
    assert_eq!(desk.found(&["search", "a.b"]), ["literal.txt"]);
}

#[test]
fn too_many_matches_are_cut_off_and_said_so() {
    let desk = Desk::new();
    desk.write("a.md", "owl ".repeat(99));
    desk.write("b.md", "owl");
    desk.write("c.md", "no birds");
    // Exactly as many as fit is a complete answer.
    let report = desk.json(&["search", "owl"]);
    assert_eq!((report["matches"].as_array().unwrap().len(), &report["truncated"]), (100, &json!(false)));
    desk.write("b.md", "owl owl");
    let report = desk.json(&["search", "owl"]);
    assert_eq!((report["matches"].as_array().unwrap().len(), &report["truncated"]), (100, &json!(true)));
    // A single file narrows a search that was cut off.
    assert_eq!(desk.found(&["search", "owl", "b.md"]), ["b.md", "b.md"]);
}

#[test]
fn unreadable_files_are_reported_and_do_not_stop_the_search() {
    let desk = Desk::new();
    desk.write("broken.pdf", "not a pdf");
    desk.write("broken.epub", "not a book");
    desk.write("latin.txt", [0xFF, 0xFE, 0xFD]);
    desk.write("z.md", "owl");
    fs::create_dir(desk.documents.path().join("empty")).unwrap();

    let output = desk.run(&["search", "owl"]);
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["matches"].as_array().unwrap().iter().map(name).collect::<Vec<_>>(), ["z.md"]);
    let unreadable = report["unreadable"].as_array().unwrap();
    assert_eq!(unreadable.iter().map(name).collect::<Vec<_>>(), ["broken.epub", "broken.pdf", "latin.txt"]);
    assert!(String::from_utf8(output.stderr).unwrap().contains("latin.txt: The file is not text."));
}

#[test]
fn pages_and_pictures_without_text_are_counted_unless_recognised() {
    let desk = Desk::new();
    desk.write("scan.pdf", pdf(&["Some text", ""]));
    desk.write("photo.png", scan_of("GLOWWORM"));
    let plain = desk.json(&["search", "glowworm"]);
    assert_eq!(plain["matches"], json!([]));
    assert_eq!(plain["needsOCR"], json!({ "images": 1, "pdfPages": 1 }));

    let recognised = desk.run(&["search", "glowworm", "--ocr"]);
    if !ocr::is_available() {
        assert!(!recognised.status.success());
        assert!(String::from_utf8(recognised.stderr).unwrap().contains(&ocr::OcrError::NotInstalled.to_string()));
        return;
    }
    let recognised: Value = serde_json::from_slice(&recognised.stdout).unwrap();
    assert_eq!(recognised["matches"].as_array().unwrap().iter().map(name).collect::<Vec<_>>(), ["photo.png"]);
    assert_eq!(recognised["needsOCR"], json!({ "images": 0, "pdfPages": 0 }));
}

fn scan_of(text: &str) -> Vec<u8> {
    let page = pdf::PdfFile::open(std::sync::Arc::new(pdf(&[text]))).unwrap();
    page.render(0, pdf::RenderOptions { scale: 3.0, dark: false }).unwrap().to_png()
}

#[test]
fn book_highlights_come_from_the_app() {
    let desk = Desk::new();
    let book = library::real_path(desk.documents.path()).unwrap().join("Book.epub");
    write_book(&book, &["One"]);
    assert_eq!(desk.json(&["annotations", "Book.epub"]), json!([]));
    assert_eq!(fs::read_dir(&desk.data).unwrap().count(), 0, "looking created something");

    let mark = |chapter, quote: &str, kind, note: Option<&str>| BookMark {
        id: uuid::Uuid::new_v4(),
        chapter,
        start: "a".into(),
        end: "b".into(),
        quote: quote.into(),
        kind,
        color: InkColor::Yellow,
        note: note.map(Into::into),
        created: 0,
    };
    let store = Store::open(&storage::database(desk.data.path())).unwrap();
    let path = &library::path_text(&book);
    store.save_book_mark(path, &mark(2, " Quoted words ", MarkKind::Note, Some(" My thought "))).unwrap();
    store.save_book_mark(path, &mark(0, "Opening", MarkKind::Highlight, Some(" "))).unwrap();
    store.save_book_mark(path, &mark(1, "Read up to here", MarkKind::Bookmark, None)).unwrap();
    store.save_book_mark("/elsewhere.epub", &mark(0, "Elsewhere", MarkKind::Highlight, None)).unwrap();
    let expected = json!([
        { "chapter": 1, "type": "Highlight", "text": "Opening" },
        { "chapter": 3, "type": "Note", "text": "Quoted words", "note": "My thought" },
    ]);
    assert_eq!(desk.json(&["annotations", "Book.epub"]), expected);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&book, book.with_file_name("link.epub")).unwrap();
        assert_eq!(desk.json(&["annotations", "link.epub"]), expected);
    }
}

/// The tree would show it as an empty one.
#[cfg(unix)]
#[test]
fn folders_that_nobody_may_look_into_are_reported() {
    use std::os::unix::fs::PermissionsExt;
    let desk = Desk::new();
    let closed = desk.documents.path().join("closed");
    fs::create_dir(&closed).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o0)).unwrap();
    // The administrator can look into any folder.
    if fs::read_dir(&closed).is_err() {
        let unreadable = &desk.json(&["search", "owl"])["unreadable"];
        assert_eq!(unreadable.as_array().unwrap().iter().map(name).collect::<Vec<_>>(), ["closed"]);
    }
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
}
