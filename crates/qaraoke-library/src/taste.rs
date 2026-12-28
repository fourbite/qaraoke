//! What people liked and what they sang. All of it is kept by path, whether the song is there or not.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::queue::Queue;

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
    /// The highest id that was ever used. It does not go back when the history is cleared: should the disk be
    /// full then, the old entries are still there, and a new one must not take the place of one of them.
    last_id: i64,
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
        singer: Option<String>,
        at: i64,
    },
    ClearHistory,
    /// Somebody sang or wants to, at this time.
    Singer(String, i64),
    /// Takes the name out of everything, with the queue as it is without it.
    ForgetSinger(String, Queue),
}

impl Taste {
    pub fn new(favourites: HashSet<PathBuf>, sung: HashMap<PathBuf, Sung>) -> Self {
        let last_id = sung.values().map(|sung| sung.last).max();
        Self {
            favourites,
            sung,
            last_id: last_id.unwrap_or_default(),
        }
    }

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
        self.last_id += 1;
        let sung = self.sung.entry(path.to_owned()).or_default();
        sung.times += 1;
        sung.last = self.last_id;
        self.last_id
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_never_takes_the_id_of_one_that_may_still_be_on_disk() {
        let song = Path::new("a");
        let sung = Sung { times: 2, last: 7 };
        let mut taste = Taste::new(HashSet::new(), HashMap::from([(song.to_owned(), sung)]));
        assert_eq!(taste.add(song), 8);
        taste.sung.clear();
        assert_eq!(taste.add(song), 9);
        assert_eq!(taste.sung[song], Sung { times: 1, last: 9 });
    }
}
