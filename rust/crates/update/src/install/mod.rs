//! How the app came onto this computer, which decides how a new version gets there.

mod appimage;
mod fedora;
mod windows;

pub use appimage::AppImage;
pub use fedora::Fedora;
pub use windows::Windows;

use crate::{File, Release, Result, UpdateError, Version};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

#[derive(Clone, Debug)]
pub enum Install {
    /// The package for Fedora. It can install the next one.
    Fedora(Fedora),
    /// The AppImage. The next one takes its place.
    AppImage(AppImage),
    /// The installer for Windows. It can run the next one.
    Windows(Windows),
    /// Built from its source.
    Source,
    /// Not on this computer at all, but on a server or in a container that browsers talk to.
    Server,
}

impl Install {
    /// Finds out how the running desktop app was installed. Has to be asked before an update
    /// replaces the program. Packages will be downloaded to `cache`. `appimage` is the file that the app
    /// was started from, if it was one.
    pub fn here(cache: PathBuf, appimage: Option<PathBuf>) -> Self {
        if let Some(file) = appimage {
            Self::AppImage(AppImage { cache, file })
        } else if cfg!(windows) {
            Windows::here(cache).map_or(Self::Source, Self::Windows)
        } else {
            Fedora::here(cache).map_or(Self::Source, Self::Fedora)
        }
    }

    /// What to start after an update. `None` if this installation cannot update itself.
    pub fn program(&self) -> Option<&Path> {
        match self {
            Self::Fedora(fedora) => Some(&fedora.program),
            Self::AppImage(appimage) => Some(&appimage.file),
            Self::Windows(windows) => Some(&windows.program),
            Self::Source | Self::Server => None,
        }
    }

    /// Where a package can wait until it is installed.
    pub(crate) fn cache(&self) -> Option<&Path> {
        match self {
            Self::Fedora(fedora) => Some(&fedora.cache),
            Self::AppImage(appimage) => Some(&appimage.cache),
            Self::Windows(windows) => Some(&windows.cache),
            Self::Source | Self::Server => None,
        }
    }

    /// The newest release that is made for this installation.
    pub fn newest(&self, releases: Vec<Release>) -> Option<Release> {
        let fits = |release: &Release| self.cache().is_none() || self.package(release).is_some();
        releases.into_iter().filter(fits).max_by_key(|release| release.version)
    }

    /// The file that updates this installation.
    pub fn package<'a>(&self, release: &'a Release) -> Option<&'a File> {
        match self {
            Self::Fedora(fedora) => fedora.package(release),
            Self::AppImage(_) => appimage::package(release),
            Self::Windows(_) => windows::package(release),
            Self::Source | Self::Server => None,
        }
    }

    /// Why the user has to install `release` themselves, if so.
    pub fn why_by_hand(&self, release: &Release) -> Option<String> {
        match self {
            Self::Fedora(fedora) => fedora.why_by_hand(release),
            Self::AppImage(appimage) => appimage.why_by_hand(release),
            Self::Windows(_) => {
                let has_checksum = self.package(release).is_some_and(|file| file.sha256.is_some());
                (!has_checksum).then(|| UpdateError::NoChecksum.to_string())
            }
            Self::Source => Some("This one was built from its source, so it cannot replace itself.".into()),
            Self::Server => Some("This one runs on a server or in a container, and is updated there.".into()),
        }
    }

    /// Returns once the package is installed. The running app is not disturbed.
    pub(crate) fn install(&self, package: &Path, version: Version) -> Result<()> {
        match self {
            Self::Fedora(fedora) => fedora.install(package)?,
            Self::AppImage(appimage) => appimage.install(package, version)?,
            Self::Windows(_) => windows::install(package)?,
            Self::Source | Self::Server => {}
        }
        // What the program on the disk says, which after an update is not the running one.
        if self.program().and_then(version_of) == Some(version) { Ok(()) } else { Err(UpdateError::StillOld) }
    }
}

fn version_of(program: &Path) -> Option<Version> {
    let start = || Command::new(program).arg("--version").stdin(Stdio::null()).output();
    let mut output = start();
    // Whatever the app starts while a new version is being written has it open for a moment too. Linux does not start
    // it until then.
    for _ in 0..50 {
        if !matches!(&output, Err(error) if error.kind() == ErrorKind::ExecutableFileBusy) {
            break;
        }
        thread::sleep(Duration::from_millis(20));
        output = start();
    }
    let output = output.ok()?;
    String::from_utf8(output.stdout).ok()?.split_whitespace().last()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Version;

    #[test]
    fn without_a_package_every_release_counts() {
        let release = |minor| Release { version: Version(0, minor, 0), files: Vec::new() };
        let releases = vec![release(9), release(10), release(2)];
        for install in [Install::Source, Install::Server] {
            let newest = install.newest(releases.clone()).unwrap();
            assert_eq!(newest, release(10));
            assert!(install.package(&newest).is_none() && install.why_by_hand(&newest).is_some());
        }
    }
}
