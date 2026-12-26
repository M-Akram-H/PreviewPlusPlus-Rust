use super::List;
use crate::{
    state::use_app,
    widgets::{Glyph, Icon},
};
use leptos::{prelude::*, task::spawn_local};
use model::{address::native, pod::Pod, workspace::WorkspaceColor};
use uuid::Uuid;

/// A Pod below its workspace. A click shows it in the list of files.
#[component]
pub fn PodRow(pod: Pod, workspace: Uuid, color: WorkspaceColor, list: List) -> impl IntoView {
    let app = use_app();
    let (name, folder) = (pod.name.clone(), native(&pod.folder));
    let show = move |_| {
        let pod = pod.clone();
        list.then(app, move |app| spawn_local(app.reveal_pod(workspace, pod)));
    };
    view! {
        <button type="button" class="switcher-row group" title=folder on:click=show>
            <span class="group-sign pod-sign" role="img" aria-label="Pod" style:color=color.css()><Icon glyph=Glyph::Pod /></span>
            <span class="switcher-name"><strong>{name}</strong></span>
        </button>
    }
}
