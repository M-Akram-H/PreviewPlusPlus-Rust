use crate::support::{TestApp, request};
use axum::{
    body::Body,
    http::{Method, StatusCode, header},
};
use model::{
    file::{SaveText, SavedText, TextFile},
    link::{Alias, Graph, GraphPlaces, LinkedNote, Mention, NoteNames},
    markdown::{RenderRequest, RenderedNote},
    search::{FindOptions, FindRequest},
    settings::{LinkFormat, Settings},
};

#[tokio::test]
async fn saving_never_overwrites_someone_elses_change() {
    let app = TestApp::start().await;
    app.write("a.md", "first");
    let file: TextFile = app.get(&app.at("text?path=a.md")).await.json();
    let save = SaveText { text: "second".into(), base: Some(file.version) };
    let version = app.put(&app.at("text?path=a.md"), &save).await.json::<SavedText>().version;

    app.write("a.md", "changed in vim");
    let stale = SaveText { text: "third".into(), base: Some(version) };
    assert_eq!(app.put(&app.at("text?path=a.md"), &stale).await.status, StatusCode::CONFLICT);
    assert_eq!(app.read("a.md"), "changed in vim");
}

#[tokio::test]
async fn links_lead_somewhere_and_back() {
    let app = TestApp::start().await;
    app.write("Vectors.md", "# Vectors");
    app.write("deep/Matrices.md", "See [[Vectors]].");
    let mentions: Vec<Mention> = app.get(&app.at("backlinks?path=Vectors.md")).await.json();
    assert_eq!((mentions[0].path.as_str(), mentions[0].line), ("deep/Matrices.md", 0));
    let graph: Graph = app.get(&app.at("graph")).await.json();
    assert_eq!((graph.nodes.len(), graph.edges.len()), (2, 1));

    let request =
        RenderRequest { path: "deep/Matrices.md".into(), text: "[[Vectors]] [[Nowhere]]".into(), is_block: false };
    let note: RenderedNote = app.post(&app.at("render"), &request).await.json();
    assert!(note.html.contains("data-path=\"Vectors.md\"") && note.html.contains("class=\"missing\""), "{}", note.html);
}

#[tokio::test]
async fn the_graph_looks_the_same_the_next_time() {
    let app = TestApp::start().await;
    app.write("Vectors.md", "[[Matrices]]");
    let graph: Graph = app.get(&app.at("graph")).await.json();
    assert_eq!(graph.missing.len(), 1);

    let empty: GraphPlaces = app.get(&app.at("graph/places")).await.json();
    assert!(empty.is_empty());
    let places = GraphPlaces::from([("Vectors.md".to_owned(), (12.5, -40.0))]);
    assert!(app.put(&app.at("graph/places"), &places).await.status.is_success());
    let kept: GraphPlaces = app.get(&app.at("graph/places")).await.json();
    assert_eq!(kept, places);
}

