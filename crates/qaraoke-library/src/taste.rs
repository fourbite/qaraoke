//! What people liked and what they sang. All of it is kept by path, whether the song is there or not.

use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};

use crate::{
    night::{ROOM, SungSong},
    queue::Queue,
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
    /// Not in the history. In another order each day.
    Never,
    /// Sung, but not in the last 30 days. In another order each day.
    LongAgo,
}

impl SongList {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Favourites,
        Self::Lately,
        Self::Most,
        Self::Never,
        Self::LongAgo,
    ];
}

/// In seconds.
pub(crate) const LONG_AGO: i64 = 30 * 24 * 60 * 60;

/// The moment at which somebody looks at a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    /// Since 1970.
    pub seconds: i64,
    /// Any number that is another one on each day of the user.
    pub day: i64,
}

impl Now {
    /// Where a song stands today in a list that has another order each day. It depends on nothing else, so
    /// the others stay where they are when a song comes or goes.
    pub(crate) fn place(self, path: &Path) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.day, path).hash(&mut hasher);
        hasher.finish()
    }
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
    /// The time of that entry, in seconds since 1970.
    pub at: i64,
}

/// One thing to save.
pub(crate) enum TasteChange {
    /// Whether the song is a favourite now.
    Favourite(PathBuf, bool),
    /// An entry of the history.
    Sung(SungSong),
    /// How many seconds of the song of an entry were heard.
    Heard(i64, u32),
    /// The score of an entry of the history, by its id.
    Score(i64, u8),
    /// All of it, without the entries that the user could not see yet, by their ids.
    ClearHistory(BTreeSet<i64>),
    /// Somebody sang or wants to, at this time.
    Singer(String, i64),
    /// Takes the name out of everything, with the queue as it is without it.
    ForgetSinger(String, Queue),
    /// Somebody made this song here.
    MadeHere(PathBuf),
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
    pub fn add(&mut self, path: &Path, at: i64) -> i64 {
        self.last_id = (self.last_id / ROOM + 1) * ROOM;
        let sung = self.sung.entry(path.to_owned()).or_default();
        sung.times += 1;
        sung.last = self.last_id;
        sung.at = at;
        self.last_id
    }

    /// What was kept for a song that was not here belongs to this path now, without the entries that were there
    /// already.
    pub fn found(&mut self, waiting: &Path, path: &Path, twice: u32) {
        if self.favourites.remove(waiting) {
            self.favourites.insert(path.to_owned());
        }
        if let Some(before) = self.sung.remove(waiting) {
            let sung = self.sung.entry(path.to_owned()).or_default();
            sung.times += before.times.saturating_sub(twice);
            // The one with the higher id is later.
            (sung.last, sung.at) = (sung.last, sung.at).max((before.last, before.at));
        }
    }

    /// The songs that were sung, the last one first.
    pub fn lately(&self) -> Vec<&Path> {
        self.by(|sung| Reverse(sung.last))
    }

    /// The songs that were sung, the one with the most times first, and of two the later one.
    pub fn most(&self) -> Vec<&Path> {
        self.by(|sung| Reverse((sung.times, sung.last)))
    }

    pub fn was_never_sung(&self, path: &Path) -> bool {
        !self.sung.contains_key(path)
    }

    pub fn was_sung_long_ago(&self, path: &Path, now: Now) -> bool {
        let sung = self.sung.get(path);
        sung.is_some_and(|sung| sung.at <= now.seconds - LONG_AGO)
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
        let sung = Sung {
            times: 2,
            last: 7 * ROOM + 1,
            at: 100,
        };
        let mut taste = Taste::new(HashSet::new(), HashMap::from([(song.to_owned(), sung)]));
        assert_eq!(taste.add(song, 200), 8 * ROOM);
        taste.sung.clear();
        assert_eq!(taste.add(song, 300), 9 * ROOM);
        let sung = Sung {
            times: 1,
            last: 9 * ROOM,
            at: 300,
        };
        assert_eq!(taste.sung[song], sung);
    }

    #[test]
    fn a_song_that_is_found_has_what_was_sung_before_and_after() {
        let [waiting, song] = ["waiting", "song"].map(Path::new);
        let found = |before: Sung, here: Option<Sung>, twice| {
            let before = (waiting.to_owned(), before);
            let here = here.map(|here| (song.to_owned(), here));
            let sung = [before].into_iter().chain(here).collect();
            let mut taste = Taste::new(HashSet::from([waiting.to_owned()]), sung);
            taste.found(waiting, song, twice);
            assert_eq!(taste.favourites, HashSet::from([song.to_owned()]));
            assert!(taste.was_never_sung(waiting));
            let sung = taste.sung[song];
            (sung.times, sung.last, sung.at)
        };
        let sung = |times, last, at| Sung { times, last, at };
        assert_eq!(found(sung(2, 7, 100), None, 0), (2, 7, 100));
        let later = sung(3, 9, 50);
        assert_eq!(found(sung(2, 7, 100), Some(later), 0), (5, 9, 50));
        assert_eq!(found(sung(2, 7, 100), Some(later), 1), (4, 9, 50));
        let earlier = sung(3, 5, 300);
        assert_eq!(found(sung(2, 7, 100), Some(earlier), 2), (3, 7, 100));
    }
}
