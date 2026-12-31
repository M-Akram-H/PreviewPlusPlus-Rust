//! The list of all highlights and notes of a workspace (Swift: WorkspaceHighlightsTests.swift).

use crate::support::TestApp;
use model::{
    book::{BookMark, MarkKind},
    highlights::{Highlight, HighlightKind, HighlightPart, HighlightedFile},
    pdf::{AnnotationShape, InkColor, PageStyle, PdfEdit, PdfEditRequest, PdfInfo, Point},
    search::Place,
    workspace::Workspace,
};
use pdf::PdfFile;
use serde_json::json;
use std::{
    fs,
    io::{Cursor, Write},
    sync::Arc,
};
use uuid::Uuid;
use zip::{ZipWriter, write::SimpleFileOptions};

/// A PDF of three pages with sticky notes.
fn paper(notes: &[(usize, &str)]) -> Vec<u8> {
    let mut bytes = pdf::create::blank(PageStyle::Blank).unwrap();
    let mut change = |edit: PdfEdit| {
        let file = PdfFile::open(Arc::new(std::mem::take(&mut bytes))).unwrap();
        bytes = pdf::edit::apply(&file, &edit, None).unwrap();
    };
    for at in 1..3 {
        change(PdfEdit::InsertPage { at, style: PageStyle::Blank });
    }
    for (index, (page, text)) in notes.iter().enumerate() {
        let shape = AnnotationShape::Note { at: Point { x: 40.0, y: 40.0 }, text: (*text).to_owned() };
        change(PdfEdit::AddAnnotation { id: index.to_string(), page: *page, color: InkColor::Yellow, shape });
    }
    bytes
}

