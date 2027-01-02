//! What people chose and sang, as one piece that can be put together with another one.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::{digest::Digest, night::SungSong, singers::Spellings, song::SongSettings, sync::Moves};

/// The settings of a song, and where they are from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tuned {
    pub settings: SongSettings,
    pub origin: Origin,
}

impl Tuned {
    /// Whether they were shared for another song than this one.
    pub fn is_of_another(&self, song: &Digest) -> bool {
        matches!(&self.origin, Origin::SharedFor(before) if before != song)
    }
}

/// Tells other computers what somebody chose from what is only still there. It goes in this order when two copies of a
/// song have other settings.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Origin {
    /// Somebody chose them here, and the other computers do not know that yet.
    Chosen,
    /// They are the ones that all computers have for this song. When the file has another one by now, they only moved
    /// along.
    SharedFor(Digest),
    /// From before this computer shared a folder, or out of a backup. What other computers have is newer.
    FromBefore,
}

/// Everything that a scan cannot find again, without the queue and the folders. A song that is not here is under
/// [`Digest::waiting_path`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    pub favourites: BTreeSet<PathBuf>,
    /// In the order in which they were sung. The ids are the ones of the database, and mean nothing elsewhere.
    pub history: Vec<SungSong>,
    pub song_settings: BTreeMap<PathBuf, Tuned>,
    /// The songs that somebody made here.
    pub made_here: BTreeSet<PathBuf>,
    /// The names, each with the time when it was used last.
    pub singers: HashMap<String, i64>,
    /// The settings of the app.
    pub settings: BTreeMap<String, String>,
}

/// Which files are here, and what is in them.
#[derive(Default)]
pub(crate) struct Files {
    /// Also of songs that are gone but have something kept.
    pub digests: HashMap<PathBuf, Digest>,
    /// The songs in the folders of the library.
    pub here: BTreeSet<PathBuf>,
    /// The ones of these that are out of reach now.
    pub away: HashSet<PathBuf>,
    /// A scan did not get to all of them yet.
    pub is_partial: bool,
    /// Nobody looks again after this, so nothing can wait: what is known by now decides.
    pub is_last: bool,
    /// What was where when the folder that is shared was looked at last, with all files known.
    pub last_look: HashMap<PathBuf, Digest>,
    /// The song for which each favourite was marked, while a folder is shared. Another one may be in its file by now.
    pub marked: HashMap<PathBuf, Digest>,
    /// The songs of the last look that seem to be in a file which cannot be read now, because one has the same size and time. A
    /// file that was like that at the last look counts only when a song waited for it by then.
    /// Each has the fingerprint by which it was found.
    pub unread: HashMap<Digest, String>,
    /// The files in which these may be.
    pub awaited: Vec<PathBuf>,
}

impl Files {
    /// The same path for all copies of a song, wherever they are.
    pub fn identity(&self, path: &Path) -> PathBuf {
        let digest = self.digests.get(path);
        digest.map_or_else(|| path.to_owned(), Digest::waiting_path)
    }

    /// What is in the files of a song, also of one that is not here yet. `None` when nobody read them.
    pub fn digest(&self, path: &Path) -> Option<Digest> {
        let digest = self.digests.get(path).cloned();
        digest.or_else(|| Digest::waiting_at(path))
    }

    /// Whether what is known about this file can be compared with the others. A song that seems to be gone may come under
    /// another name while a scan goes on, and a file out of reach can be from a scan that did not end.
    pub fn is_settled(&self, path: &Path) -> bool {
        self.is_last || !self.is_partial && !self.away.contains(path)
    }

    /// The song for which this path was marked, when another one is there now.
    pub fn marked_before(&self, path: &Path) -> Option<&Digest> {
        let before = self.marked.get(path);
        before.filter(|before| self.digest(path).as_ref() != Some(*before))
    }

    /// The song of an entry, as other computers know it.
    pub fn sung(&self, sung: &SungSong) -> Option<Digest> {
        let song = sung.song.clone();
        song.or_else(|| self.digest(&sung.path))
    }

