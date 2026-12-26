//! What comes back after a crash or a power cut.

use crate::support::TestApp;
use axum::http::StatusCode;
use model::{
    event::ServerEvent,
    window::{ClosedWindow, LeftWindow},
    workspace::Workspace,
};
use serde_json::json;
use std::sync::atomic::Ordering;
use uuid::Uuid;

async fn desktop() -> TestApp {
    let app = TestApp::start().await;
    app.desktop.is_there.store(true, Ordering::Relaxed);
    app
}

/// What every open window has to do.
async fn show(app: &TestApp, place: Option<Uuid>) -> Uuid {
    let window = Uuid::new_v4();
    assert_eq!(app.put(&format!("/api/windows/{window}"), &place).await.status, StatusCode::OK);
    window
}

async fn solo(app: &TestApp, files: &[&str]) -> Uuid {
    let files: Vec<String> = files.iter().map(|file| app.absolute(file)).collect();
    app.post("/api/solo", &json!({ "files": files })).await.json::<Workspace>().id
}

/// What the first window is told when the app has started again.
async fn asked(app: &TestApp) -> Option<Vec<LeftWindow>> {
    app.app.offer_to_continue();
    // Something else to hear, in case there is nothing to ask.
    app.app.say_updated("0");
    match app.events("/api/events").await.next().await {
        ServerEvent::LeftOpen { windows } => Some(windows),
        _ => None,
    }
}

fn titles(windows: &[LeftWindow]) -> Vec<&str> {
    windows.iter().map(|window| window.title.as_str()).collect()
}

#[tokio::test]
async fn the_windows_of_a_crash_come_back() {
    let app = desktop().await;
    app.write("a.md", "");
    app.write("b.md", "");
    let course = app.workspace.id;
    let (files, one, empty) = (solo(&app, &["a.md", "b.md"]).await, solo(&app, &["b.md"]).await, None);
    for place in [Some(files), Some(one), empty, Some(course)] {
        show(&app, place).await;
    }
    let app = app.after_a_crash();
    let left = asked(&app).await.unwrap();
    assert_eq!(titles(&left), ["b.md +1", "b.md", "Documents"], "the one in front comes last");
    assert_eq!(left.iter().map(|window| window.place).collect::<Vec<_>>(), [files, one, course]);

    // Nobody answers, and the app ends as it should.
    app.app.ended_well();
    let app = app.after_a_crash();
    assert_eq!(asked(&app).await.unwrap(), left);
    app.desktop.is_there.store(true, Ordering::Relaxed);
    for place in [files, one, course] {
        show(&app, Some(place)).await;
    }
    app.app.ended_well();
    assert_eq!(asked(&app.after_a_crash()).await, None, "they are back, and nothing has crashed since");
}

#[tokio::test]
async fn nobody_is_asked_about_windows_that_were_closed() {
    let app = desktop().await;
    app.write("a.md", "");
    let first = show(&app, Some(app.workspace.id)).await;
    let second = show(&app, Some(solo(&app, &["a.md"]).await)).await;
    app.app.window_closed(first);
    app.app.window_closed(second);
    assert_eq!(asked(&app.after_a_crash()).await, None);
}

#[tokio::test]
async fn files_that_are_gone_are_not_offered() {
    let app = desktop().await;
    app.write("a.md", "");
    show(&app, Some(solo(&app, &["a.md"]).await)).await;
    std::fs::remove_file(app.documents.join("a.md")).unwrap();
    assert_eq!(asked(&app.after_a_crash()).await, None);
}

#[tokio::test]
async fn who_starts_fresh_can_still_reopen_the_windows() {
    let app = desktop().await;
    app.write("a.md", "");
    let alone = solo(&app, &["a.md"]).await;
    show(&app, Some(app.workspace.id)).await;
    show(&app, Some(alone)).await;
    let app = app.after_a_crash();
    assert_eq!(asked(&app).await.unwrap().len(), 2);
    assert_eq!(app.delete("/api/windows/left", &()).await.status, StatusCode::OK);
    let closed: Option<ClosedWindow> = app.get("/api/windows/closed").await.json();
    assert_eq!(closed.unwrap().place, alone);
    assert_eq!(asked(&app.after_a_crash()).await, None, "once is enough");
}

#[tokio::test]
async fn a_browser_looks_after_its_own_tabs() {
    let app = TestApp::start().await;
    show(&app, Some(app.workspace.id)).await;
    assert_eq!(asked(&app.after_a_crash()).await, None);
}

#[tokio::test]
async fn words_without_a_file_survive() {
    let app = desktop().await;
    let window = Uuid::new_v4();
    let words = |window: Uuid| app.at(&format!("kept?path=a%2Fgone.md&window={window}"));
    let nobody = app.at(&format!("kept?path=other.md&window={window}"));
    assert_eq!(app.put(&words(window), &"written “before” the crash\n").await.status, StatusCode::OK);
    assert_eq!(app.get(&nobody).await.json::<Option<String>>(), None);

    // The window still has them, so they are no business of another one.
    let listening = app.events(&format!("/api/events?window={window}")).await;
    let other = words(Uuid::new_v4());
    assert_eq!(app.get(&other).await.json::<Option<String>>(), None);
    assert!(app.get(&words(window)).await.json::<Option<String>>().is_some(), "its page may have been loaded again");
    drop(listening);

    let app = app.after_a_crash();
    let kept = app.get(&other).await.json::<Option<String>>();
    assert_eq!(kept.as_deref(), Some("written “before” the crash\n"));
    assert_eq!(app.delete(&app.at("kept?path=a%2Fgone.md"), &()).await.status, StatusCode::OK);
    assert_eq!(app.get(&other).await.json::<Option<String>>(), None);
    let nowhere = format!("/api/workspaces/{window}/kept?path=a.md&window={window}");
    assert_eq!(app.put(&nowhere, &"lost").await.status, StatusCode::NOT_FOUND);
}
