//! Creating, renaming, moving and copying.

use crate::{
    Folder, LibraryError, Result, check_name, move_file,
    names::{free_copy, free_path},
    real_path, write_new,
};
use model::{document::DocumentKind, file::join};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// "a/b/c" creates the folders on the way as well.
pub fn create_folder(folder: &Folder, parent: &str, name: &str) -> Result<String> {
    let Some((outer, name)) = name.split_once('/') else {
        let path = free_path(&folder.existing(parent)?, check_name(name)?);
        fs::create_dir(&path)?;
        return relative(folder, &path);
    };
    let path = folder.existing(parent)?.join(check_name(outer)?);
    if !path.exists() {
        fs::create_dir(&path)?;
    }
    // The next round checks this one, which may be a link that leads somewhere else.
    create_folder(folder, &join(parent, outer), name)
}

/// Like [`create_file`], but "a/b/c" creates the folders on the way as well.
pub fn create_nested(folder: &Folder, parent: &str, name: &str, extension: &str, bytes: &[u8]) -> Result<String> {
    let Some((outer, name)) = name.split_once('/') else {
        return create_file(folder, parent, name, extension, bytes);
    };
    let path = folder.existing(parent)?.join(check_name(outer)?);
    if !path.exists() {
        fs::create_dir(&path)?;
    }
    create_nested(folder, &join(parent, outer), name, extension, bytes)
}

/// Adds `extension` unless the name already ends in it.
pub fn create_file(folder: &Folder, parent: &str, name: &str, extension: &str, bytes: &[u8]) -> Result<String> {
    let name = check_name(name)?;
    let has_extension = name.to_lowercase().ends_with(&format!(".{extension}"));
    let name = if has_extension { name.to_owned() } else { format!("{name}.{extension}") };
    write_new(folder, parent, &name, bytes)
}

pub fn rename(folder: &Folder, path: &str, name: &str) -> Result<String> {
    let source = movable(folder, path)?;
    let target = source.with_file_name(with_extension(&source, check_name(name)?));
    // On a case-insensitive disk "Notes.md" already exists when renaming "notes.md".
    let same_file = real_path(&target).is_ok_and(|existing| existing == source);
    if target.exists() && !same_file {
        return Err(LibraryError::AlreadyExists);
    }
    move_file(&source, &target)?;
    relative(folder, &target)
}

/// Leaving the extension out means "keep it", not "make this file unreadable". From one kind of text
/// to another it can change, as from `notes.txt` to `notes.py`.
pub fn with_extension(source: &Path, name: &str) -> String {
    let is_plain = |kind: DocumentKind| kind.is_editable_text() && kind != DocumentKind::Rtf;
    let is_known = |path: &str| DocumentKind::detect(path).is_some_and(is_plain);
    if is_known(name) && DocumentKind::opens_as(&source.to_string_lossy()).is_some_and(is_plain) {
        return name.trim_end().to_owned();
    }
    match source.extension().and_then(|extension| extension.to_str()) {
        Some(extension)
            if source.is_file() && !name.to_lowercase().ends_with(&format!(".{}", extension.to_lowercase())) =>
        {
            format!("{}.{extension}", name.trim_end())
        }
        _ => name.to_owned(),
    }
}

pub fn move_to(folder: &Folder, path: &str, destination: &str) -> Result<String> {
    let source = movable(folder, path)?;
    let destination = folder.existing(destination)?;
    if destination.starts_with(&source) {
        return Err(LibraryError::IntoItself);
    }
    if source.parent() == Some(&destination) {
        return relative(folder, &source);
    }
    let target = destination.join(source.file_name().unwrap_or_default());
    if target.exists() {
        return Err(LibraryError::AlreadyExists);
    }
    move_file(&source, &target)?;
    relative(folder, &target)
}

/// Makes a copy of a file or folder beside it.
pub fn duplicate(folder: &Folder, path: &str) -> Result<String> {
    let source = movable(folder, path)?;
    let target = free_copy(source.parent().unwrap_or(folder.root()), name_of(&source)?, source.is_dir());
    copy(&source, &target)?;
    relative(folder, &target)
}

/// Copies `source`, which may come from anywhere, into a folder of the workspace.
pub fn paste(folder: &Folder, source: &Path, destination: &str) -> Result<String> {
    let source = real_path(source)?;
    let destination = folder.existing(destination)?;
    if destination.starts_with(&source) && source.parent() != Some(&destination) {
        return Err(LibraryError::IntoItself);
    }
    let name = name_of(&source)?;
    let direct = destination.join(name);
    let is_taken = direct.symlink_metadata().is_ok();
    let target = if is_taken { free_copy(&destination, name, source.is_dir()) } else { direct };
    copy(&source, &target)?;
    relative(folder, &target)
}

/// With everything in it. Links stay links, so a folder that contains itself comes to an end.
fn copy(source: &Path, target: &Path) -> Result<()> {
    let kind = source.symlink_metadata()?.file_type();
    if kind.is_dir() {
        // Listed first: the copy might land in the folder that is being copied.
        let entries: Vec<_> = fs::read_dir(source)?.collect::<std::io::Result<_>>()?;
        fs::create_dir(target)?;
        for entry in entries {
            copy(&entry.path(), &target.join(entry.file_name()))?;
        }
    } else if kind.is_symlink() {
        copy_link(source, target)?;
    } else {
        fs::copy(source, target)?;
    }
    Ok(())
}

