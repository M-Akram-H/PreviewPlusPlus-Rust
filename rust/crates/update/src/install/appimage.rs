//! The AppImage for all other Linux systems: one file, wherever the user has put it. A new version takes
//! its place.

use super::version_of;
use crate::{File, Release, Result, UpdateError, Version};
use model::app::APP_ID;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct AppImage {
    /// The app's folder for files that it can do without.
    pub cache: PathBuf,
    /// Is the program and all that it needs.
    pub file: PathBuf,
}

/// The one for this processor. Its name is the same in every release, so that it stays true after an update.
pub(super) fn package(release: &Release) -> Option<&File> {
    let name = format!("{APP_ID}-{}.AppImage", env::consts::ARCH);
    release.files.iter().find(|file| file.name == name)
}

impl AppImage {
    pub(super) fn why_by_hand(&self, release: &Release) -> Option<String> {
        if tempfile::tempfile_in(self.folder()).is_err() {
            let folder = self.folder().display();
            return Some(format!("The app may not change the folder “{folder}”, in which its AppImage is."));
        }
        let has_checksum = package(release).is_some_and(|file| file.sha256.is_some());
        (!has_checksum).then(|| UpdateError::NoChecksum.to_string())
    }

    /// Whatever goes wrong, the old one stays. The running app keeps it open for as long as it needs it.
    pub(super) fn install(&self, package: &Path, version: Version) -> Result<()> {
        // In the same folder, because only there one file can take the place of another at once.
        let mut new = tempfile::Builder::new().prefix(".previewplusplus-").tempfile_in(self.folder())?;
        io::copy(&mut fs::File::open(package)?, &mut new)?;
        new.as_file().sync_all()?;
        fs::set_permissions(new.path(), fs::metadata(&self.file)?.permissions())?;
        // Closed, because nothing starts while it is still being written.
        let new = new.into_temp_path();
        if version_of(&new) != Some(version) {
            return Err(UpdateError::Refused("The new version does not start here.".into()));
        }
        new.persist(&self.file).map_err(|error| error.error)?;
        Ok(())
    }

    fn folder(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new("/"))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::Install;
    use std::{os::unix::fs::PermissionsExt, process::Command};

    const NEW: Version = Version(9, 0, 0);

    fn release(names: &[&str]) -> Release {
        let file = |name: &&str| File { name: (*name).into(), url: String::new(), size: 1, sha256: Some("00".into()) };
        Release { version: NEW, files: names.iter().map(file).collect() }
    }

    /// Written by another process. A file that this one had open for writing could not be started while a
    /// different test is just starting something.
    fn program(path: &Path, says: &str) {
        let write = "printf '#!/bin/sh\\necho %s\\n' \"$1\" > \"$0\" && chmod 700 \"$0\"";
        assert!(Command::new("sh").arg("-c").arg(write).arg(path).arg(says).status().unwrap().success());
    }

    fn appimage(folder: &Path) -> AppImage {
        let file = folder.join("My Preview++.AppImage");
        program(&file, "0.1.0");
        AppImage { cache: folder.join("cache"), file }
    }

    #[test]
    fn the_appimage_for_this_processor_is_chosen() {
        let temp = tempfile::tempdir().unwrap();
        let install = Install::AppImage(appimage(temp.path()));
        let ours = format!("previewplusplus-{}.AppImage", env::consts::ARCH);
        let mut good = release(&["previewplusplus-9.0.0-1.fc45.x86_64.rpm", "SHA256SUMS", &ours]);
        assert_eq!(install.package(&good).unwrap().name, ours);
        assert_eq!(install.why_by_hand(&good), None);
        assert_eq!(install.newest(vec![release(&["previewplusplus-s390x.AppImage"])]), None);
        good.files[2].sha256 = None;
        assert!(install.why_by_hand(&good).unwrap().contains("checksum"));
    }

    #[test]
    fn the_new_one_takes_the_place_of_the_old_one() {
        let temp = tempfile::tempdir().unwrap();
        let appimage = appimage(temp.path());
        let package = temp.path().join("package");
        program(&package, "9.0.0");
        // As it comes from the internet.
        fs::set_permissions(&package, fs::Permissions::from_mode(0o600)).unwrap();
        Install::AppImage(appimage.clone()).install(&package, NEW).unwrap();
        assert_eq!(version_of(&appimage.file), Some(NEW));
        assert_eq!(fs::metadata(&appimage.file).unwrap().permissions().mode() & 0o777, 0o700, "as it was");
    }

    #[test]
    fn a_program_that_is_still_open_elsewhere_gets_a_moment() {
        let temp = tempfile::tempdir().unwrap();
        let appimage = appimage(temp.path());
        // Linux starts nothing that somebody can still write to.
        let open = fs::OpenOptions::new().append(true).open(&appimage.file).unwrap();
        let closing = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            drop(open);
        });
        assert_eq!(version_of(&appimage.file), Some(Version(0, 1, 0)));
        closing.join().unwrap();
    }

    #[test]
    fn one_that_does_not_run_here_changes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let appimage = appimage(temp.path());
        let package = temp.path().join("package");
        program(&package, "needs a newer system");
        let error = Install::AppImage(appimage.clone()).install(&package, NEW).unwrap_err();
        assert!(matches!(error, UpdateError::Refused(_)), "{error}");
        assert_eq!(version_of(&appimage.file), Some(Version(0, 1, 0)));
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2, "nothing is left behind");
    }

    #[test]
    fn a_folder_that_is_not_the_users_is_left_alone() {
        let appimage = AppImage { cache: "/cache".into(), file: "/proc/previewplusplus.AppImage".into() };
        assert!(appimage.why_by_hand(&release(&[])).unwrap().contains("“/proc”"));
    }
}
