//! Tabs that go from one window to another.

use super::{
    Result,
    request::{get, post, put, send},
};
use gloo_net::http::Method;
use model::moving::{Arrival, OtherWindow, TabMove, TabMoved, TabWish, WindowPoint};
use uuid::Uuid;

/// The other open windows, the oldest first.
pub async fn other_windows(window: Uuid) -> Result<Vec<OtherWindow>> {
    get(&format!("/api/windows/{window}/others")).await
}

/// Answers when it is clear what has become of the tab.
pub async fn move_tab(moved: &TabMove) -> Result<TabMoved> {
    post("/api/tabs/move", moved).await
}

/// Asks the window that has a tab to send it.
pub async fn wish_for_tab(wish: &TabWish) -> Result<()> {
    post("/api/tabs/wanted", wish).await
}

pub async fn arriving_tab(ticket: Uuid) -> Result<Arrival> {
    get(&format!("/api/tabs/{ticket}")).await
}

/// Tells the window that a tab comes from what has become of it.
pub async fn answer_tab(ticket: Uuid, window: Uuid, moved: &TabMoved) -> Result<()> {
    put(&format!("/api/tabs/{ticket}/answer/{window}"), moved).await
}

/// The pointer is in this window, where a tab was let go.
pub async fn claim_tab(ticket: Uuid, at: WindowPoint) -> Result<()> {
    put(&format!("/api/tabs/{ticket}/claim"), &at).await
}

/// A tab is held outside of this window. Returns whether another one can show where it would go.
pub async fn tab_held(window: Uuid) -> Result<bool> {
    put("/api/tabs/held", &window).await
}

pub async fn tab_let_go() -> Result<()> {
    send(Method::DELETE, "/api/tabs/held", &()).await
}
