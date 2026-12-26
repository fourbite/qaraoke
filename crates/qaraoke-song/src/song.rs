//! A song as the rest of the app knows it, whatever kind of file it came from.

use std::{error::Error, fmt, io, path::PathBuf};

use crate::{Encoding, LyricLine, MidiError, Music};

/// The lyrics of a long song take some 10 KB.
pub(crate) const MAX_LYRIC_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// The name of the file when the song does not say its title.
    pub title: String,
    pub artist: Option<String>,
    /// The number people type to find an NCN song.
    pub code: Option<String>,
    /// In the order they are sung. There is always at least one.
    pub lyrics: Vec<LyricLine>,
    pub music: Music,
    /// How the text was read: the choice of the caller, or the guess.
    pub encoding: Encoding,
}

/// Why a song cannot be read. Its text names the file, so only the `problem` may go in the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongError {
    /// The file with the problem.
    pub path: PathBuf,
    pub problem: Problem,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Neither a `.kar` nor a `.mid` file.
    NotASong,
    Unreadable(io::ErrorKind),
    TooLarge,
    Midi(MidiError),
    NoLyrics,
    /// A file of an NCN song is not there.
    Missing(Part),
    /// The end is not there.
    CutOff(Part),
}

/// What a song has besides its music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The `.lyr` file of an NCN song.
    Words,
    /// The `.cur` file of an NCN song.
    Times,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotASong => "not a .kar or .mid file",
            Self::Unreadable(kind) => return write!(f, "the file cannot be opened: {kind}"),
            Self::TooLarge => "the file is too large for a song",
            Self::Midi(error) => return error.fmt(f),
            Self::NoLyrics => "the song has no timed words",
            Self::Missing(part) => return write!(f, "the file with the {part} is missing"),
            Self::CutOff(part) => return write!(f, "the end of the {part} is missing"),
        })
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Words => "words",
            Self::Times => "times",
        })
    }
}

impl fmt::Display for SongError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.problem)
    }
}

impl Error for SongError {}