#[cfg(unix)]
fn copy_link(source: &Path, target: &Path) -> Result<()> {
    Ok(std::os::unix::fs::symlink(fs::read_link(source)?, target)?)
}

#[cfg(not(unix))]
fn copy_link(source: &Path, target: &Path) -> Result<()> {
    fs::copy(source, target)?;
    Ok(())
}

fn name_of(path: &Path) -> Result<&str> {
    path.file_name().and_then(|name| name.to_str()).ok_or(LibraryError::NotFound)
}

/// The entry itself, not what a symlink points to, and never the workspace's own folder.
pub fn movable(folder: &Folder, path: &str) -> Result<PathBuf> {
    folder.existing(path)?;
    let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
    // Without a parent, an absolute path is in the topmost folder of the disk.
    if name.is_empty() || name == "." || path.starts_with('/') && parent.is_empty() {
        return Err(LibraryError::OutsideWorkspace);
    }
    Ok(folder.existing(parent)?.join(name))
}

fn relative(folder: &Folder, path: &Path) -> Result<String> {
    folder.relative(path).ok_or(LibraryError::OutsideWorkspace)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Folder) {
        let temp = tempfile::tempdir().unwrap();
        let folder = Folder::open(temp.path()).unwrap();
        create_folder(&folder, "", "Week 1").unwrap();
        create_file(&folder, "Week 1", "notes", "md", b"# Hi").unwrap();
        (temp, folder)
    }

    #[test]
    fn creating_never_overwrites() {
        let (_temp, folder) = setup();
        assert_eq!(create_file(&folder, "Week 1", "notes.md", "md", b"").unwrap(), "Week 1/notes 2.md");
        assert_eq!(create_folder(&folder, "", "Week 1").unwrap(), "Week 1 2");
    }

    #[test]
    fn nested_folders_stay_inside() {
        let (temp, folder) = setup();
        assert_eq!(create_folder(&folder, "Week 1", "a/b/c").unwrap(), "Week 1/a/b/c");
        assert_eq!(create_folder(&folder, "Week 1", "a/d").unwrap(), "Week 1/a/d");
        assert!(create_folder(&folder, "", "../x").is_err());
        #[cfg(unix)]
        {
            let outside = tempfile::tempdir().unwrap();
            std::os::unix::fs::symlink(outside.path(), temp.path().join("link")).unwrap();
            assert!(create_folder(&folder, "", "link/x").is_err());
            assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
        }
        drop(temp);
    }

    #[test]
    fn a_file_brings_its_folders_along() {
        let (temp, folder) = setup();
        let create = |name: &str| create_nested(&folder, "", name, "md", b"text");
        assert_eq!(create("Journal/2026/03.05.md").unwrap(), "Journal/2026/03.05.md");
        assert_eq!(create("Journal/2026/03.06").unwrap(), "Journal/2026/03.06.md");
        assert_eq!(fs::read(temp.path().join("Journal/2026/03.06.md")).unwrap(), b"text");
        assert!(create("../x").is_err() && create("Journal/../../x").is_err());
    }

    #[test]
    fn renaming_keeps_the_extension_and_refuses_taken_names() {
        let (_temp, folder) = setup();
        assert_eq!(rename(&folder, "Week 1/notes.md", "Summary").unwrap(), "Week 1/Summary.md");
        create_file(&folder, "Week 1", "other", "md", b"").unwrap();
        assert!(matches!(rename(&folder, "Week 1/other.md", "Summary.md"), Err(LibraryError::AlreadyExists)));
    }

    #[test]
    fn moving_checks_the_destination() {
        let (_temp, folder) = setup();
        assert_eq!(move_to(&folder, "Week 1/notes.md", "").unwrap(), "notes.md");
        create_folder(&folder, "Week 1", "Inner").unwrap();
        assert!(matches!(move_to(&folder, "Week 1", "Week 1/Inner"), Err(LibraryError::IntoItself)));
        assert!(move_to(&folder, "", "Week 1").is_err());
        assert!(move_to(&folder, "notes.md", "../").is_err());
    }

    #[test]
    fn duplicates_sit_beside_the_original() {
        let (temp, folder) = setup();
        assert_eq!(duplicate(&folder, "Week 1/notes.md").unwrap(), "Week 1/notes copy.md");
        assert_eq!(duplicate(&folder, "Week 1").unwrap(), "Week 1 copy");
        assert_eq!(duplicate(&folder, "Week 1").unwrap(), "Week 1 copy 2");
        assert_eq!(fs::read_to_string(temp.path().join("Week 1 copy 2/notes copy.md")).unwrap(), "# Hi");
        assert!(duplicate(&folder, "").is_err());
    }

    #[test]
    fn pasted_files_keep_their_name_if_they_can() {
        let (temp, folder) = setup();
        let elsewhere = tempfile::tempdir().unwrap();
        let file = elsewhere.path().join("notes.md");
        fs::write(&file, "other").unwrap();
        assert_eq!(paste(&folder, &file, "").unwrap(), "notes.md");
        assert_eq!(paste(&folder, &file, "Week 1").unwrap(), "Week 1/notes copy.md");
        let week = temp.path().join("Week 1");
        assert_eq!(paste(&folder, &week, "").unwrap(), "Week 1 copy");
        assert!(matches!(paste(&folder, &week, "Week 1"), Err(LibraryError::IntoItself)));
        assert!(paste(&folder, &file, "../").is_err());
    }
}