    /// The copies in the library of each song, by its identity. The ones that can be sung now go first.
    fn copies(&self) -> HashMap<PathBuf, Vec<&PathBuf>> {
        let mut copies: HashMap<_, Vec<_>> = HashMap::new();
        let here = self.here.iter();
        let (away, near): (Vec<_>, Vec<_>) = here.partition(|path| self.away.contains(*path));
        for path in near.into_iter().chain(away) {
            copies.entry(self.identity(path)).or_default().push(path);
        }
        copies
    }
}

/// The files in the library for each song, by its identity.
pub(crate) struct Copies<'a> {
    by_identity: HashMap<PathBuf, Vec<&'a PathBuf>>,
    /// The ones that have something.
    used: HashSet<PathBuf>,
}

impl Copies<'_> {
    /// Where to keep something for a song: at the copy that has something already, or at the first one. Without a
    /// copy, it waits under its identity.
    pub fn place(&self, identity: &Path) -> PathBuf {
        let copies = self.by_identity.get(identity).map(Vec::as_slice);
        let copies = copies.unwrap_or_default();
        let used = copies.iter().find(|copy| self.used.contains(**copy));
        let place = used.or(copies.first()).map(|copy| copy.as_path());
        place.unwrap_or(identity).to_owned()
    }

    /// Whether the library has the song.
    pub fn is_here(&self, identity: &Path) -> bool {
        self.by_identity.contains_key(identity)
    }

    /// Whether this is so for one of the copies of a song.
    fn is_any(&self, identity: &Path, has: impl Fn(&Path) -> bool) -> bool {
        let copies = self.by_identity.get(identity);
        copies.map_or_else(
            || has(identity),
            |copies| copies.iter().any(|copy| has(copy)),
        )
    }

    pub fn add(&self, here: &mut BTreeSet<PathBuf>, other: &BTreeSet<PathBuf>) {
        for song in other {
            if !self.is_any(song, |path| here.contains(path)) {
                here.insert(self.place(song));
            }
        }
    }
}

impl Kept {
    /// Every song that has something.
    pub fn songs(&self) -> BTreeSet<&PathBuf> {
        let sung = self.history.iter().map(|song| &song.path);
        let songs = self.favourites.iter().chain(&self.made_here);
        songs.chain(self.song_settings.keys()).chain(sung).collect()
    }

    /// The same with other paths. Of two songs that get the same one, both are kept, and the settings
    /// of the one that had this path before.
    pub fn with_paths(self, new: impl Fn(&Path) -> PathBuf) -> Self {
        let settings = self.song_settings.into_iter();
        // The ones that stay where they are go first.
        let (mut song_settings, moved): (BTreeMap<_, _>, BTreeMap<_, _>) =
            settings.partition(|(path, _)| new(path) == *path);
        for (path, settings) in moved {
            song_settings.entry(new(&path)).or_insert(settings);
        }
        let sung = |song: SungSong| SungSong {
            path: new(&song.path),
            ..song
        };
        Self {
            favourites: self.favourites.iter().map(|path| new(path)).collect(),
            history: self.history.into_iter().map(sung).collect(),
            song_settings,
            made_here: self.made_here.iter().map(|path| new(path)).collect(),
            ..self
        }
    }

    /// The same with what is kept for a file which is gone at the song itself, and where to put something new.
    pub fn at_the_songs(self, files: &Files) -> (Self, Copies<'_>) {
        let mut copies = Copies {
            by_identity: files.copies(),
            used: HashSet::new(),
        };
        let here = self.with_paths(|path| {
            if files.here.contains(path) {
                path.to_owned()
            } else {
                copies.place(&files.identity(path))
            }
        });
        copies.used = here.songs().into_iter().cloned().collect();
        (here, copies)
    }

    /// Puts another one into this one. What is here already stays as it is, and doing it again changes nothing.
    pub fn put_together(self, other: Self, files: &Files) -> Self {
        let (mut here, copies) = self.with_moved_settings(files).at_the_songs(files);
        copies.add(&mut here.favourites, &other.favourites);
        copies.add(&mut here.made_here, &other.made_here);
        for (path, settings) in other.song_settings {
            if !copies.is_any(&path, |path| here.song_settings.contains_key(path)) {
                here.song_settings.insert(copies.place(&path), settings);
            }
        }
        for (name, value) in other.settings {
            here.settings.entry(name).or_insert(value);
        }
        let sung = here.take_names(other.singers, other.history);
        here.add_history(sung, files, &copies);
        here
    }

