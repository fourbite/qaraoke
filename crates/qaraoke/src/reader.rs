//! Reads the songs for the library.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};

use qaraoke_engine::guess_melody;
use qaraoke_library::{ReadError, SongDetails, SongReader};
use qaraoke_song::{
    Channel, Encoding, MidiError, MusicFile, Part, Problem, Song, SongError, SongFiles, SongFinder,
};

/// How much of the lyrics the search keeps for one song, in bytes. A long song in Thai has less than this. The
/// lyrics of all songs are in memory, so a file with much more must not fill it.
const MAX_LYRICS: usize = 16 * 1024;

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
            lyrics: lyrics(&song),
            title: song.title,
            artist: song.artist,
            code: song.code,
        })
    }
}

/// The words of a song, each of its lines on one line.
fn lyrics(song: &Song) -> String {
    let mut text = String::new();
    for line in song.lyrics.iter().map(|line| line.text()) {
        if text.len() + line.len() >= MAX_LYRICS {
            break;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(line);
    }
    text
}

/// Reads all of one song, to sing it.
pub fn read_song(path: &Path, encoding: Option<&str>) -> Result<(Song, Melody), SongError> {
    let song = SongFiles::find(path)?.read(encoding.and_then(encoding_named))?;
    let melody = Melody::find(&song);
    Ok((song, melody))
}

/// Reads a file to put words on its music, or to correct them.
pub fn read_music(path: &Path, encoding: Option<&str>) -> Result<MusicFile, SongError> {
    MusicFile::open(path, encoding.and_then(encoding_named))
}

/// The channels that can be the guide melody of a song.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Melody {
    /// The one that fits the words. Many songs have none.
    pub guess: Option<Channel>,
    /// Every one with notes, except the drums.
    pub channels: Vec<Channel>,
}

impl Melody {
    fn find(song: &Song) -> Self {
        let characters = song.lyrics.iter().flat_map(|line| line.characters());
        let syllables: Vec<_> = characters.map(|character| character.start).collect();
        let has_notes = |channel: &Channel| {
            let mut events = song.music.events().iter();
            events.any(|event| event.channel == *channel && event.message.is_note())
        };
        let channels = Channel::all().filter(|channel| *channel != Channel::DRUMS);
        Self {
            guess: guess_melody(&song.music, &syllables),
            channels: channels.filter(has_notes).collect(),
        }
    }
}

/// Every encoding that the user can choose, as the settings of a song have it.
pub const ENCODINGS: [&str; 2] = ["utf-8", "windows-874"];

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
        Problem::TooLarge => TOO_LARGE,
        Problem::Midi(error) => midi_reason(error),
        Problem::NoLyrics => "no-lyrics",
        Problem::Missing(part) => of_part(part, "words-missing", "times-missing"),
        Problem::CutOff(part) => of_part(part, "words-cut-off", "times-cut-off"),
    }
}

fn of_part(part: Part, words: &'static str, times: &'static str) -> &'static str {
    match part {
        Part::Words => words,
        Part::Times => times,
    }
}

const TOO_LARGE: &str = "too-large";

fn midi_reason(error: MidiError) -> &'static str {
    match error {
        MidiError::TooLarge | MidiError::TooLong => TOO_LARGE,
        MidiError::CutOff => "music-cut-off",
        MidiError::NotMidi(_) => "not-midi",
        MidiError::FrameTiming | MidiError::ManySongs => "midi-kind",
        MidiError::NoNotes => "no-notes",
    }
}

#[cfg(test)]
mod tests;
