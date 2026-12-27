//! Folders from outside a workspace that it may search and link into.
//!
//! Swift: WorkspacePodTests.swift, WorkspacePodSessionTests.swift

use crate::support::{TestApp, wanted};
use axum::http::StatusCode;
use model::{
    document::DocumentKind,
    file::{FileEntry, FileNode, Pasted},
    link::{Graph, LinkTarget},
    markdown::RenderedNote,
    pod::{NewPod, Pod},
    search::{SearchResults, SearchStage},
    workspace::Workspace,
};
use serde_json::json;
use std::fs;

const DUNE: &str = "Books/Fiction/Dune #1 é.pdf";
const LINK: &str = "/Books/Fiction/Dune%20%231%20%C3%A9.pdf#page=2";

/// The workspace “Notes”, with the folder “Books” beside it.
async fn with_books() -> TestApp {
    let mut app = TestApp::start().await;
    app.write(DUNE, "x");
    app.write("Books/Tools.zip", "x");
    app.write("Books/Guide.md", "Sandworms. [[Dune]] ![[Cover.png]]");
    app.write("Books/Cover.png", "");
    app.write("Books 2/Other.pdf", "x");
    app.write("Private.pdf", "x");
    app.write("Private.md", "x");
    app.write("Notes/Note.md", format!("[a]({LINK}) [b](/Books/Missing.pdf)"));
    let new = json!({ "name": "Notes", "root": app.absolute("Notes"), "color": "sage" });
    app.workspace = app.post("/api/workspaces", &new).await.json();
    app
}

fn trusted(folder: String) -> NewPod {
    NewPod { folder, replaces: None, is_trusted: true }
}

async fn with_pod() -> TestApp {
    let app = with_books().await;
    let pod: Pod = app.post(&app.at("pods"), &trusted(app.absolute("Books"))).await.json();
    assert_eq!((pod.name.as_str(), pod.folder), ("Books", app.absolute("Books")));
    app
}

async fn pods(app: &TestApp) -> Vec<Pod> {
    let workspaces: Vec<Workspace> = app.get("/api/workspaces").await.json();
    workspaces.into_iter().find(|workspace| workspace.id == app.workspace.id).unwrap().pods
}

async fn leads_to(app: &TestApp, target: &str, wiki: bool, from: &str) -> Option<String> {
    let encoded =
        |text: &str| percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC).to_string();
    let address = format!("resolve?target={}&wiki={wiki}&from={}", encoded(target), encoded(from));
    app.get(&app.at(&address)).await.json::<LinkTarget>().path
}

async fn tree(app: &TestApp) -> Vec<FileNode> {
    app.get(&app.at("tree")).await.json()
}

#[tokio::test]
async fn a_pod_is_only_added_once_it_is_trusted() {
    let app = with_books().await;
    let asked = NewPod { is_trusted: false, ..trusted(app.absolute("Books")) };
    assert_eq!(app.post(&app.at("pods"), &asked).await.json::<Pod>().name, "Books");
    assert!(pods(&app).await.is_empty());
    assert_eq!(leads_to(&app, LINK, false, "Note.md").await, None);

    app.post(&app.at("pods"), &NewPod { is_trusted: true, ..asked }).await.json::<Pod>();
    assert_eq!(pods(&app).await.len(), 1);
    assert_eq!(leads_to(&app, LINK, false, "Note.md").await, Some(app.absolute(DUNE)));
}

#[tokio::test]
async fn folders_never_belong_to_two_places() {
    let app = with_pod().await;
    app.write("Notes/Sub/a.md", "");
    app.write("Books 3/Books/b.md", "");
    let refused = async |folder: &str| {
        let answer = app.post(&app.at("pods"), &trusted(app.absolute(folder))).await;
        assert_eq!(answer.status, StatusCode::BAD_REQUEST);
        answer.text()
    };
    assert!(refused("Notes/Sub").await.contains("already in the workspace"));
    assert!(refused("Books/Fiction").await.contains("overlaps the Pod “Books”"));
    let whole = app.post(&app.at("pods"), &trusted(app.documents.display().to_string())).await;
    assert!(whole.text().contains("contains the workspace"), "{}", whole.text());

    // The second one with this name gets a number.
    let pod: Pod = app.post(&app.at("pods"), &trusted(app.absolute("Books 3/Books"))).await.json();
    assert_eq!(pod.name, "Books 2");

    let elsewhere = format!("/api/workspaces/{}", app.workspace.id);
    let answer = app.patch(&elsewhere, &json!({ "root": app.absolute("Books/Fiction") })).await;
    assert!(answer.text().contains("Remove the Pod first"), "{}", answer.text());
}