#[tokio::test]
async fn words_are_found_in_text_that_is_not_saved_yet() {
    let app = TestApp::start().await;
    let find = async |query: &str, options| {
        let request = FindRequest { text: "Été one, two\nOne".into(), query: query.into(), options };
        app.post(&app.at("find"), &request).await
    };
    let found: Vec<std::ops::Range<usize>> = find("one", FindOptions::default()).await.json();
    assert_eq!(found, [6..9, 15..18]);
    let pattern = FindOptions { regex: true, ..Default::default() };
    assert_eq!(find("(", pattern).await.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn notes_show_other_notes_as_they_are_now() {
    let app = TestApp::start().await;
    app.write("a/Part.md", "---\naliases: [Piece]\n---\n# Part\nWords ^one\n\n[near](Near.md)");
    app.write("a/Near.md", "Near");
    let html = async |text: &str, is_block| {
        let request = RenderRequest { path: "Home.md".into(), text: text.into(), is_block };
        app.post(&app.at("render"), &request).await.json::<RenderedNote>().html
    };
    let shown = html("![[Piece]]", true).await;
    assert!(shown.contains("class=\"note-embed\"") && shown.contains("data-path=\"a/Near.md\""), "{shown}");
    assert!(!html("![[Part#^one]]", false).await.contains("near"));
    // The words of the editor count, not those on the disk.
    app.write("Home.md", "# Old\nold");
    let own = html("![[#New]]\n\n# New\nfresh", false).await;
    assert_eq!(own.matches("fresh").count(), 2, "{own}");
    app.write("a/Part.md", "Changed");
    assert!(html("![[Part]]", true).await.contains("Changed"));
    assert!(!html("![[../../secret.md]]", true).await.contains("note-embed"));
}

#[tokio::test]
async fn a_note_becomes_slides() {
    let app = TestApp::start().await;
    app.write("Part.md", "words of the part");
    let text = "---\ntags: [x]\n---\n# Talk\n\n## One\n![[Part]]\n\n## Two\n- [ ] $x$\n";
    let request = RenderRequest { path: "Talk.md".into(), text: text.into(), is_block: false };
    let slides: Vec<String> = app.post(&app.at("slides"), &request).await.json();
    assert_eq!(slides.len(), 3, "{slides:?}");
    assert!(slides[0].contains("Talk") && !slides[0].contains("tags"));
    assert!(slides[1].contains("words of the part"), "{}", slides[1]);
}

#[tokio::test]
async fn sound_comes_in_the_parts_that_a_player_asks_for() {
    let app = TestApp::start().await;
    app.write("a.mp3", "0123456789");
    let part = async |range: &str| {
        let asked = request(Method::GET, &app.at("raw?path=a.mp3")).header(header::RANGE, range);
        app.send(asked.body(Body::empty()).unwrap()).await
    };
    let middle = part("bytes=2-4").await;
    assert_eq!((middle.status, middle.body.as_slice()), (StatusCode::PARTIAL_CONTENT, b"234".as_slice()));
    assert_eq!(middle.header(header::CONTENT_RANGE), "bytes 2-4/10");
    assert_eq!(part("bytes=10-").await.status, StatusCode::RANGE_NOT_SATISFIABLE);
    let whole = app.get(&app.at("raw?path=a.mp3")).await;
    assert_eq!((whole.status, whole.body.len()), (StatusCode::OK, 10));
    assert_eq!((whole.header(header::CONTENT_TYPE), whole.header(header::ACCEPT_RANGES)), ("audio/mpeg", "bytes"));
    assert_eq!(app.get(&app.at("raw?path=../b.mp3")).await.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn links_to_files_are_written_as_the_settings_say() {
    let app = TestApp::start().await;
    app.write("a/Note.md", "");
    app.write("b/Letter.docx", "x");
    app.write("b/song.mp3", "x");
    let links = async || {
        let files = ["b/Letter.docx", "b/song.mp3"];
        app.post(&app.at("links-to?path=a/Note.md"), &files).await.json::<Vec<String>>()
    };
    assert_eq!(links().await, ["[[Letter.docx]]", "![[song.mp3]]"]);
    let mut settings: Settings = app.get("/api/settings").await.json();
    settings.notes.link_format = LinkFormat::Markdown;
    app.put("/api/settings", &settings).await;
    assert_eq!(links().await, ["[Letter](../b/Letter.docx)", "![song](../b/song.mp3)"]);
}

#[tokio::test]
async fn a_link_that_is_being_written_knows_what_it_can_lead_to() {
    let app = TestApp::start().await;
    app.write("a/Part.md", "---\naliases: [Piece]\n---\n# Part\n#exam #Exam\n\n## Über *uns*");
    app.write("b.md", "#work");
    app.write("Slides.pdf", "");
    let names: NoteNames = app.get(&app.at("names")).await.json();
    assert_eq!(names.aliases, [Alias { name: "Piece".into(), path: "a/Part.md".into() }]);
    assert_eq!(names.tags.iter().map(|tag| tag.name.as_str()).collect::<Vec<_>>(), ["exam", "work"]);
    let linked = async |name: &str| {
        app.get(&app.at(&format!("linked?target={name}&wiki=true&from=b.md"))).await.json::<Option<LinkedNote>>()
    };
    let note = linked("piece").await.unwrap();
    assert_eq!((note.path.as_str(), note.file.text.contains("#exam")), ("a/Part.md", true));
    assert_eq!(note.headings.iter().map(|heading| heading.title.as_str()).collect::<Vec<_>>(), ["Part", "Über uns"]);
    assert_eq!((linked("Slides.pdf").await, linked("Missing").await), (None, None));
}
