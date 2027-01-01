//! The last night of singing, for the summary at its end.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet, VecDeque},
    hash::Hash,
    path::{Path, PathBuf},
};

use crate::digest::Digest;

/// A night begins with the first song after this many seconds without one.
const GAP: u64 = 6 * 60 * 60;

/// The ids of two entries that were sung here one after the other lie this far apart. So an entry from another
/// computer fits between them, and nobody who knows an id has to learn a new one.
pub(crate) const ROOM: i64 = 0x1_0000_0000;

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
    /// From 1 to 100. Only a singer with a name has one.
    pub score: Option<u8>,
    /// What was in the files of the song before somebody edited them, or when this was first shared. Other computers and
    /// backups know the entry by it. `None` when what is there now counts.
    pub song: Option<Digest>,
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

    /// Does nothing for an entry that is gone or that has no name.
    pub(crate) fn set_score(&mut self, id: i64, score: u8) {
        let song = self.0.iter_mut().find(|song| song.id == id);
        if let Some(song) = song.filter(|song| song.singer.is_some()) {
            song.score = Some(score);
        }
    }

    pub(crate) fn forget_singer(&mut self, name: &str) {
        for song in &mut self.0 {
            if song.singer.take_if(|singer| singer == name).is_some() {
                song.score = None;
            }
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

    /// The best score of each singer who has one, the highest first. Of two with the same, the one who had it
    /// first.
    pub fn best_scores(&self) -> Vec<(&str, u8)> {
        let songs = self.0.iter();
        let mut best: Vec<_> = songs
            .filter_map(|song| Some((song.singer.as_deref()?, song.score?)))
            .collect();
        best.sort_by_key(|(_, score)| Reverse(*score));
        let mut names = HashSet::new();
        best.retain(|(name, _)| names.insert(*name));
        best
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
                score: None,
                song: None,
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

    #[test]
    fn each_singer_has_their_best_score() {
        let mut night = night(&[
            ("a", "Aek", 1),
            ("b", "Malee", 1),
            ("c", "Aek", 1),
            ("d", "", 1),
            ("e", "Somchai", 1),
            ("f", "Nobody", 1),
        ]);
        assert_eq!(night.best_scores(), []);
        for (id, score) in [(1, 60), (2, 80), (3, 81), (4, 99), (5, 80), (9, 100)] {
            night.set_score(id, score);
        }
        let best = [("Aek", 81), ("Malee", 80), ("Somchai", 80)];
        assert_eq!(night.best_scores(), best);
        // The score goes with the name, and does not come back.
        night.forget_singer("Aek");
        night.set_score(1, 70);
        assert_eq!(night.best_scores(), best[1..]);
        assert!(
            night
                .0
                .iter()
                .all(|song| song.singer.is_some() || song.score.is_none())
        );
    }
}