#[tokio::test]
async fn links_reach_a_pod_only_by_its_name() {
    let app = with_pod().await;
    for reached in [LINK, "/books/Fiction/Dune%20%231%20%C3%A9.pdf"] {
        assert_eq!(leads_to(&app, reached, false, "Note.md").await, Some(app.absolute(DUNE)), "{reached}");
    }
    let absolute = app.absolute(DUNE).replace('#', "%23");
    for blocked in [
        "/Books",
        "/Books/",
        "/Books/Fiction",
        "/Books/Missing.pdf",
        "/Books/Dune%20%231%20%C3%A9.pdf",
        "/Books/Tools.zip",
        "/Books/../Private.pdf",
        "/Books/%2E%2E/Private.pdf",
        "/Books/../Books%202/Other.pdf",
        "/Books%202/Other.pdf",
        "../Books/Fiction/Dune%20%231%20%C3%A9.pdf",
        absolute.as_str(),
        "C:/Books/Fiction/Dune.pdf",
    ] {
        assert_eq!(leads_to(&app, blocked, false, "Note.md").await, None, "{blocked}");
    }
    assert_eq!(leads_to(&app, "Dune #1 é", true, "Note.md").await, None);

    // Only the link that really is missing counts as such.
    let graph: Graph = app.get(&app.at("graph")).await.json();
    assert_eq!(graph.missing.len(), 1);

    // The workspace's own file comes first.
    app.write("Notes/Books/Fiction/Dune #1 é.pdf", "own");
    app.post(&app.at("pods"), &NewPod { replaces: Some("Books".into()), ..trusted(app.absolute("Books")) }).await;
    assert_eq!(leads_to(&app, LINK, false, "Note.md").await.as_deref(), Some(DUNE));
}

#[cfg(unix)]
#[tokio::test]
async fn nothing_leads_out_of_a_pod() {
    let app = with_pod().await;
    for (link, target) in [("Alias.md", "Private.md"), ("Shelf", "Books 2")] {
        std::os::unix::fs::symlink(app.documents.join(target), app.documents.join("Books").join(link)).unwrap();
    }
    for blocked in ["/Books/Alias.md", "/Books/Shelf/Other.pdf"] {
        assert_eq!(leads_to(&app, blocked, false, "Note.md").await, None, "{blocked}");
    }
    let request = json!({ "path": app.absolute("Books/Guide.md"), "text": "[a](Alias.md)" });
    let note: RenderedNote = app.post(&app.at("render"), &request).await.json();
    assert!(note.links[0].problem.as_ref().unwrap().contains("can only link to other files in it"));
    let shown = format!("{:?}", tree(&app).await);
    assert!(!shown.contains("Alias.md") && !shown.contains("Other.pdf"), "{shown}");
}

#[tokio::test]
async fn files_in_a_pod_link_only_to_each_other() {
    let app = with_pod().await;
    app.write("Books/Fiction/Notes.md", "");
    app.write("Notes/Private.md", "");
    let from = app.absolute("Books/Fiction/Notes.md");
    let (dune, guide) = (app.absolute(DUNE), app.absolute("Books/Guide.md"));
    for (target, wiki, reached) in [
        ("Dune%20%231%20%C3%A9.pdf", false, Some(dune.clone())),
        ("../Guide.md", false, Some(guide)),
        (LINK, false, Some(dune)),
        ("../../Private.md", false, None),
        ("/Note.md", false, None),
        ("Note", true, None),
        ("Guide", true, None),
        ("Cover.png", true, Some(app.absolute("Books/Cover.png"))),
    ] {
        assert_eq!(leads_to(&app, target, wiki, &from).await, reached, "{target}");
    }

    // A window that knows nothing about the Pod keeps to the same rule.
    let solo: Workspace = app.post("/api/solo", &json!({ "files": [from] })).await.json();
    let address = |target: &str| format!("/api/workspaces/{}/resolve?target={target}&wiki=false&from={from}", solo.id);
    let inside = app.get(&address("..%2FGuide.md")).await.json::<LinkTarget>().path;
    assert_eq!(inside, Some(app.absolute("Books/Guide.md")));
    let guide = format!("/api/workspaces/{}/text?path={}", solo.id, inside.unwrap());
    assert_eq!(app.get(&guide).await.status, StatusCode::OK);
    assert_eq!(app.get(&address("..%2F..%2FPrivate.md")).await.json::<LinkTarget>().path, None);
}

