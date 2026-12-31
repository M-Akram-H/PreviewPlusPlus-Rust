//! Tabs that go from one window to another. The windows' own part is played by the tests.

use crate::support::{Events, TestApp};
use axum::http::StatusCode;
use model::{
    document::DocumentKind::{Graph, Markdown},
    event::ServerEvent,
    moving::{Arrival, Destination, Luggage, MovingTab, OtherWindow, TabMove, TabMoved, TabWish, WindowPoint},
    session::{Pane, Session, ViewState, Zoom},
    window::Start,
    workspace::{SOLO, Workspace, WorkspaceKind},
};
use serde_json::json;
use server::Under;
use std::{sync::atomic::Ordering, time::Duration};
use uuid::Uuid;

/// A window that listens, and what it hears.
async fn window(app: &TestApp, place: Option<Uuid>) -> (Uuid, Events) {
    let id = Uuid::new_v4();
    let events = app.events(&format!("/api/events?window={id}")).await;
    assert_eq!(app.put(&format!("/api/windows/{id}"), &place).await.status, StatusCode::OK);
    (id, events)
}

fn tab(app: &TestApp, name: &str) -> MovingTab {
    app.write(name, "words");
    let view = ViewState { zoom: Some(Zoom::Scale(1.4)), page: 3, ..Default::default() };
    let luggage = Luggage { top: Some(3.25), steps: Some("steps".into()), ..Default::default() };
    MovingTab { pane: Pane { view, ..Pane::new(app.absolute(name), Markdown) }, luggage }
}

async fn bring(app: &TestApp, from: Uuid, to: Destination, tab: &MovingTab) -> TabMoved {
    app.post("/api/tabs/move", &TabMove { from, to, tab: tab.clone() }).await.json()
}

/// Waits until a tab arrives, and answers.
async fn receive(
    app: &TestApp,
    (window, events): &mut (Uuid, Events),
    answer: TabMoved,
) -> (Arrival, Option<WindowPoint>) {
    loop {
        if let ServerEvent::TabArrives { window: target, ticket, at, .. } = events.next().await {
            assert_eq!(target, *window);
            let arrival = app.get(&format!("/api/tabs/{ticket}")).await.json();
            app.put(&format!("/api/tabs/{ticket}/answer/{}", Uuid::new_v4()), &TabMoved::Nowhere).await;
            app.put(&format!("/api/tabs/{ticket}/answer/{window}"), &answer).await;
            return (arrival, at);
        }
    }
}

