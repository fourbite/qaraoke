//! What people liked and what they sang. All of it is kept by path, whether the song is there or not.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

/// Which songs to look through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SongList {
    /// By title.
    #[default]
    All,
    /// By title.
    Favourites,
    /// The song that was sung last goes first.
    Lately,
    /// The song that was sung most goes first.
    Most,
}

impl SongList {
    pub const ALL: [Self; 4] = [Self::All, Self::Favourites, Self::Lately, Self::Most];
}

#[derive(Default)]
pub(crate) struct Taste {
    pub favourites: HashSet<PathBuf>,
    pub sung: HashMap<PathBuf, Sung>,
}

/// What the history says about one song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sung {
    pub times: u32,
    /// The id of its last entry. A higher one is later, also when the clock was put back.
    pub last: i64,
}

/// One thing to save.
pub(crate) enum TasteChange {
    /// Whether the song is a favourite now.
    Favourite(PathBuf, bool),
    /// An entry of the history, with the time in seconds since 1970.
    Sung {
        id: i64,
        path: PathBuf,
        at: i64,
    },
    ClearHistory,
}

impl Taste {
    /// Gives whether it is a favourite now.
    pub fn toggle_favourite(&mut self, path: &Path) -> bool {
        let is_new = !self.favourites.remove(path);
        if is_new {
            self.favourites.insert(path.to_owned());
        }
        is_new
    }

    /// Adds a song to the end of the history and gives the id of its entry.
    pub fn add(&mut self, path: &Path) -> i64 {
        let last = self.sung.values().map(|sung| sung.last).max();
        let id = last.unwrap_or_default() + 1;
        let sung = self.sung.entry(path.to_owned()).or_default();
        sung.times += 1;
        sung.last = id;
        id
    }

    /// The songs that were sung, the last one first.
    pub fn lately(&self) -> Vec<&Path> {
        self.by(|sung| Reverse(sung.last))
    }

    /// The songs that were sung, the one with the most times first, and of two the later one.
    pub fn most(&self) -> Vec<&Path> {
        self.by(|sung| Reverse((sung.times, sung.last)))
    }

    fn by<K: Ord>(&self, key: impl Fn(&Sung) -> K) -> Vec<&Path> {
        let mut sung: Vec<_> = self.sung.iter().collect();
        sung.sort_unstable_by_key(|(_, sung)| key(sung));
        sung.into_iter().map(|(path, _)| path.as_path()).collect()
    }
}
