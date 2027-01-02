//! What the server knows about the party: only this.

use std::path::{Path, PathBuf};

/// What phones can do, apart from a search. The app does it, on the thread that has the library.
///
/// The [`Remote`](crate::Remote) must not be dropped in here.
pub trait Party {
    fn queue(&self) -> Queue;

    /// Puts a song at the end of the queue and gives the id of its place, or `None` when the song is gone.
    /// The name is only for this song, and not for the ones that somebody adds at the computer.
    fn add(&mut self, song: &Path, singer: &str) -> Option<u64>;

    /// Takes a song that waits out of the queue.
    fn remove(&mut self, id: u64);

    /// What guests have on their phones besides the songs, as it is at this moment.
    fn panels(&self) -> Vec<Panel>;

    /// Hands over what a guest sent to one of the [`panels`](Self::panels). Gives `false` when that one has no time for it.
    fn tell(&mut self, message: &Message) -> bool;
}

/// Buttons and a line to write in, for something that runs next to the songs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Panel {
    /// Is never used again for another one while the server runs.
    pub id: u64,
    /// Whose it is, in both languages.
    pub thai: String,
    pub english: String,
    /// The name of each, which is there once.
    pub buttons: Vec<String>,
    /// Whether guests can write a text.
    pub write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The [`Panel::id`].
    pub to: u64,
    /// The one that the guest gave.
    pub name: String,
    pub what: Sent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    /// The name of the button that the guest pressed.
    Button(String),
    Text(String),
}

impl Panel {
    /// Whether it has room for that. A page can be older than the panel, and a request can come from something else.
    pub(crate) fn takes(&self, message: &Message) -> bool {
        self.id == message.to
            && match &message.what {
                Sent::Button(name) => self.buttons.contains(name),
                Sent::Text(_) => self.write,
            }
    }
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
