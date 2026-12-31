//! The entry in the system's menu says what else the icon offers. A package has installed one for everybody, which
//! only an administrator may change. One of the same name in the user's own folder takes its place.
//!
//! An AppImage has an entry of its own there anyway, see `appimage/menu.rs`.

use gtk::glib;
use model::window::Wish;
use server::QuickPlace;
use std::{
    fmt::Write,
    fs, io,
    path::{Path, PathBuf},
};

const ENTRY_FILE: &str = "applications/com.previewplusplus.app.desktop";
const FIRST: &str = "[Desktop Entry]\n";
/// Says that this app has written the entry, and not the user.
const MARK: &str = "X-PreviewPlusPlus-Workspaces=true\n";

pub fn show(places: &[QuickPlace]) -> io::Result<()> {
    keep_entry(places, &glib::user_data_dir(), &glib::system_data_dirs())
}

fn keep_entry(places: &[QuickPlace], own: &Path, shared: &[PathBuf]) -> io::Result<()> {
    let file = own.join(ENTRY_FILE);
    let known = fs::read_to_string(&file).ok();
    if known.as_ref().is_some_and(|known| !known.contains(MARK)) {
        return Ok(());
    }
    // Always made from the one of the package, which may have learned something in an update.
    let installed = shared.iter().find_map(|folder| fs::read_to_string(folder.join(ENTRY_FILE)).ok());
    match installed.filter(|_| !places.is_empty()) {
        Some(installed) => {
            // Without its program, an entry does not show.
            let first = format!("{FIRST}{MARK}TryExec={}\n", start(&installed));
            let entry = with_workspaces(&installed, places).replacen(FIRST, &first, 1);
            if known.as_ref() != Some(&entry) {
                file.parent().map_or(Ok(()), fs::create_dir_all)?;
                fs::write(file, entry)?;
            }
            Ok(())
        }
        None if known.is_some() => fs::remove_file(file),
        None => Ok(()),
    }
}

/// The entry with one more action for each workspace.
pub fn with_workspaces(entry: &str, places: &[QuickPlace]) -> String {
    let start = start(entry);
    let (mut names, mut actions) = (String::new(), String::new());
    for QuickPlace { id, name } in places {
        let _ = write!(names, "workspace-{id};");
        let name = escaped(name);
        let _ = write!(
            actions,
            "\n[Desktop Action workspace-{id}]\nName={name}\nExec={start} \"{}\"\n",
            Wish::link_to(*id)
        );
    }
    let lines = entry
        .lines()
        .map(|line| if line.starts_with("Actions=") { format!("{line}{names}\n") } else { format!("{line}\n") });
    lines.collect::<String>() + &actions
}

/// How the app starts without anything to open.
fn start(entry: &str) -> &str {
    let action = entry.split_once("[Desktop Action new-window]").map_or(entry, |(_, action)| action);
    action.lines().find_map(|line| line.strip_prefix("Exec=")).unwrap_or("previewplusplus")
}

/// As in every line of such a file.
pub fn escaped(value: &str) -> String {
    value.replace('\\', r"\\").replace('\n', r"\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::glib::{KeyFile, KeyFileFlags, shell_parse_argv};
    use uuid::Uuid;

    const INSTALLED: &str = include_str!("../../../../packaging/fedora/com.previewplusplus.app.desktop");

    fn places() -> [QuickPlace; 2] {
        ["Mathe & Physik", r"C:\50% \n"].map(|name| QuickPlace { id: Uuid::new_v4(), name: name.into() })
    }

    /// Read by the same code that reads it in GNOME.
    #[test]
    fn the_system_understands_the_workspaces() {
        let places = places();
        let file = KeyFile::new();
        file.load_from_data(&with_workspaces(INSTALLED, &places), KeyFileFlags::NONE).unwrap();
        let actions: Vec<_> =
            file.string_list("Desktop Entry", "Actions").unwrap().iter().map(|a| a.to_string()).collect();
        assert_eq!(actions.len(), 3);
        for (action, place) in actions[1..].iter().zip(&places) {
            let group = format!("Desktop Action {action}");
            assert_eq!(file.string(&group, "Name").unwrap(), place.name);
            let words = shell_parse_argv(&*file.string(&group, "Exec").unwrap()).unwrap();
            assert_eq!(words[0], "previewplusplus");
            let wish = Wish::from_link(words[1].to_str().unwrap());
            assert_eq!(wish, Some(Wish::Place { id: place.id, new_window: false }));
        }
    }

    #[test]
    fn the_entry_of_the_package_gets_a_substitute_only_as_long_as_it_is_needed() {
        let temp = tempfile::tempdir().unwrap();
        let (own, shared) = (temp.path().join("own"), temp.path().join("shared"));
        let file = own.join(ENTRY_FILE);
        let show = |places: &[QuickPlace]| keep_entry(places, &own, std::slice::from_ref(&shared)).unwrap();
        show(&places());
        assert!(!file.exists(), "the app is not installed");

        fs::create_dir_all(shared.join("applications")).unwrap();
        fs::write(shared.join(ENTRY_FILE), INSTALLED).unwrap();
        show(&places());
        let entry = fs::read_to_string(&file).unwrap();
        assert!(entry.contains("\nTryExec=previewplusplus\n") && entry.contains("Mathe & Physik"));
        show(&[]);
        assert!(!file.exists());

        // The user wants it another way.
        fs::write(&file, "[Desktop Entry]\nName=Mine\n").unwrap();
        show(&places());
        show(&[]);
        assert_eq!(fs::read_to_string(&file).unwrap(), "[Desktop Entry]\nName=Mine\n");
    }
}