    /// The same with the settings of each song that only got another name at the song itself. Until the next look they are at the
    /// old name, where another song may be by now. That one gets its own settings there, as at a look.
    fn with_moved_settings(mut self, files: &Files) -> Self {
        let moves = Moves::new(files);
        // The ones that stay where they are go first.
        let (mut stay, mut moved, mut left) = (BTreeMap::new(), Vec::new(), Vec::new());
        for (path, tuned) in std::mem::take(&mut self.song_settings) {
            if let Some(song) = moves.left_behind(&path, &tuned) {
                moved.push((song.waiting_path(), tuned));
                left.push(path);
            } else {
                stay.insert(path, tuned);
            }
        }
        for (path, tuned) in moved {
            stay.entry(path).or_insert(tuned);
        }
        let own = left.into_iter().filter_map(|path| {
            let song = files.digest(&path)?;
            let copies = stay
                .iter()
                .filter(|(copy, _)| files.digest(copy).as_ref() == Some(&song));
            let (_, first) = copies.min_by_key(|(_, tuned)| &tuned.origin)?;
            let settings = first.settings.clone();
            // Nobody chose them for this file, so they never go to another song that comes back to it.
            let origin = Origin::SharedFor(song);
            Some((path, Tuned { settings, origin }))
        });
        let own: Vec<_> = own.collect();
        stay.extend(own);
        self.song_settings = stay;
        self
    }

    /// Takes in the names, and gives the history with the names as they are written here.
    fn take_names(&mut self, names: HashMap<String, i64>, sung: Vec<SungSong>) -> Vec<SungSong> {
        let mut spellings = Spellings::new(self.singers.keys());
        // In one order, so that of two ways to write a new name always the same one stays.
        for (name, at) in names.into_iter().collect::<BTreeMap<_, _>>() {
            if let Some(name) = spellings.spell(&name) {
                let used = self.singers.entry(name).or_insert(at);
                *used = at.max(*used);
            }
        }
        let spelled = sung.into_iter().map(|song| {
            let singer = song.singer.and_then(|name| spellings.spell(&name));
            SungSong {
                // Only somebody with a name has a score.
                score: song.score.filter(|_| singer.is_some()),
                singer,
                ..song
            }
        });
        spelled.collect()
    }

    /// Two entries for the same song in the same second are one, by the song that other computers know or by the one in the
    /// file now. The others go in by their time. Both histories keep their own order, because somebody may have put the
    /// clock back.
    fn add_history(&mut self, sung: Vec<SungSong>, files: &Files, copies: &Copies) {
        let by_file = |song: &SungSong| (files.identity(&song.path), song.at);
        let by_song = |song: &SungSong| {
            let known_as = files.sung(song)?;
            Some((known_as.waiting_path(), song.at))
        };
        let places = || self.history.iter().enumerate();
        let mut known: HashMap<_, _> = places().map(|(at, song)| (by_file(song), at)).collect();
        // After the others, because nobody edits what this one goes by.
        known.extend(places().filter_map(|(at, song)| Some((by_song(song)?, at))));
        let mut new = Vec::new();
        let old = self.history.len();
        for song in sung {
            let next = old + new.len();
            let same = by_song(&song).and_then(|song| known.get(&song).copied());
            let place_of = same.unwrap_or_else(|| *known.entry(by_file(&song)).or_insert(next));
            if place_of < old {
                fill_in(&mut self.history[place_of], song);
            } else if place_of == next {
                new.push(SungSong {
                    path: copies.place(&song.path),
                    ..song
                });
            }
        }
        let mut new = new.into_iter().peekable();
        let mut all = Vec::with_capacity(old + new.len());
        for song in std::mem::take(&mut self.history) {
            while let Some(earlier) = new.next_if(|new| new.at < song.at) {
                all.push(earlier);
            }
            all.push(song);
        }
        all.extend(new);
        self.history = all;
    }
}

/// Adds what another copy of the same entry knows.
fn fill_in(here: &mut SungSong, other: SungSong) {
    here.song = here.song.take().or(other.song);
    here.seconds = here.seconds.max(other.seconds);
    if here.singer.is_none() {
        here.singer.clone_from(&other.singer);
    }
    // The score of somebody else does not belong to the name that is here.
    if here.singer == other.singer {
        here.score = here.score.or(other.score);
    }
}
