//! The folders that the user added, and which song belongs to which of them.

use std::path::{Path, PathBuf};

/// A folder of the library, as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub path: PathBuf,
    /// Its songs, without the ones of another folder inside it. They stay while it is away.
    pub songs: usize,
    /// False while it cannot be listed, for example because its drive is not connected.
    pub is_available: bool,
}

/// The folder that a song belongs to: the nearest one around it.
pub(crate) fn owner<'a>(folders: &'a [PathBuf], song: &Path) -> Option<&'a PathBuf> {
    let around = folders.iter().filter(|folder| song.starts_with(folder));
    around.max_by_key(|folder| folder.components().count())
}
