//! The songs that come with the app, for somebody who has none yet.

mod auld_lang_syne;
mod band;
mod deck_the_halls;
mod happy_birthday;
mod lao_duang_duean;
mod midi;
mod samakkhi_chumnum;

use std::{fs, io, path::Path};

use band::Song;

/// The one that is offered. The library calls it by this name until it has read it.
pub const FILE_NAME: &str = FIRST.file_name;

const FIRST: &Song = &auld_lang_syne::AULD_LANG_SYNE;

/// The ones that are in the list after that.
const OTHERS: &[&Song] = &[
    &lao_duang_duean::LAO_DUANG_DUEAN,
    &samakkhi_chumnum::SAMAKKHI_CHUMNUM,
    &happy_birthday::HAPPY_BIRTHDAY,
    &deck_the_halls::DECK_THE_HALLS,
];

/// Puts the songs into a folder, where they are files like any other. The offered one can be sung without the
/// others, so only its error counts.
pub fn write(folder: &Path) -> io::Result<()> {
    write_song(FIRST, folder)?;
    for song in OTHERS {
        let _ = write_song(song, folder);
    }
    Ok(())
}

/// The same file is left alone, so that the library does not read it again.
fn write_song(song: &Song, folder: &Path) -> io::Result<()> {
    let path = folder.join(song.file_name);
    let song = song.file()?;
    if fs::read(&path).is_ok_and(|there| there == song) {
        return Ok(());
    }
    fs::create_dir_all(folder)?;
    fs::write(path, song)
}

#[cfg(test)]
mod tests;
