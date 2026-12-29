//! The last night of singing, for the summary at its end.

use std::{
    cmp::Reverse,
    collections::{HashMap, VecDeque},
    hash::Hash,
    path::{Path, PathBuf},
};

/// A night begins with the first song after this many seconds without one.
const GAP: u64 = 6 * 60 * 60;

/// An entry of the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SungSong {
    pub id: i64,
    pub path: PathBuf,
    pub singer: Option<String>,
    /// In seconds since 1970.
    pub at: i64,
    /// How much of it was heard, in seconds. It is 0 in an entry from before this was kept.
    pub seconds: u32,
}

/// The songs of the last night, also when it is over. It stays until the next one begins.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Night(VecDeque<SungSong>);

impl Night {
    /// Puts a song in front, which was sung before all others here. Gives whether it is of this night.
    pub(crate) fn put_before(&mut self, song: SungSong) -> bool {
        let is_in_it = self.0.front().is_none_or(|first| !is_apart(&song, first));
        if is_in_it {
            self.0.push_front(song);
        }
        is_in_it
    }

    /// Adds the song that was sung last. It may begin a new night.
    pub(crate) fn add(&mut self, song: SungSong) {
        if self.0.back().is_some_and(|last| is_apart(last, &song)) {
            self.0.clear();
        }
        self.0.push_back(song);
    }

    /// Does nothing for an entry that is gone.
    pub(crate) fn set_heard(&mut self, id: i64, seconds: u32) {
        if let Some(song) = self.0.iter_mut().find(|song| song.id == id) {
            song.seconds = seconds;
        }
    }

    /// A song that was not here is at this path now. An entry that was there already stays alone.
    pub(crate) fn found(&mut self, waiting: &Path, path: &Path) {
        let here = self.0.iter().filter(|song| song.path == path);
        let times: Vec<_> = here.map(|song| song.at).collect();
        self.0
            .retain(|song| song.path != waiting || !times.contains(&song.at));
        for song in self.0.iter_mut().filter(|song| song.path == waiting) {
            song.path = path.to_owned();
        }
    }

    pub(crate) fn forget_singer(&mut self, name: &str) {
        for song in &mut self.0 {
            song.singer.take_if(|singer| singer == name);
        }
    }

    /// The time of the first song, in seconds since 1970.
    pub fn began(&self) -> Option<i64> {
        self.0.front().map(|song| song.at)
    }

    pub fn songs(&self) -> usize {
        self.0.len()
    }

    /// How long people sang.
    pub fn seconds(&self) -> u64 {
        self.0.iter().map(|song| u64::from(song.seconds)).sum()
    }

    /// Who sang the most songs, and how many. Of two with as many, the one who sang longer, and then the one
    /// who was first.
    pub fn top_singer(&self) -> Option<(&str, usize)> {
        most(
            self.0
                .iter()
                .filter_map(|song| Some((song.singer.as_deref()?, song.seconds))),
        )
    }

    /// The song that was sung most, and how many times. `None` when no song was sung twice, because then
    /// none was sung more than the others.
    pub fn top_song(&self) -> Option<(&Path, usize)> {
        let top = most(
            self.0
                .iter()
                .map(|song| (song.path.as_path(), song.seconds)),
        );
        top.filter(|(_, times)| *times > 1)
    }
}

/// Whether there is a night between two songs. Somebody may put the clock right in either direction.
fn is_apart(one: &SungSong, other: &SungSong) -> bool {
    one.at.abs_diff(other.at) >= GAP
}

/// What is there most often, with the number of times. Of two with as many, the one with more seconds, and
/// then the one that came first.
fn most<T: Copy + Eq + Hash>(songs: impl Iterator<Item = (T, u32)>) -> Option<(T, usize)> {
    let mut counts: HashMap<T, (usize, u64, Reverse<usize>)> = HashMap::new();
    for (place, (name, seconds)) in songs.enumerate() {
        let count = counts.entry(name).or_insert((0, 0, Reverse(place)));
        count.0 += 1;
        count.1 += u64::from(seconds);
    }
    let top = counts.into_iter().max_by_key(|(_, count)| *count);
    top.map(|(name, (times, ..))| (name, times))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each song with its singer, who may be nobody, and its seconds.
    fn night(songs: &[(&str, &str, u32)]) -> Night {
        let mut night = Night::default();
        for (id, (path, singer, seconds)) in (1..).zip(songs) {
            night.add(SungSong {
                id,
                path: path.into(),
                singer: (!singer.is_empty()).then(|| (*singer).to_owned()),
                at: id * 200,
                seconds: *seconds,
            });
        }
        night
    }

    #[test]
    fn who_sang_most_has_the_most_songs_and_then_the_most_time() {
        let top = |songs: &[(&str, &str, u32)]| {
            let night = night(songs);
            let top = night.top_singer();
            top.map(|(name, songs)| (name.to_owned(), songs))
        };
        let is = |name: &str, songs| Some((name.to_owned(), songs));
        assert_eq!(top(&[]), None);
        assert_eq!(top(&[("a", "", 100), ("b", "", 100)]), None);
        let more_songs = [("a", "Aek", 900), ("b", "Malee", 10), ("c", "Malee", 10)];
        assert_eq!(top(&more_songs), is("Malee", 2));
        let more_time = [
            ("a", "Aek", 100),
            ("b", "Malee", 50),
            ("c", "Malee", 60),
            ("d", "Aek", 9),
        ];
        assert_eq!(top(&more_time), is("Malee", 2));
        let the_same = [("a", "Aek", 100), ("b", "Malee", 100), ("c", "", 900)];
        assert_eq!(top(&the_same), is("Aek", 1));
        let the_other_way = [("a", "Malee", 100), ("b", "Aek", 100)];
        assert_eq!(top(&the_other_way), is("Malee", 1));
    }

    #[test]
    fn a_song_is_sung_most_only_when_it_was_sung_twice() {
        let once = night(&[("a", "", 100), ("b", "", 300)]);
        assert_eq!(once.top_song(), None);
        let twice = night(&[("a", "Aek", 100), ("b", "", 300), ("a", "Malee", 100)]);
        assert_eq!(twice.top_song(), Some((Path::new("a"), 2)));
    }
}
