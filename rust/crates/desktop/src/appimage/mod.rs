//! Running from an AppImage: one file that starts right away, on any Linux, and brings the web view along.
//! `menu` puts it into the menu of the system.
//!
//! The libraries in it look for their parts below the folder the app is in, because nobody can know where the
//! AppImage will be. `packaging/appimage/bundle.sh` made them do that.

mod menu;

pub use menu::Menu;

use gtk::gio::SettingsSchemaSource;
use std::{
    env,
    path::{Path, PathBuf},
};

/// Only in an AppImage, in its topmost folder.
const FIRST: &str = "AppRun";
/// What the start of an AppImage says about itself. A second one, started from the terminal in this app or as
/// "Open With", would believe that it is meant.
const ABOUT_IT: [&str; 4] = ["APPIMAGE", "APPDIR", "ARGV0", "OWD"];
/// These lead to parts that the system has for its own libraries. They do not fit to the ones in here.
const ABOUT_OTHERS: [&str; 12] = [
    "GDK_PIXBUF_MODULEDIR",
    "GDK_PIXBUF_MODULE_FILE",
    "GIO_EXTRA_MODULES",
    "GIO_MODULE_DIR",
    "GST_PLUGIN_PATH",
    "GST_PLUGIN_PATH_1_0",
    "GST_PLUGIN_SCANNER",
    "GST_PLUGIN_SCANNER_1_0",
    "GST_PLUGIN_SYSTEM_PATH",
    "GST_PLUGIN_SYSTEM_PATH_1_0",
    "GTK_IM_MODULE_FILE",
    "GTK_PATH",
];
const SCHEMAS: &str = "GSETTINGS_SCHEMA_DIR";

/// Goes to where the libraries find their parts. Has to happen before there is a second thread or a window,
/// and after everything that has to do with the folder the app was started in.
///
/// Returns the AppImage, if this is one.
pub fn enter() -> Option<PathBuf> {
    let root = root_of(&env::current_exe().ok()?)?;
    let file = told(&root, |name| env::var_os(name).map(PathBuf::from));
    let folder = root.join("usr");
    // SAFETY: there is no other thread yet that could read them.
    unsafe {
        ABOUT_IT.iter().chain(&ABOUT_OTHERS).for_each(|name| env::remove_var(name));
        // Read only once, so that other programs do not have to see it.
        let before = env::var_os(SCHEMAS);
        env::set_var(SCHEMAS, folder.join("share/glib-2.0/schemas"));
        SettingsSchemaSource::default();
        before.map_or_else(|| env::remove_var(SCHEMAS), |before| env::set_var(SCHEMAS, before));
    }
    if let Err(error) = env::set_current_dir(&folder) {
        tracing::error!("The web view will not be found: {error}");
    }
    file
}

/// The topmost folder of the AppImage that a program is in.
fn root_of(program: &Path) -> Option<PathBuf> {
    let root = program.parent()?.parent()?.parent()?;
    root.join(FIRST).is_file().then(|| root.to_owned())
}

/// The file behind it. There is none if somebody has unpacked it, and then the variables may still be there, from
/// another AppImage.
fn told(root: &Path, variable: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let is_this_one = variable("APPDIR")?.canonicalize().ok()? == root;
    variable("APPIMAGE").filter(|file| is_this_one && file.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn an_appimage_is_told_apart_from_an_installed_app() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let program = root.join("usr/bin/previewplusplus");
        assert_eq!(root_of(&program), None);
        fs::write(root.join(FIRST), "").unwrap();
        assert_eq!(root_of(&program), Some(root));
        assert_eq!(root_of(Path::new("/usr/bin/previewplusplus")), None);
    }

    #[test]
    fn the_variables_of_another_appimage_do_not_count() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let file = root.join("Preview++.AppImage");
        fs::write(&file, "").unwrap();
        let say = |folder: &Path| {
            let folder = folder.to_owned();
            let file = file.clone();
            move |name: &str| Some(if name == "APPDIR" { folder.clone() } else { file.clone() })
        };
        assert_eq!(told(&root, say(&root)), Some(file.clone()));
        assert_eq!(told(&root, say(Path::new("/tmp"))), None);
        assert_eq!(told(&root, |_| None), None);
    }
}
