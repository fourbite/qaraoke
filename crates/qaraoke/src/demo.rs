//! The song that comes with the app, for somebody who has none yet.

mod midi;
mod song;

use std::{fs, io, path::Path};

/// The library calls the song by this name until it has read it.
pub const FILE_NAME: &str = "Auld Lang Syne.kar";

/// Puts the song into a folder, where it is a file like any other. The same file is left alone, so that
/// the library does not read it again.
pub fn write(folder: &Path) -> io::Result<()> {
    let path = folder.join(FILE_NAME);
    let song = song::file()?;
    if fs::read(&path).is_ok_and(|there| there == song) {
        return Ok(());
    }
    fs::create_dir_all(folder)?;
    fs::write(path, song)
}

#[cfg(test)]
mod tests;
