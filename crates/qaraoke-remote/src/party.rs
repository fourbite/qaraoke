//! What the server knows about the party: only this.

use std::path::{Path, PathBuf};

/// What phones can do. The app does it, on the thread that has the library.
///
/// The [`Remote`](crate::Remote) must not be dropped in here.
pub trait Party {
    /// The songs with this text that can be sung now, the best first, and not more than `most`. Without a
    /// text, all songs.
    fn search(&self, text: &str, most: usize) -> Vec<Song>;

    fn queue(&self) -> Queue;

    /// Puts a song at the end of the queue and gives the id of its place, or `None` when the song is gone.
    /// The name is only for this song, and not for the ones that somebody adds at the computer.
    fn add(&mut self, song: &Path, singer: &str) -> Option<u64>;

    /// Takes a song that waits out of the queue.
    fn remove(&mut self, id: u64);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// Phones never see it. They get a number for it.
    pub path: PathBuf,
    pub title: String,
    pub artist: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    /// The song on the stage.
    pub on: Option<Place>,
    /// The next one first.
    pub waiting: Vec<Place>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Is never used again for another place while the server runs.
    pub id: u64,
    pub title: String,
    pub artist: Option<String>,
    pub singer: Option<String>,
}
