//! Reads the songs for the library.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};

use qaraoke_library::{ReadError, SongDetails, SongReader};
use qaraoke_song::{Encoding, MidiError, Part, Problem, Song, SongError, SongFiles, SongFinder};

/// Reads `.kar` and NCN songs.
#[derive(Default)]
pub struct Reader {
    finder: RefCell<SongFinder>,
}

impl SongReader for Reader {
    fn scan_starts(&self) {
        self.finder.take();
    }

    fn files(&self, path: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
        match self.finder.borrow_mut().find(path) {
            Ok(SongFiles::Kar(kar)) => Some(Ok(vec![kar])),
            Ok(SongFiles::Ncn { mid, lyr, cur }) => Some(Ok(vec![mid, lyr, cur])),
            Err(error) if error.problem == Problem::NotASong => None,
            Err(error) => Some(Err(read_error(&error))),
        }
    }

    fn read(&self, path: &Path, encoding: Option<&str>) -> Result<SongDetails, ReadError> {
        let files = self.finder.borrow_mut().find(path);
        let song = files.and_then(|files| files.read(encoding.and_then(encoding_named)));
        let song = song.map_err(|error| read_error(&error))?;
        Ok(SongDetails {
            title: song.title,
            artist: song.artist,
            code: song.code,
        })
    }
}

/// Reads all of one song, to sing it.
pub fn read_song(path: &Path, encoding: Option<&str>) -> Result<Song, SongError> {
    SongFiles::find(path)?.read(encoding.and_then(encoding_named))
}

/// The encoding as the settings of a song have it. One that is not known is left to the guess.
fn encoding_named(name: &str) -> Option<Encoding> {
    match name {
        "utf-8" => Some(Encoding::Utf8),
        "windows-874" => Some(Encoding::Windows874),
        _ => None,
    }
}

/// A file that cannot be read this time says nothing about the song, so the library must not take it
/// for a broken one.
fn read_error(error: &SongError) -> ReadError {
    let reason = reason(error.problem).to_owned();
    match error.problem {
        Problem::Unreadable(_) => ReadError::Unreadable(reason),
        _ => ReadError::Broken(reason),
    }
}

/// A short code for the library to keep. [`crate::words::reason`] has its text.
pub fn reason(problem: Problem) -> &'static str {
    match problem {
        Problem::NotASong => "not-a-song",
        Problem::Unreadable(_) => "unreadable",
        Problem::TooLarge | Problem::Midi(MidiError::TooLarge | MidiError::TooLong) => "too-large",
        Problem::Midi(MidiError::CutOff) => "music-cut-off",
        Problem::Midi(MidiError::NotMidi(_)) => "not-midi",
        Problem::Midi(MidiError::FrameTiming | MidiError::ManySongs) => "midi-kind",
        Problem::Midi(MidiError::NoNotes) => "no-notes",
        Problem::NoLyrics => "no-lyrics",
        Problem::Missing(Part::Words) => "words-missing",
        Problem::Missing(Part::Times) => "times-missing",
        Problem::CutOff(Part::Words) => "words-cut-off",
        Problem::CutOff(Part::Times) => "times-cut-off",
    }
}

#[cfg(test)]
mod tests;
