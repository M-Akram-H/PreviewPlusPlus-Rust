//! Sound that is recorded into notes.

use crate::support::{Answer, TestApp, request};
use axum::{
    body::Body,
    http::{Method, StatusCode},
};
use model::{
    event::ServerEvent,
    file::FileOperation,
    recording::{NewRecording, Recording, RecordingWish},
    settings::{AttachmentFolder, Settings},
    workspace::Workspace,
};
use serde_json::json;
use uuid::Uuid;

/// Three packets of 20 milliseconds.
const PIECE: &[u8] = &[2, 0, 0xf8, 1, 2, 0, 0xf8, 2, 2, 0, 0xf8, 3];
const NAME: &str = "Recording 2026-12-31 10.00.00";

async fn record(app: &TestApp, window: Uuid, workspace: Uuid, path: &str) -> Answer {
    app.post("/api/recording", &NewRecording { window, workspace, path: path.into(), name: NAME.into() }).await
}

async fn send(app: &TestApp, window: Uuid, piece: usize, sound: &'static [u8]) -> StatusCode {
    let address = format!("/api/recording/sound?window={window}&piece={piece}");
    app.send(request(Method::POST, &address).body(Body::from(sound)).unwrap()).await.status
}

async fn end(app: &TestApp) {
    assert_eq!(app.delete("/api/recording", &()).await.status, StatusCode::OK);
}

/// What the windows are told next, other than about files.
async fn told(app: &TestApp) -> Vec<ServerEvent> {
    // Something to hear at the end.
    app.app.say_updated("0");
    let mut events = app.events("/api/events").await;
    let mut all = Vec::new();
    loop {
        match events.next().await {
            ServerEvent::Updated { .. } => return all,
            event => all.push(event),
        }
    }
}

fn said(events: &[ServerEvent]) -> Vec<&str> {
    let said = events.iter().filter_map(|event| match event {
        ServerEvent::Said { message, .. } => Some(message.as_str()),
        _ => None,
    });
    said.collect()
}

#[tokio::test]
async fn a_recording_ends_up_in_its_note() {
    let app = TestApp::start().await;
    app.write("Week 1/Talk.md", "# Talk\n\n\n");
    let (window, workspace) = (Uuid::new_v4(), app.workspace.id);
    assert_eq!(send(&app, window, 1, PIECE).await, StatusCode::NOT_FOUND, "nothing has begun");
    assert_eq!(record(&app, window, workspace, "Week 1/Talk.md").await.status, StatusCode::OK);
    assert_ne!(record(&app, window, workspace, "Week 1/Talk.md").await.status, StatusCode::OK, "only one at a time");
    assert_eq!(send(&app, window, 1, PIECE).await, StatusCode::OK);
    assert_eq!(send(&app, window, 1, PIECE).await, StatusCode::OK, "sent twice, but there once");
    assert_eq!(send(&app, window, 2, &[9]).await, StatusCode::BAD_REQUEST);
    assert_eq!(send(&app, Uuid::new_v4(), 2, PIECE).await, StatusCode::NOT_FOUND, "another window");
    assert_eq!(
        app.put(&format!("/api/recording/pause?window={window}&is_paused=true"), &()).await.status,
        StatusCode::OK
    );
    let note = app.absolute("Week 1/Talk.md");
    let recording = Recording { window, note, milliseconds: 60, is_paused: true };
    assert_eq!(told(&app).await, [ServerEvent::RecordingChanged { recording: Some(recording) }], "a new window knows");

    // The note may get another name meanwhile.
    let rename = FileOperation::Rename { path: "Week 1".into(), name: "Week 2".into() };
    assert_eq!(app.post(&app.at("files"), &rename).await.status, StatusCode::OK);
    end(&app).await;
    assert_eq!(app.read("Week 2/Talk.md"), format!("# Talk\n\n![[{NAME}.ogg]]\n"));
    let sound = std::fs::read(app.documents.join("attachments").join(format!("{NAME}.ogg"))).unwrap();
    let piece: Vec<u8> = [&[0xf8, 1][..], &[0xf8, 2], &[0xf8, 3], b"OggS"].concat();
    assert!(sound.starts_with(b"OggS") && sound.windows(piece.len()).any(|bytes| bytes == piece));
    end(&app).await;
}

#[tokio::test]
async fn the_settings_say_where_recordings_go() {
    let app = TestApp::start().await;
    app.write("Week 1/Talk.md", "");
    let mut settings: Settings = app.get("/api/settings").await.json();
    settings.notes.attachment_folder = AttachmentFolder::SameAsNote;
    app.put("/api/settings", &settings).await;
    let window = Uuid::new_v4();
    record(&app, window, app.workspace.id, "Week 1/Talk.md").await;
    send(&app, window, 1, PIECE).await;
    end(&app).await;
    assert!(app.documents.join(format!("Week 1/{NAME}.ogg")).exists());
    // A window for this note alone has no folder for attachments.
    app.write("Lone/Note.md", "Words");
    let solo: Workspace = app.post("/api/solo", &json!({ "files": [app.absolute("Lone/Note.md")] })).await.json();
    record(&app, window, solo.id, &app.absolute("Lone/Note.md")).await;
    send(&app, window, 1, PIECE).await;
    end(&app).await;
    assert!(app.documents.join(format!("Lone/{NAME}.ogg")).exists());
    assert!(app.read("Lone/Note.md").starts_with("Words\n\n!["), "{}", app.read("Lone/Note.md"));
}

#[tokio::test]
async fn a_crash_loses_no_recording() {
    let app = TestApp::start().await;
    app.write("Talk.md", "Words");
    let window = Uuid::new_v4();
    record(&app, window, app.workspace.id, "Talk.md").await;
    send(&app, window, 1, PIECE).await;
    let app = app.after_a_crash();
    app.app.recover_recordings();
    assert_eq!(app.read("Talk.md"), format!("Words\n\n![[{NAME}.ogg]]\n"));
    assert_eq!(said(&told(&app).await), ["Recording added to the end of “Talk.md”."]);
    app.app.recover_recordings();
    assert_eq!(app.read("Talk.md").matches("![[").count(), 1);
}

#[tokio::test]
async fn a_closed_window_ends_its_recording() {
    let app = TestApp::start().await;
    app.write("Talk.md", "Words");
    let window = Uuid::new_v4();
    record(&app, window, app.workspace.id, "Talk.md").await;
    send(&app, window, 1, PIECE).await;
    app.app.window_closed(Uuid::new_v4());
    assert_eq!(app.read("Talk.md"), "Words");
    app.app.window_closed(window);
    assert_eq!(app.read("Talk.md"), format!("Words\n\n![[{NAME}.ogg]]\n"));
}

#[tokio::test]
async fn stop_works_when_the_window_is_gone() {
    let app = TestApp::start().await;
    app.write("Talk.md", "Words");
    record(&app, Uuid::new_v4(), app.workspace.id, "Talk.md").await;
    assert_eq!(app.post("/api/recording/wish", &RecordingWish::Stop).await.status, StatusCode::OK);
    assert_eq!(app.read("Talk.md"), "Words", "there was no sound");
    assert_eq!(said(&told(&app).await), ["Nothing was recorded."]);
    assert_eq!(app.post("/api/recording/wish", &RecordingWish::Stop).await.status, StatusCode::NOT_FOUND);
}
