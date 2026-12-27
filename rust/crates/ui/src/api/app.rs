//! Routes that belong to no workspace.

use super::{
    Result, door, encode,
    request::{get, knock, post, put, send},
};
use gloo_net::http::Method;
use model::{
    app::Capabilities,
    pod::{NewPod, Pod},
    settings::Settings,
    workspace::{FolderListing, NewWorkspace, Workspace, WorkspaceUpdate},
};
use uuid::Uuid;

/// What the server has refused until now is sent again afterwards.
pub async fn login(password: &str) -> Result<()> {
    knock("/api/login", &serde_json::json!({ "password": password })).await?;
    door::open();
    Ok(())
}

/// Waits for the password if the server wants to know it. Returns whether that was so.
///
/// For whatever the browser fetches by its address. That is refused as well, but nobody hears of it.
pub async fn had_to_sign_in() -> bool {
    let before = door::times_opened();
    capabilities().await.is_ok() && door::times_opened() != before
}

pub async fn logout() -> Result<()> {
    post("/api/logout", &()).await
}

pub async fn capabilities() -> Result<Capabilities> {
    get("/api/capabilities").await
}

pub async fn put_in_menu(is_wanted: bool) -> Result<()> {
    put("/api/menu", &is_wanted).await
}

pub async fn settings() -> Result<Settings> {
    get("/api/settings").await
}

/// `window` is the one that has changed them. The others will hear of it.
pub async fn save_settings(window: Uuid, settings: &Settings) -> Result<()> {
    put(&format!("/api/settings?window={window}"), settings).await
}

pub async fn workspaces() -> Result<Vec<Workspace>> {
    get("/api/workspaces").await
}

pub async fn create_workspace(new: &NewWorkspace) -> Result<Workspace> {
    post("/api/workspaces", new).await
}

pub async fn update_workspace(id: Uuid, change: &WorkspaceUpdate) -> Result<Workspace> {
    send(Method::PATCH, &format!("/api/workspaces/{id}"), change).await
}

/// Adds a Pod or changes its folder. Without the user's trust it only tells what that would lead to.
pub async fn add_pod(workspace: Uuid, new: &NewPod) -> Result<Pod> {
    post(&format!("/api/workspaces/{workspace}/pods"), new).await
}

pub async fn remove_pod(workspace: Uuid, name: &str) -> Result<()> {
    send(Method::DELETE, &format!("/api/workspaces/{workspace}/pods?name={}", encode(name)), &()).await
}

/// The workspace the tour takes place in.
pub async fn practice() -> Result<Workspace> {
    post("/api/practice", &()).await
}

pub async fn remove_workspace(id: Uuid) -> Result<()> {
    send(Method::DELETE, &format!("/api/workspaces/{id}"), &()).await
}

/// Subfolders of `path`, or of the topmost folder the server shows.
pub async fn folders(path: Option<&str>) -> Result<FolderListing> {
    get(&path.map_or("/api/folders".to_owned(), |path| format!("/api/folders?path={}", encode(path)))).await
}
