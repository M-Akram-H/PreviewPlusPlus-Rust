//! Links keep working when a file gets another name (Swift: RenameUpdatesLinksTests.swift).

use crate::support::TestApp;
use axum::http::StatusCode;
use model::{
    document::StatusTag,
    event::ServerEvent,
    file::{FileOperationResult, SaveText, SavedText, TextFile},
    link::{LinkUpdate, Mention},
    workspace::Workspace,
};
use serde_json::json;
use uuid::Uuid;

impl TestApp {
    async fn rename(&self, path: &str, name: &str) -> LinkUpdate {
        // Every window looks at its files, so the place is in use.
        self.get(&self.at("tree")).await;
        let operation = json!({ "op": "rename", "path": path, "name": name });
        self.post(&self.at("files"), &operation).await.json::<FileOperationResult>().links
    }

    async fn text(&self, path: &str) -> TextFile {
        self.get(&self.at(&format!("text?path={path}"))).await.json()
    }
}

#[tokio::test]
async fn links_follow_a_file_to_its_new_name() {
    let app = TestApp::start().await;
    app.write("Old.md", "# Old");
    app.write("Home.md", "\u{feff}See [[Old]] and [it](Old.md).\r\n");
    let links = app.rename("Old.md", "New.md").await;
    assert_eq!(links.message().as_deref(), Some("Updated 2 links in 1 note."));
    assert_eq!(app.read("Home.md"), "\u{feff}See [[New]] and [it](New.md).\r\n", "the rest of the file stays");
    let mentions: Vec<Mention> = app.get(&app.at("backlinks?path=New.md")).await.json();
    assert_eq!(mentions[0].path, "Home.md");

    app.rename("New.md", "Old.md").await;
    assert_eq!(app.read("Home.md"), "\u{feff}See [[Old]] and [it](Old.md).\r\n", "and back");
    assert_eq!(app.rename("Home.md", "Start.md").await, LinkUpdate::default(), "nothing leads there");
}

#[tokio::test]
async fn also_folders_other_folders_and_tags() {
    let app = TestApp::start().await;
    app.write("Work/Plan.md", "# Plan");
    app.write("Home.md", "[p](Work/Plan.md) [[Work/Plan]] [[Plan]]");
    app.rename("Work", "Job").await;
    assert_eq!(app.read("Home.md"), "[p](Job/Plan.md) [[Job/Plan]] [[Plan]]");

    std::fs::create_dir(app.documents.join("Archive")).unwrap();
    app.post(&app.at("files"), &json!({ "op": "move", "path": "Job/Plan.md", "folder": "Archive" })).await;
    assert_eq!(app.read("Home.md"), "[p](Archive/Plan.md) [[Archive/Plan]] [[Plan]]");

    let tagged = app.put(&app.at("tag?path=Archive/Plan.md"), &Some(StatusTag::Todo)).await;
    assert_eq!(tagged.json::<FileOperationResult>().path.as_deref(), Some("Archive/Plan #todo.md"));
    assert_eq!(app.read("Home.md"), "[p](Archive/Plan%20%23todo.md) [[Plan]] [[Plan]]");
}

#[tokio::test]
async fn a_note_that_is_being_written_keeps_its_new_words() {
    let app = TestApp::start().await;
    for (path, text) in [("A.md", "a"), ("B.md", "b"), ("Home.md", "[[A]]")] {
        app.write(path, text);
    }
    let before = app.text("Home.md").await.version;
    let save = async |text: &str| {
        let save = SaveText { text: text.into(), base: Some(before.clone()) };
        app.put(&app.at("text?path=Home.md"), &save).await
    };
    app.rename("A.md", "T.md").await;
    // The window has not heard of it yet.
    let saved: SavedText = save("[[A]] and more").await.json();
    assert_eq!(saved.text.as_deref(), Some("[[T]] and more"));
    assert_eq!(app.read("Home.md"), "[[T]] and more");

    // It went on writing in the meantime, and two more files have swapped their names.
    app.rename("B.md", "A.md").await;
    app.rename("T.md", "B.md").await;
    let saved: SavedText = save("[[A]] and even more").await.json();
    assert_eq!(app.read("Home.md"), "[[B]] and even more");
    assert_eq!(saved.version, app.text("Home.md").await.version);
    let next = SaveText { text: "[[B]] done".into(), base: Some(saved.version) };
    assert_eq!(app.put(&app.at("text?path=Home.md"), &next).await.json::<SavedText>().text, None);

    // What another program has written is nobody's to replace.
    app.write("Home.md", "something else");
    assert_eq!(save("[[A]] and more").await.status, StatusCode::CONFLICT);
    assert_eq!(app.read("Home.md"), "something else");
}

#[tokio::test]
async fn a_protected_note_is_left_alone() {
    let app = TestApp::start().await;
    app.write("Old.md", "# Old");
    app.write("Home.md", "[[Old]]");
    app.write("Open.md", "[[Old]]");
    let home = app.documents.join("Home.md");
    let mut permissions = home.metadata().unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&home, permissions).unwrap();
    let links = app.rename("Old.md", "New.md").await;
    assert_eq!((app.read("Home.md").as_str(), app.read("Open.md").as_str()), ("[[Old]]", "[[New]]"));
    assert_eq!(links.message().as_deref(), Some("Updated 1 link in 1 note. Could not update every link in Home.md."));
}

#[tokio::test]
async fn windows_hear_which_notes_have_other_links_now() {
    let app = TestApp::start().await;
    app.write("Old.md", "# Old");
    app.write("Home.md", "[[Old]]");
    let mut events = app.events(&format!("/api/events?window={}", Uuid::new_v4())).await;
    app.rename("Old.md", "New.md").await;
    let files = loop {
        if let ServerEvent::LinksChanged { files } = events.next().await {
            break files;
        }
    };
    assert_eq!(files, [app.absolute("Home.md")]);
}

#[tokio::test]
async fn a_folder_inside_of_another_one() {
    let app = TestApp::start().await;
    app.write("Inner/A.md", "a");
    app.write("Inner/B.md", "b");
    app.write("Inner/Home.md", "[[A]] [[B]]");
    app.write("Outer.md", "[[A]]");
    let inner = json!({ "name": "Inner", "root": app.absolute("Inner"), "color": "sage" });
    let inner: Workspace = app.post("/api/workspaces", &inner).await.json();
    app.get(&format!("/api/workspaces/{}/tree", inner.id)).await;
    for (from, to) in [("Inner/A.md", "T.md"), ("Inner/B.md", "A.md"), ("Inner/T.md", "B.md")] {
        app.rename(from, to).await;
    }
    assert_eq!(app.read("Inner/Home.md"), "[[B]] [[A]]", "changed once, not once for each");
    assert_eq!(app.read("Outer.md"), "[[B]]");
}

#[tokio::test]
async fn files_renamed_at_the_same_time() {
    let app = TestApp::start().await;
    let names = ["One", "Two", "Three", "Four"];
    names.iter().for_each(|name| app.write(&format!("{name}.md"), "x"));
    app.write("Home.md", "[[One]] [[Two]] [[Three]] [[Four]]");
    let all = names.map(|name| {
        let (from, to) = (format!("{name}.md"), format!("New {name}.md"));
        let app = &app;
        async move { app.rename(&from, &to).await }
    });
    futures_util::future::join_all(all).await;
    assert_eq!(app.read("Home.md"), "[[New One]] [[New Two]] [[New Three]] [[New Four]]");
}
