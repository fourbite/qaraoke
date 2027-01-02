//! The song that comes with the app, for somebody who has none yet.

mod midi;
mod song;

use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

use qaraoke_song::{Song, SongBytes};

/// The library calls the song by this name until it has read it.
pub const FILE_NAME: &str = "Auld Lang Syne.kar";

/// The song, for whoever needs no file of it.
pub fn song() -> Song {
    let file = song::file().unwrap_or_default();
    let song = SongBytes::Kar(file).read(None, Path::new(FILE_NAME));
    song.expect("the song is ours")
}

/// Puts the song into a folder, where it is a file like any other. A file that is there is left alone: people save their
/// own songs there, and the library does not read the same one again. Only one that was cut off while it was written is
/// made again.
pub fn write(folder: &Path) -> io::Result<()> {
    let path = folder.join(FILE_NAME);
    let song = song::file()?;
    fs::create_dir_all(folder)?;
    let Ok(there) = fs::read(&path) else {
        return File::create_new(path)?.write_all(&song);
    };
    if there != song && song.starts_with(&there) {
        fs::write(path, song)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