#[tokio::test]
async fn links_say_why_they_lead_nowhere() {
    let app = with_pod().await;
    let render = async |path: &str, text: &str| {
        let note: RenderedNote = app.post(&app.at("render"), &json!({ "path": path, "text": text })).await.json();
        note.links[0].problem.clone()
    };
    let inside = app.absolute("Books/Guide.md");
    let problem = async |path: &str, text: &str| render(path, text).await.unwrap_or_default();
    assert_eq!(problem(&inside, "[[Dune]]").await, "Wikilinks don’t work in files from a Pod.");
    assert_eq!(
        problem(&inside, "[a](../Private.md)").await,
        "Files in the Pod “Books” can only link to other files in it."
    );
    assert_eq!(problem(&inside, "[a](Gone.md)").await, "No file named “Gone.md” was found.");
    assert_eq!(problem("Note.md", "[a](/Books/Gone.epub)").await, "No file named “/Books/Gone.epub” was found.");
    assert_eq!(render("Note.md", "[[A new idea]]").await, None, "following it offers to write the note");
}

#[tokio::test]
async fn a_pod_is_listed_and_searched_like_a_folder() {
    let app = with_pod().await;
    // It was added on its own before.
    let listed = json!({ "files": [app.absolute("Books/Guide.md"), app.absolute("Private.md")] });
    app.put(&app.at("listed"), &listed).await.json::<Workspace>();
    let nodes = tree(&app).await;
    let names: Vec<&str> = nodes.iter().map(|node| node.name.as_str()).collect();
    assert_eq!(names, ["Note.md", "Private.md", "Books"]);
    let books = &nodes[2];
    assert_eq!(books.path, app.absolute("Books"));
    let FileEntry::Folder { children } = &books.entry else { panic!("{books:?}") };
    assert_eq!(children[0].path, app.absolute("Books/Fiction"));

    let search = wanted("sandworms", SearchStage::Texts(DocumentKind::Markdown));
    let found: SearchResults = app.post(&app.at("search"), &search).await.json();
    let paths: Vec<&str> = found.hits.iter().map(|hit| hit.path.as_str()).collect();
    assert_eq!(paths, [app.absolute("Books/Guide.md")]);

    let text = app.get(&app.at(&format!("text?path={}", app.absolute("Books/Guide.md")))).await;
    assert_eq!(text.status, StatusCode::OK);
}

#[tokio::test]
async fn a_missing_folder_gets_another_one() {
    let app = with_pod().await;
    fs::rename(app.documents.join("Books"), app.documents.join("Shelf")).unwrap();
    let entry = |nodes: Vec<FileNode>| nodes.into_iter().find(|node| node.name == "Books").unwrap().entry;
    assert_eq!(entry(tree(&app).await), FileEntry::Missing);

    let shelf = NewPod { replaces: Some("Books".into()), ..trusted(app.absolute("Shelf")) };
    let pod: Pod = app.post(&app.at("pods"), &shelf).await.json();
    assert_eq!((pod.name.as_str(), pod.folder), ("Books", app.absolute("Shelf")));
    assert!(matches!(entry(tree(&app).await), FileEntry::Folder { .. }));
    let dune = app.absolute("Shelf/Fiction/Dune #1 é.pdf");
    assert_eq!(leads_to(&app, LINK, false, "Note.md").await, Some(dune), "links go on working");
}

#[tokio::test]
async fn removing_a_pod_leaves_its_files() {
    let app = with_pod().await;
    let answer = app.delete(&app.at("pods?name=Books"), &()).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert!(pods(&app).await.is_empty() && app.documents.join(DUNE).exists());
    assert_eq!(leads_to(&app, LINK, false, "Note.md").await, None);
    let text = app.get(&app.at(&format!("text?path={}", app.absolute("Books/Guide.md")))).await;
    assert_ne!(text.status, StatusCode::OK);
}

#[tokio::test]
async fn files_are_only_copied_out_of_a_pod() {
    let app = with_pod().await;
    for (path, folder) in
        [("Note.md".to_owned(), app.absolute("Books")), (app.absolute("Books/Guide.md"), String::new())]
    {
        let answer = app.post(&app.at("files"), &json!({ "op": "move", "path": path, "folder": folder })).await;
        assert!(answer.text().contains("doesn’t move files into Pods"), "{}", answer.text());
    }
    assert!(app.documents.join("Notes/Note.md").exists() && app.documents.join("Books/Guide.md").exists());

    // Dropped on a folder of the workspace, a file from the Pod leaves a copy there. A browser may do that as well, but
    // it reaches no other files.
    let copied: Pasted = app.post(&app.at("import?path="), &json!([app.absolute("Books/Guide.md")])).await.json();
    assert_eq!(copied.paths, ["Guide.md"]);
    assert!(app.documents.join("Books/Guide.md").exists());
    let other = app.post(&app.at("import?path="), &json!([app.absolute("Private.md")])).await;
    assert_eq!(other.status, StatusCode::FORBIDDEN);
}
