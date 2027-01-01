//! What the library knows about a song, and how it learns it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Reads the files of songs, in the background.
///
/// A panic in it skips the file with the reason `panic`, and the scan goes on with the same reader.
pub trait SongReader: Send + 'static {
    /// A new scan begins. What the reader remembers of the folders may be old by now.
    fn scan_starts(&self) {}

    /// The files of the song that starts at this path, or `None` when no song does.
    ///
    /// Every scan asks this for every file, so it does not open them.
    fn files(&self, path: &Path) -> Option<Result<Vec<PathBuf>, ReadError>>;

    /// What this file needs besides the reader itself, when that can come, go or become another one, such as a plugin.
    /// Every scan asks this too. With another one, the song is read again. While there is none and
    /// [`SongReader::files`] finds no song, a file that was read before is out of reach and not gone, also when it was skipped.
    fn helper(&self, _: &Path) -> Option<String> {
        None
    }

    /// `helper` is what [`SongReader::helper`] gave just before, and the song is remembered as one that it read. When
    /// it is not there any more, the answer is [`ReadError::Cancelled`]. `encoding` is the choice of the user, from
    /// [`SongSettings`].
    fn read(
        &self,
        path: &Path,
        helper: Option<&str>,
        encoding: Option<&str>,
    ) -> Result<SongDetails, ReadError>;
}

/// Why a song cannot be sung. The library keeps the reason as it is, for the app to put in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// It stays like this until one of the files changes.
    Broken(String),
    /// A file could not be opened or read this time.
    Unreadable(String),
    /// Nobody wanted the answer any more. This says nothing about the song, so everything stays as it is.
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongDetails {
    pub title: String,
    pub artist: Option<String>,
    pub code: Option<String>,
    /// What is sung, with a line of text for each line of the song. All of it stays in memory, so the reader
    /// sets a limit.
    pub lyrics: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// The file it starts with. Everything about a song is kept under this path.
    pub path: PathBuf,
    pub title: String,
    pub artist: Option<String>,
    /// The number people type to find it.
    pub code: Option<String>,
    /// False while its folder is not connected.
    pub is_available: bool,
}

/// What is remembered for one song. The order means nothing, but it is the same on every computer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SongSettings {
    /// In semitones.
    pub key: i8,
    /// In percent.
    pub speed: u8,
    pub has_guide_melody: bool,
    /// From 1 to 16. `None` leaves it to the guess.
    pub guide_channel: Option<u8>,
    /// Later when positive.
    pub lyric_offset_ms: i32,
    /// `None` leaves it to the reader.
    pub encoding: Option<String>,
}

impl Default for SongSettings {
    fn default() -> Self {
        Self {
            key: 0,
            speed: 100,
            has_guide_melody: true,
            guide_channel: None,
            lyric_offset_ms: 0,
            encoding: None,
        }
    }
}

/// What a scan has seen so far, in all the folders it goes through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScanProgress {
    /// Songs that can be sung, with the added ones.
    pub songs: usize,
    /// Songs that were not there before.
    pub added: usize,
    /// Files that cannot be read.
    pub skipped: usize,
}

/// Something to tell the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    ScanFinished(ScanProgress),
    /// The database was damaged. It is now at this path, and a new one is in use.
    DatabaseReplaced(PathBuf),
    /// Changes are not on disk, with the reason for a log. It comes once, until saving works again.
    NotSaved(String),
}
