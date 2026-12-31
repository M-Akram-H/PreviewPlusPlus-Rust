//! The jump list of the taskbar and the start menu.

use crate::files::with_shell;
use model::window::Wish;
use server::QuickPlace;
use std::path::Path;
use windows::{
    Win32::{
        Storage::EnhancedStorage::PKEY_Title,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::Shell::{
            Common::{IObjectArray, IObjectCollection},
            DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, KDC_RECENT,
            PropertiesSystem::IPropertyStore,
            ShellLink,
        },
    },
    core::{HSTRING, Interface, PCWSTR, Result},
};

pub fn show(places: &[QuickPlace]) -> std::io::Result<()> {
    let program = std::env::current_exe()?;
    with_shell(|| fill(places, &program)).map_err(std::io::Error::other)
}

fn fill(places: &[QuickPlace], program: &Path) -> Result<()> {
    // SAFETY: everything belongs to this thread, and is made and used by Windows itself.
    unsafe {
        let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        if places.is_empty() {
            return list.DeleteList(PCWSTR::null());
        }
        let _: IObjectArray = list.BeginList(&mut 0)?;
        // A list of one's own takes the place of the usual one. What was opened last belongs into it as well.
        let _ = list.AppendKnownCategory(KDC_RECENT);
        let links: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for place in places {
            links.AddObject(&link(place, program)?)?;
        }
        list.AddUserTasks(&links)?;
        list.CommitList()
    }
}

fn link(place: &QuickPlace, program: &Path) -> Result<IShellLinkW> {
    let program = HSTRING::from(program);
    // SAFETY: the texts live until each call returns, and Windows keeps copies.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&program)?;
        link.SetArguments(&HSTRING::from(Wish::link_to(place.id)))?;
        link.SetIconLocation(&program, 0)?;
        let about: IPropertyStore = link.cast()?;
        about.SetValue(&PKEY_Title, &place.name.as_str().into())?;
        about.Commit()?;
        Ok(link)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn windows_takes_the_workspaces() {
        let places =
            ["Mathe & Physik", "C:\\50% \"x\""].map(|name| QuickPlace { id: Uuid::new_v4(), name: name.into() });
        show(&places).unwrap();
        show(&[]).unwrap();
    }
}
