//! The app's menus. Linux has no menu bar at the top of the screen, so they hang below a button.

use crate::{
    api, browser,
    commands::{Command, CommandItem, MENUS, MenuEntry},
    state::use_app,
    widgets::{Glyph, IconButton, Menu, MenuItem, MenuLine, PopupAt, SubMenu},
};
use leptos::{prelude::*, task::spawn_local};
use model::{
    file::file_stem,
    recent::{OpenedFile, titles},
};

#[component]
pub fn MainMenu() -> impl IntoView {
    let app = use_app();
    let at = PopupAt::new(None);
    view! {
        <IconButton glyph=Glyph::Menu label="Menu" menu=at press=move |event| at.set(browser::below(&event)) />
        <Menu at>
            {MENUS.iter().filter(|menu| untrack(|| menu.is_offered(app))).map(|menu| view! {
                <SubMenu label=menu.title>
                    {menu.entries.iter().map(|entry| match entry {
                        MenuEntry::Do(command) if !untrack(|| command.is_offered(app)) => ().into_any(),
                        MenuEntry::Do(command) => view! { <CommandItem command=*command /> }.into_any(),
                        MenuEntry::Choose(_, commands) if !untrack(|| commands[0].is_offered(app)) => ().into_any(),
                        MenuEntry::Choose(title, commands) => view! {
                            <SubMenu label=*title>
                                {commands.iter().map(|command| view! { <CommandItem command=*command /> }).collect_view()}
                            </SubMenu>
                        }.into_any(),
                        MenuEntry::OpenRecent => view! { <SubMenu label="Open Recent"><RecentFiles /></SubMenu> }.into_any(),
                        MenuEntry::InsertTemplate => {
                            view! { <SubMenu label="Insert Template"><Templates /></SubMenu> }.into_any()
                        }
                        MenuEntry::Line => view! { <MenuLine /> }.into_any(),
                    }).collect_view()}
                </SubMenu>
            }).collect_view()}
        </Menu>
    }
}

/// "Open Recent". The list is fetched when the menu opens, because every window adds to it.
#[component]
fn RecentFiles() -> impl IntoView {
    let app = use_app();
    let files = RwSignal::new(Vec::<OpenedFile>::new());
    spawn_local(async move {
        match api::opened_files().await {
            Ok(known) => drop(files.try_set(known)),
            Err(error) => app.report(error),
        }
    });
    let entries = move || {
        let files = files.get();
        let titles = titles(&files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>());
        let entry = |(file, title): (OpenedFile, String)| {
            let file = StoredValue::new(file);
            view! { <MenuItem label=title press=move |()| app.open_recent_file(file.get_value()) /> }
        };
        files.into_iter().zip(titles).map(entry).collect_view()
    };
    view! {
        {entries}
        <MenuLine />
        <MenuItem
            label="Clear Menu"
            disabled=Signal::derive(move || files.with(Vec::is_empty))
            press=move |()| app.forget_opened_files(None)
        />
    }
}

/// "Insert Template"
#[component]
fn Templates() -> impl IntoView {
    let app = use_app();
    let templates = untrack(|| app.templates());
    if templates.is_empty() {
        let folder = app.settings.with_untracked(|settings| settings.notes.templates_folder.clone());
        let label = format!("Add notes to the “{folder}” folder to use them here");
        return view! { <MenuItem label disabled=true press=|()| {} /> }.into_any();
    }
    let disabled = Signal::derive(move || !Command::InsertTable.is_available(app));
    let entry = |path: String| {
        let label = file_stem(&path).to_owned();
        view! { <MenuItem label disabled press=move |()| app.insert_template(path.clone()) /> }
    };
    templates.into_iter().map(entry).collect_view().into_any()
}