/// A book whose list of contents names only the second chapter.
fn book() -> Vec<u8> {
    let page = "<html><body><p>Text</p></body></html>";
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in [
        ("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="b.opf"/></rootfiles></container>"#),
        (
            "b.opf",
            r#"<package><manifest><item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/>
            <item id="nav" href="nav.xhtml" properties="nav"/></manifest>
            <spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#,
        ),
        (
            "nav.xhtml",
            r#"<html><body><nav epub:type="toc"><ol><li><a href="b.xhtml">The Heron</a></li></ol></nav></body></html>"#,
        ),
        ("a.xhtml", page),
        ("b.xhtml", page),
    ] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

async fn quote(app: &TestApp, path: &str, chapter: usize, quote: &str) -> Uuid {
    remember(app, path, chapter, quote, MarkKind::Highlight).await
}

async fn remember(app: &TestApp, path: &str, chapter: usize, quote: &str, kind: MarkKind) -> Uuid {
    let mark = BookMark {
        id: Uuid::new_v4(),
        chapter,
        start: "a".into(),
        end: "b".into(),
        quote: quote.into(),
        kind,
        color: InkColor::Green,
        note: None,
        created: chapter as i64,
    };
    app.put(&app.at(&format!("book/marks?path={path}")), &mark).await;
    mark.id
}

/// All parts of the list.
async fn listed(app: &TestApp) -> HighlightPart {
    let mut all = HighlightPart { next: Some(0), ..Default::default() };
    while let Some(from) = all.next {
        let part: HighlightPart = app.get(&app.at(&format!("highlights?from={from}"))).await.json();
        all.files.extend(part.files);
        all.skipped += part.skipped;
        all.next = part.next;
    }
    all
}

fn words(list: &HighlightPart) -> Vec<&str> {
    list.files.iter().flat_map(|file| &file.highlights).map(|highlight| highlight.excerpt.as_str()).collect()
}

#[tokio::test]
async fn pdfs_and_books_are_listed_by_file() {
    let app = TestApp::start().await;
    app.write("Herons.pdf", paper(&[(0, "Wades at dawn"), (2, "Nest count")]));
    app.write("Empty.pdf", paper(&[]));
    app.write("Broken.pdf", "not a pdf");
    app.write("Note.md", "Wades");
    app.write("More/Atlas.epub", book());
    let mark = quote(&app, "More/Atlas.epub", 1, "Coastal range").await;
    quote(&app, "More/Atlas.epub", 0, "Before").await;

    let list = listed(&app).await;
    let paths: Vec<_> = list.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["More/Atlas.epub", "Herons.pdf"]);
    assert_eq!(words(&list), ["Before", "Coastal range", "Wades at dawn", "Nest count"]);
    assert_eq!(list.skipped, 1);
    let HighlightedFile { highlights, can_copy: true, .. } = &list.files[0] else { panic!("books can be copied") };
    let names: Vec<_> =
        highlights.iter().map(|Highlight { place, chapter, .. }| (*place, chapter.as_deref())).collect();
    assert_eq!(names, [(Place::Chapter(0), None), (Place::Chapter(1), Some("The Heron"))]);
    assert_eq!(highlights[1].mark, Some(mark));
    let places: Vec<_> = list.files[1].highlights.iter().map(|highlight| highlight.place).collect();
    assert_eq!(places, [Place::Page(0), Place::Page(2)]);
}

#[tokio::test]
async fn bookmarks_come_before_highlights() {
    let app = TestApp::start().await;
    app.write("Atlas.epub", book());
    app.write("Herons.pdf", paper(&[(0, "First"), (2, "Third")]));
    quote(&app, "Atlas.epub", 0, "Quoted").await;
    remember(&app, "Atlas.epub", 1, "Read up to here", MarkKind::Bookmark).await;
    let version = app.get(&app.at("pdf/info?path=Herons.pdf")).await.json::<PdfInfo>().version;
    let change = PdfEditRequest { base: version, edit: PdfEdit::Bookmark { page: 1, is_on: true } };
    let edited = app.post(&app.at("pdf/edit?path=Herons.pdf"), &change).await;
    assert_eq!(edited.status, axum::http::StatusCode::OK);

    let list = listed(&app).await;
    let kinds = |file: usize| list.files[file].highlights.iter().map(|one| one.kind).collect::<Vec<_>>();
    assert_eq!(kinds(0), [HighlightKind::Bookmark, HighlightKind::Highlight]);
    assert_eq!(kinds(1)[0], HighlightKind::Bookmark);
    assert_eq!((list.files[1].highlights[0].place, kinds(1).len()), (Place::Page(1), 3));
}

#[tokio::test]
async fn a_changed_file_is_read_again_and_keeps_its_names() {
    let app = TestApp::start().await;
    app.write("Herons.pdf", paper(&[(0, "First")]));
    let before = listed(&app).await;
    app.write("Herons.pdf", paper(&[(0, "First"), (1, "Second")]));
    let after = listed(&app).await;
    assert_eq!(words(&after), ["First", "Second"]);
    assert_eq!(after.files[0].highlights[0].id, before.files[0].highlights[0].id);
    fs::remove_file(app.documents.join("Herons.pdf")).unwrap();
    assert_eq!(listed(&app).await, HighlightPart::default());
}

/// Only what is remembered can answer once the file cannot be read any more. Its size and date are the same.
#[tokio::test]
async fn an_unchanged_file_is_not_read_again() {
    let app = TestApp::start().await;
    let path = app.documents.join("Herons.pdf");
    app.write("Herons.pdf", paper(&[(0, "Cached")]));
    assert_eq!(words(&listed(&app).await), ["Cached"]);
    let (length, date) = fs::metadata(&path).map(|file| (file.len(), file.modified().unwrap())).unwrap();
    app.write("Herons.pdf", vec![0; length as usize]);
    fs::File::options().write(true).open(&path).unwrap().set_modified(date).unwrap();
    assert_eq!(words(&listed(&app).await), ["Cached"]);
}

#[tokio::test]
async fn a_group_lists_only_its_files_and_a_pod_belongs_to_the_workspace() {
    let mut app = TestApp::start().await;
    app.write("Birds/Herons.pdf", paper(&[(0, "In the group")]));
    app.write("Birds/Owls.pdf", paper(&[(0, "Not in the group")]));
    app.write("Elsewhere/Swifts.pdf", paper(&[(0, "In a Pod")]));
    let new = json!({ "name": "Birds", "root": app.absolute("Birds"), "color": "sage" });
    app.workspace = app.post("/api/workspaces", &new).await.json();
    let pod = json!({ "folder": app.absolute("Elsewhere"), "is_trusted": true });
    app.post(&app.at("pods"), &pod).await.json::<model::pod::Pod>();
    let list = listed(&app).await;
    assert_eq!(words(&list), ["In the group", "Not in the group", "In a Pod"]);
    assert_eq!(list.files[2].path, app.absolute("Elsewhere/Swifts.pdf"));

    let files = [app.absolute("Birds/Herons.pdf")];
    let new = json!({ "name": "Waders", "parent": app.workspace.id, "color": "sage", "files": files });
    app.workspace = app.post("/api/groups", &new).await.json::<Workspace>();
    assert_eq!(words(&listed(&app).await), ["In the group"]);
}

#[cfg(unix)]
#[tokio::test]
async fn links_neither_repeat_a_file_nor_lead_outside() {
    use std::os::unix::fs::symlink;
    let mut app = TestApp::start().await;
    app.write("Birds/Herons.pdf", paper(&[(0, "Trusted")]));
    app.write("Private.pdf", paper(&[(0, "Private")]));
    symlink(app.documents.join("Birds/Herons.pdf"), app.documents.join("Birds/Same.pdf")).unwrap();
    symlink(app.documents.join("Private.pdf"), app.documents.join("Birds/Outside.pdf")).unwrap();
    let new = json!({ "name": "Birds", "root": app.absolute("Birds"), "color": "sage" });
    app.workspace = app.post("/api/workspaces", &new).await.json();
    assert_eq!(words(&listed(&app).await), ["Trusted"]);
}
