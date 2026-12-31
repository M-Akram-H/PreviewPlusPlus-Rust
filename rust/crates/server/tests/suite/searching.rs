//! Searching in all files, step by step (Swift: WorkspaceContentSearchTests.swift).

use crate::support::{TestApp, wanted};
use model::{
    document::DocumentKind,
    pdf::{Rect, TextLine, Word},
    search::{Place, Scan, SearchHit, SearchResults, SearchStage},
};
use std::fmt::Write;

/// A PDF with these words on its pages. A page without them is as good as a scan.
fn paper(pages: &[&str]) -> Vec<u8> {
    let kids = (0..pages.len()).map(|page| format!("{} 0 R", 4 + 2 * page)).collect::<Vec<_>>().join(" ");
    let mut objects = vec![
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        format!("<</Type/Pages/Count {}/Kids[{kids}]>>", pages.len()),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_owned(),
    ];
    for (index, words) in pages.iter().enumerate() {
        let content = format!("BT /F 20 Tf 50 500 Td ({words}) Tj ET");
        objects.push(format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Resources<</Font<</F 3 0 R>>>>/Contents {} 0 R>>",
            5 + 2 * index
        ));
        objects.push(format!("<</Length {}>>stream\n{content}\nendstream", content.len()));
    }
    let mut file = "%PDF-1.4\n".to_owned();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for (index, object) in objects.iter().enumerate() {
        writeln!(table, "{:010} 00000 n ", file.len()).unwrap();
        writeln!(file, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }
    let start = file.len();
    write!(file, "{table}trailer<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF", objects.len() + 1).unwrap();
    file.into_bytes()
}

/// What the search box asks for, one step after the other. Files with scans come last.
async fn search(app: &TestApp, query: &str) -> (Vec<SearchHit>, Vec<Scan>) {
    let (mut hits, mut scans) = (Vec::new(), Vec::new());
    for stage in SearchStage::all(None) {
        let mut from = Some(0);
        while let Some(at) = from {
            let request = model::search::SearchRequest { from: at, ..wanted(query, stage.clone()) };
            let found: SearchResults = app.post(&app.at("search"), &request).await.json();
            hits.extend(found.hits);
            scans.extend(found.scans);
            assert!(found.next.is_none_or(|next| next > at), "it always goes on");
            from = found.next;
        }
    }
    (hits, scans)
}

/// Pretends that somebody has read a scan.
fn recognise(app: &TestApp, path: &str, page: usize, words: &str) {
    let version = library::version_of(&std::fs::read(app.documents.join(path)).unwrap());
    let word = |text: &str| Word { text: text.into(), bounds: Rect::default() };
    let lines = [TextLine { words: words.split(' ').map(word).collect() }];
    let folder = app.documents.with_file_name("data").join("ocr").join(version.0);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("{page}.json")), serde_json::to_vec(&lines).unwrap()).unwrap();
}

/// Swift: testScannedPagesWaitForEveryOtherFileAndKeepTheirMatchNumbers
#[tokio::test]
async fn scanned_pages_wait_for_every_other_file() {
    let app = TestApp::start().await;
    let words = "Local invoice 42";
    app.write("A.pdf", paper(&["", ""]));
    app.write("B.pdf", paper(&[words, "", words]));
    app.write("C.pdf", paper(&[words]));
    let place = |hit: &SearchHit| (hit.path.clone(), hit.place);
    let page = |path: &str, page: usize| (path.to_owned(), Some(Place::Page(page)));

    let (hits, scans) = search(&app, "invoice").await;
    assert_eq!(hits.iter().map(place).collect::<Vec<_>>(), [page("B.pdf", 0), page("B.pdf", 2), page("C.pdf", 0)]);
    let stages = SearchStage::of_scans(scans);
    let scan = |path: &str, page: usize| SearchStage::Scan(Scan { path: path.to_owned(), page });
    assert_eq!(stages, [scan("B.pdf", 1), scan("A.pdf", 0), scan("A.pdf", 1)]);

    // Everything is known now, so the files come in their usual order.
    for (path, page) in [("A.pdf", 0), ("A.pdf", 1), ("B.pdf", 1)] {
        recognise(&app, path, page, words);
    }
    let (hits, scans) = search(&app, "invoice").await;
    let all = [("A.pdf", 0), ("A.pdf", 1), ("B.pdf", 0), ("B.pdf", 1), ("B.pdf", 2), ("C.pdf", 0)];
    assert_eq!(hits.iter().map(place).collect::<Vec<_>>(), all.map(|(path, at)| page(path, at)));
    assert_eq!(scans, []);
}

/// Swift: DocumentTextRecognitionTests.testChangedFileIsReadAgainAlsoThroughASymlink
#[tokio::test]
async fn a_changed_file_is_searched_again() {
    let app = TestApp::start().await;
    for words in ["The heron wades", "The egret hunts"] {
        app.write("Book.pdf", paper(&[words]));
        for query in ["heron", "egret"] {
            let found = app.find(query, SearchStage::Texts(DocumentKind::Pdf)).await;
            assert_eq!(!found.hits.is_empty(), words.contains(query), "{query} in {words}");
        }
    }
}

#[tokio::test]
async fn the_words_in_programs_and_rich_text_are_found() {
    let app = TestApp::start().await;
    app.write("main.py", "print('heron')\n");
    app.write("Letter.rtf", r"{\rtf1\ansi A heron.}");
    app.write("birds.json", r#"{ "name": "heron" }"#);
    let (hits, _) = search(&app, "heron").await;
    let paths: Vec<_> = hits.iter().map(|hit| hit.path.as_str()).collect();
    assert_eq!(paths, ["Letter.rtf", "birds.json", "main.py"]);
}

#[tokio::test]
async fn words_are_found_in_every_file_of_the_computer() {
    let app = TestApp::start().await;
    app.write("Trips/2026/Lake.md", "First\nWe saw a heron\n");
    app.write("Birds.pdf", paper(&["", "A heron again"]));
    app.write("Heron.md", "");
    let (mut hits, mut stages) = (Vec::new(), SearchStage::all(None));
    // More of the same kind may still come, but this few files take one turn.
    for stage in stages.drain(..) {
        let found: SearchResults = app.post("/api/computer", &wanted("heron", stage)).await.json();
        assert_eq!((found.next, found.scans.len()), (None, 0), "nobody waits for scans of a whole computer");
        hits.extend(found.hits);
    }
    let found: Vec<_> = hits.iter().map(|hit| (hit.path.clone(), hit.is_name, hit.place)).collect();
    let expected = [
        (app.absolute("Heron.md"), true, None),
        (app.absolute("Trips/2026/Lake.md"), false, Some(Place::Line(1))),
        (app.absolute("Birds.pdf"), false, Some(Place::Page(1))),
    ];
    assert_eq!(found, expected);
}

#[tokio::test]
async fn the_find_bar_knows_where_the_words_are() {
    let app = TestApp::start().await;
    app.write("B.pdf", paper(&["One heron and another heron", "", "An egret"]));
    let found: model::pdf::PageMatches = app.get(&app.at("pdf/search?path=B.pdf&query=HERON")).await.json();
    assert_eq!(found.matches.iter().map(|hit| hit.page).collect::<Vec<_>>(), [0, 0]);
    assert!(found.matches[0].bounds.x < found.matches[1].bounds.x);
    assert_eq!(found.scans, [1]);
}