#[tokio::test]
async fn a_tab_goes_to_another_window_with_all_that_belongs_to_it() {
    let app = TestApp::start().await;
    let place = Some(app.workspace.id);
    let ((from, _events), mut target) = (window(&app, place).await, window(&app, place).await);
    let tab = tab(&app, "a.md");
    let to = Destination::Window { id: target.0, index: Some(2) };
    let (moved, (arrival, at)) = tokio::join!(bring(&app, from, to, &tab), receive(&app, &mut target, TabMoved::Taken));
    assert_eq!((moved, at), (TabMoved::Taken, None));
    assert_eq!(arrival, Arrival { place: None, tab: tab.clone() });
    assert_eq!(*app.desktop.focused.lock().unwrap(), [target.0], "it comes to the front");

    // The other window may have the same file open, with words that are not saved.
    let no = TabMoved::Refused("“a.md” has unsaved changes in the other window.".into());
    let (moved, _) = tokio::join!(bring(&app, from, to, &tab), receive(&app, &mut target, no.clone()));
    assert_eq!(moved, no);
    assert_eq!(app.desktop.focused.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn some_tabs_stay_where_they_are() {
    let app = TestApp::start().await;
    let to = |id| Destination::Window { id, index: None };
    let (from, _events) = window(&app, None).await;
    let tab = tab(&app, "a.md");
    assert_eq!(bring(&app, from, to(from), &tab).await, TabMoved::Nowhere, "it is there already");
    assert_eq!(bring(&app, from, to(Uuid::new_v4()), &tab).await, TabMoved::Nowhere);
    let (deaf, _events) = window(&app, None).await;
    assert!(matches!(bring(&app, from, to(deaf), &tab).await, TabMoved::Refused(_)));

    let graph = MovingTab { pane: Pane::new("", Graph), luggage: Luggage::default() };
    let moved = TabMove { from, to: Destination::NewWindow, tab: graph };
    assert_ne!(app.post("/api/tabs/move", &moved).await.status, StatusCode::OK);
    let gone = MovingTab { pane: Pane::new(app.absolute("gone.md"), Markdown), luggage: Luggage::default() };
    let moved = TabMove { from, to: Destination::NewWindow, tab: gone };
    assert_ne!(app.post("/api/tabs/move", &moved).await.status, StatusCode::OK);
    assert!(app.desktop.opened.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_window_can_ask_another_one_for_a_tab() {
    let app = TestApp::start().await;
    let (from, mut events) = window(&app, None).await;
    let wish = TabWish { from, pane: Uuid::new_v4(), by: Uuid::new_v4(), index: 1 };
    app.post("/api/tabs/wanted", &wish).await;
    while events.next().await != ServerEvent::TabWanted(wish) {}
}

#[tokio::test]
async fn a_tab_that_is_pulled_out_gets_a_solo_window() {
    let app = TestApp::start().await;
    let (from, _events) = window(&app, Some(app.workspace.id)).await;
    let tab = tab(&app, "a.md");
    // A browser has to open the window by itself.
    let moved = bring(&app, from, Destination::NewWindow, &tab).await;
    let TabMoved::Open(Start::Moved(ticket)) = moved else { panic!("{moved:?}") };
    let arrival: Arrival = app.get(&format!("/api/tabs/{ticket}")).await.json();
    assert_eq!(arrival.tab.luggage, tab.luggage);
    assert_eq!(app.get(&format!("/api/tabs/{ticket}")).await.status, StatusCode::NOT_FOUND, "it arrives once");
    let place = arrival.place.unwrap();
    let session: Session = app.get(&format!("/api/workspaces/{place}/session")).await.json();
    assert_eq!(session.tabs.len(), 1);
    assert_eq!(session.focused(), Some(&tab.pane), "the same document at the same place");
    let solo = app.get("/api/workspaces").await.json::<Vec<Workspace>>().into_iter().find(|solo| solo.id == place);
    assert_eq!(solo.unwrap().kind, WorkspaceKind::Solo);

    // The desktop app opens it, at the pointer after a drop.
    app.desktop.is_there.store(true, Ordering::Relaxed);
    assert_eq!(bring(&app, from, Destination::NewWindow, &tab).await, TabMoved::Taken);
    assert!(matches!(app.desktop.opened.lock().unwrap().as_slice(), [Start::Moved(_)]));
    *app.desktop.under_pointer.lock().unwrap() = Some(Under::Nothing);
    assert_eq!(bring(&app, from, Destination::Pointer { may_open: true }, &tab).await, TabMoved::Taken);
    assert!(matches!(app.desktop.dropped.lock().unwrap().as_slice(), [(Start::Moved(_), like)] if *like == from));
}

#[tokio::test]
async fn a_tab_goes_to_the_window_under_the_pointer() {
    let app = TestApp::start().await;
    let ((from, _events), mut target) = (window(&app, None).await, window(&app, None).await);
    let point = WindowPoint { window: target.0, x: 300.0, y: 12.0 };
    *app.desktop.under_pointer.lock().unwrap() = Some(Under::Window(point));
    // While it is held, that window shows where it would go.
    assert!(app.put("/api/tabs/held", &from).await.json::<bool>());
    while target.1.next().await != (ServerEvent::TabOver { at: Some(point) }) {}
    app.delete("/api/tabs/held", &()).await;
    assert_eq!(target.1.next().await, ServerEvent::TabOver { at: None });

    let (tab, to) = (tab(&app, "a.md"), Destination::Pointer { may_open: true });
    let (moved, (_, at)) = tokio::join!(bring(&app, from, to, &tab), receive(&app, &mut target, TabMoved::Taken));
    assert_eq!((moved, at), (TabMoved::Taken, Some(point)));
}

#[tokio::test(start_paused = true)]
async fn a_window_says_that_the_pointer_is_there_if_the_system_does_not() {
    let app = TestApp::start().await;
    let ((from, _events), mut target) = (window(&app, None).await, window(&app, None).await);
    assert!(!app.put("/api/tabs/held", &from).await.json::<bool>());
    let (tab, to) = (tab(&app, "a.md"), Destination::Pointer { may_open: true });
    let point = WindowPoint { window: target.0, x: 300.0, y: 12.0 };
    let notice = async {
        loop {
            if let ServerEvent::TabInTheAir { from: source, ticket } = target.1.next().await {
                assert_eq!(source, from);
                app.put(&format!("/api/tabs/{ticket}/claim"), &point).await;
                return receive(&app, &mut target, TabMoved::Taken).await;
            }
        }
    };
    let (moved, (_, at)) = tokio::join!(bring(&app, from, to, &tab), notice);
    assert_eq!((moved, at), (TabMoved::Taken, Some(point)));

    // Nobody says so: it gets a window of its own, unless it has one already.
    assert!(matches!(bring(&app, from, to, &tab).await, TabMoved::Open(Start::Moved(_))));
    assert_eq!(bring(&app, from, Destination::Pointer { may_open: false }, &tab).await, TabMoved::Nowhere);
}

#[tokio::test]
async fn the_menu_names_the_other_windows_by_age() {
    let app = TestApp::start().await;
    app.write("b.md", "");
    let solo: Workspace = app.post("/api/solo", &json!({ "files": [app.absolute("b.md")] })).await.json();
    let mut windows = Vec::new();
    for place in [Some(app.workspace.id), Some(solo.id), None] {
        windows.push(window(&app, place).await);
    }
    // The one in front is not the first one for that.
    app.put(&format!("/api/windows/{}", windows[0].0), &Some(app.workspace.id)).await;
    let others = async |than: Uuid| {
        let others: Vec<OtherWindow> = app.get(&format!("/api/windows/{than}/others")).await.json();
        others.into_iter().map(|other| (other.id, other.title)).collect::<Vec<_>>()
    };
    let named = |index: usize, title: &str| (windows[index].0, title.to_owned());
    assert_eq!(others(windows[0].0).await, [named(1, "b.md"), named(2, SOLO)]);
    assert_eq!(others(windows[2].0).await, [named(0, &app.workspace.name), named(1, "b.md")]);
    let first = windows[0].0;
    drop(windows.remove(1));
    // A window that is gone is none, as soon as the server has noticed.
    let forgotten = async { while others(first).await.len() > 1 {} };
    assert!(tokio::time::timeout(Duration::from_secs(5), forgotten).await.is_ok());
}
