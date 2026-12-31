//! The place of an AppImage in the menu of the system, if the user wants it there. That is also what puts the app
//! into "Open With" and gives its windows their icon. In the terminal, `ppp` goes with it.
//!
//! A package brings all of this along. An AppImage has to put it into the user's own folders.

use crate::icon_menu::{escaped, with_workspaces};
use server::QuickPlace;
use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, PoisonError},
};

/// What the package for Fedora installs, too.
const ENTRY: &str = include_str!("../../../../packaging/fedora/com.previewplusplus.app.desktop");
const ENTRY_FILE: &str = "applications/com.previewplusplus.app.desktop";
const ICON: &[u8] = include_bytes!("../../../ui/public/icon.png");
const ICON_FILE: &str = "icons/hicolor/512x512/apps/previewplusplus.png";
/// How the entry starts the app when a package has installed it.
const START: &str = "Exec=previewplusplus";

#[derive(Debug)]
pub struct Menu {
    appimage: PathBuf,
    /// `~/.local/share`
    data: PathBuf,
    /// `~/.local/bin/ppp`, where many systems look for programs.
    command: PathBuf,
    /// What the right-click menu of its icon offers.
    places: Mutex<Vec<QuickPlace>>,
}

impl Menu {
    /// An AppImage that was moved since then gets its entry back.
    pub fn of(appimage: PathBuf) -> Option<Self> {
        let (data, command) = (dirs::data_dir()?, dirs::executable_dir()?.join("ppp"));
        let menu = Self { appimage, data, command, places: Mutex::default() };
        if menu.leads_nowhere()
            && let Err(error) = menu.add()
        {
            tracing::warn!("The entry in the menu still leads to where the app was: {error}");
        }
        Some(menu)
    }

    pub fn is_there(&self) -> bool {
        self.target().as_deref() == Some(&*self.appimage)
    }

    pub fn add(&self) -> io::Result<()> {
        // A `ppp` that somebody else has put there stays. Only the entry from before says whose it is.
        let is_ours = self.command_is_ours();
        write(&self.data.join(ICON_FILE), ICON)?;
        self.write_entry()?;
        self.tell_the_system();
        if is_ours {
            fs::remove_file(&self.command)?;
        }
        if fs::symlink_metadata(&self.command).is_err() {
            self.command.parent().map_or(Ok(()), fs::create_dir_all)?;
            symlink(&self.appimage, &self.command)?;
        }
        Ok(())
    }

    /// Puts workspaces into the right-click menu of the icon, now or as soon as there is an entry.
    pub fn show(&self, places: &[QuickPlace]) -> io::Result<()> {
        places.clone_into(&mut self.places.lock().unwrap_or_else(PoisonError::into_inner));
        if self.is_there() { self.write_entry() } else { Ok(()) }
    }

    fn write_entry(&self) -> io::Result<()> {
        let places = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        write(&self.data.join(ENTRY_FILE), with_workspaces(&entry(&self.appimage), &places).as_bytes())
    }

    pub fn remove(&self) -> io::Result<()> {
        // First, because the entry says which command is the right one.
        if self.command_is_ours() {
            fs::remove_file(&self.command)?;
        }
        fs::remove_file(self.data.join(ENTRY_FILE))?;
        fs::remove_file(self.data.join(ICON_FILE))?;
        self.tell_the_system();
        Ok(())
    }

    /// The AppImage that the entry starts, if there is an entry and an AppImage has made it.
    fn target(&self) -> Option<PathBuf> {
        let entry = fs::read_to_string(self.data.join(ENTRY_FILE)).ok()?;
        let path = entry.lines().find_map(|line| line.strip_prefix("TryExec="))?;
        Some(unescaped(path).into())
    }

    fn leads_nowhere(&self) -> bool {
        self.target().is_some_and(|target| !target.exists())
    }

    fn command_is_ours(&self) -> bool {
        let leads_to = fs::read_link(&self.command).ok();
        leads_to.is_some_and(|to| to == self.appimage || Some(to) == self.target())
    }

    /// Which app opens which kind of file is kept in a list, which has to be made anew.
    fn tell_the_system(&self) {
        let folder = self.data.join("applications");
        if let Err(error) = Command::new("update-desktop-database").arg("--quiet").arg(folder).status() {
            tracing::warn!("“Open With” may not show the app: {error}");
        }
    }
}

fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    fs::write(path, contents)
}

