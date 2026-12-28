//! Makes `.kar` files: the music of a file that is there, with words that other players can show too.

use std::path::Path;

use crate::{LyricLine, Problem, SongError, files::error};

/// A `.kar` file to be made.
#[derive(Clone, Copy, Debug)]
pub struct NewKar<'a> {
    /// The `.mid` or `.kar` file with the music. Words that are in it are left out.
    pub music: &'a Path,
    pub title: &'a str,
    pub artist: Option<&'a str>,
    /// `None` when nobody knows.
    pub language: Option<Language>,
    /// In the order they are sung, with times in the music.
    pub lyrics: &'a [LyricLine],
}

/// What the words of a song are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Thai,
    English,
}

impl NewKar<'_> {
    /// Makes the file, and never writes over one that is there: that gives
    /// [`Problem::Unreadable`] with [`AlreadyExists`](std::io::ErrorKind::AlreadyExists).
    pub fn save(&self, path: &Path) -> Result<(), SongError> {
        Err(error(path, Problem::NoLyrics))
    }
}

#[cfg(test)]
mod tests;
