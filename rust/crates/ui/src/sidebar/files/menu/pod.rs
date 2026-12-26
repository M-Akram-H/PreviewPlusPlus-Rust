use super::shared::{ChildrenItems, RevealItem};
use crate::{
    state::{Overlay, use_app},
    widgets::{Glyph, MenuItem, MenuLine},
};
use leptos::prelude::*;

/// The menu of a Pod. Its folder belongs to the user, so nothing here renames, moves or deletes it.
#[component]
pub fn PodItems(folder: String) -> impl IntoView {
    let app = use_app();
    // It may have been removed a moment ago.
    let pod = app.pod_at(&folder)?;
    let is_missing = app.tree.with_untracked(|tree| {
        tree.iter().any(|node| node.path == folder && node.entry == model::file::FileEntry::Missing)
    });
    let (name, folder) = (StoredValue::new(pod.name), StoredValue::new(folder));
    let find = move |()| app.show_overlay(Overlay::QuickOpen { folder: Some(folder.get_value()) });
    Some(view! {
        <MenuItem label="Find in Pod…" glyph=Glyph::Search disabled=is_missing press=find />
        <RevealItem paths=vec![folder.get_value()] disabled=is_missing />
        <MenuItem label="Copy Path" glyph=Glyph::Link press=move |()| app.copy_paths(&[folder.get_value()], false) />
        <MenuLine />
        <ChildrenItems folder=folder.get_value() />
        <MenuLine />
        <MenuItem label="Change Folder…" glyph=Glyph::Folder press=move |()| app.choose_pod_folder(Some(name.get_value())) />
        <MenuItem label="Remove Pod" glyph=Glyph::Minus press=move |()| app.remove_pod(name.get_value()) />
    })
}
