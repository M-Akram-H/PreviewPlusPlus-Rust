//! Files that a cloud service such as OneDrive lists but keeps for itself until somebody opens them.

use std::path::Path;

/// Whether reading the file would download it first. Asking does not.
#[cfg(windows)]
pub fn is_offloaded(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    /// `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`
    const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
    std::fs::metadata(path).is_ok_and(|metadata| metadata.file_attributes() & RECALL_ON_DATA_ACCESS != 0)
}

/// Linux has no common way to tell.
#[cfg(not(windows))]
pub const fn is_offloaded(_: &Path) -> bool {
    false
}