/// The same entry as in the package, with another way to start. With `TryExec`, it disappears from the
/// menu when the AppImage is deleted.
fn entry(appimage: &Path) -> String {
    let path = appimage.to_string_lossy();
    let first = format!("TryExec={}\n{START}", escaped(&path));
    let entry = ENTRY.replacen(START, &first, 1);
    entry.replace(START, &format!("Exec={}", escaped(&quoted(&path))))
}

/// `Exec` has a language of its own: https://specifications.freedesktop.org/desktop-entry-spec/latest/exec-variables.html
fn quoted(path: &str) -> String {
    let mut quoted = String::from('"');
    for letter in path.chars() {
        match letter {
            '"' | '`' | '$' | '\\' => quoted.extend(['\\', letter]),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(letter),
        }
    }
    quoted + "\""
}

fn unescaped(value: &str) -> String {
    let mut plain = String::new();
    let mut letters = value.chars();
    while let Some(letter) = letters.next() {
        match (letter, letter == '\\') {
            (_, true) => plain.push(match letters.next() {
                Some('n') => '\n',
                Some(next) => next,
                None => '\\',
            }),
            _ => plain.push(letter),
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::glib::{KeyFile, KeyFileFlags, shell_parse_argv};
    use tempfile::TempDir;

    fn menu(temp: &TempDir, name: &str) -> Menu {
        let appimage = temp.path().join(name);
        fs::copy("/bin/sh", &appimage).unwrap();
        let (data, command) = (temp.path().join("share"), temp.path().join("bin/ppp"));
        Menu { appimage, data, command, places: Mutex::default() }
    }

    #[test]
    fn the_entry_comes_and_goes() {
        let temp = tempfile::tempdir().unwrap();
        let menu = menu(&temp, "Preview.AppImage");
        assert!(!menu.is_there());
        menu.add().unwrap();
        menu.add().unwrap();
        assert!(menu.is_there() && menu.data.join(ICON_FILE).exists());
        assert_eq!(fs::read_link(&menu.command).unwrap(), menu.appimage);
        menu.show(&[QuickPlace { id: uuid::Uuid::nil(), name: "Physics".into() }]).unwrap();
        assert!(menu.is_there());
        assert!(fs::read_to_string(menu.data.join(ENTRY_FILE)).unwrap().contains("\nName=Physics\nExec=\""));
        menu.remove().unwrap();
        assert!(!menu.is_there() && !menu.data.join(ICON_FILE).exists());
        assert!(fs::symlink_metadata(&menu.command).is_err());
    }

    /// Read by the same code that reads it in GNOME.
    #[test]
    fn the_system_understands_every_name() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["Preview++.AppImage", "with space", r#"a "b" $c `d` \e 100% f"#] {
            let menu = menu(&temp, name);
            let appimage = menu.appimage.to_str().unwrap();
            menu.add().unwrap();
            assert!(menu.is_there(), "{name}");
            let file = KeyFile::new();
            file.load_from_file(menu.data.join(ENTRY_FILE), KeyFileFlags::NONE).unwrap();
            assert_eq!(file.string("Desktop Entry", "TryExec").unwrap(), appimage);
            for (group, arguments) in [("Desktop Entry", 1), ("Desktop Action new-window", 0)] {
                let words = shell_parse_argv(&*file.string(group, "Exec").unwrap()).unwrap();
                assert_eq!(words[0].to_str().unwrap().replace("%%", "%"), appimage);
                assert_eq!(words.len(), 1 + arguments);
            }
        }
    }

    #[test]
    fn a_moved_appimage_is_found_again() {
        let temp = tempfile::tempdir().unwrap();
        let old = menu(&temp, "old");
        old.add().unwrap();
        let new = menu(&temp, "new");
        assert!(!new.is_there() && !new.leads_nowhere(), "both are there, so nothing changes");
        fs::remove_file(&old.appimage).unwrap();
        assert!(new.leads_nowhere());
        new.add().unwrap();
        assert!(new.is_there());
        assert_eq!(fs::read_link(&new.command).unwrap(), new.appimage);
    }

    #[test]
    fn what_others_have_put_there_stays() {
        let temp = tempfile::tempdir().unwrap();
        let menu = menu(&temp, "Preview.AppImage");
        fs::create_dir(temp.path().join("bin")).unwrap();
        fs::write(&menu.command, "another ppp").unwrap();
        menu.add().unwrap();
        menu.remove().unwrap();
        assert_eq!(fs::read_to_string(&menu.command).unwrap(), "another ppp");

        // Made by hand, or by a program that takes care of AppImages.
        fs::write(menu.data.join(ENTRY_FILE), "[Desktop Entry]\nExec=/somewhere/else").unwrap();
        assert!(!menu.is_there() && !menu.leads_nowhere());
    }
}
