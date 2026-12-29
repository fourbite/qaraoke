//! What people chose and sang, as one piece that can be put together with another one.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::{digest::Digest, night::SungSong, singers::Singers, song::SongSettings};

/// Everything that a scan cannot find again, without the queue and the folders. A song that is not here is under
/// [`Digest::waiting_path`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    pub favourites: BTreeSet<PathBuf>,
    /// In the order in which they were sung. The ids are the ones of the database, and mean nothing elsewhere.
    pub history: Vec<SungSong>,
    pub song_settings: BTreeMap<PathBuf, SongSettings>,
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
}

impl Files {
    /// The same path for all copies of a song, wherever they are.
    pub fn identity(&self, path: &Path) -> PathBuf {
        let digest = self.digests.get(path);
        digest.map_or_else(|| path.to_owned(), Digest::waiting_path)
    }

    /// The copies in the library of each song, by its identity.
    fn copies(&self) -> HashMap<PathBuf, Vec<&PathBuf>> {
        let mut copies: HashMap<_, Vec<_>> = HashMap::new();
        for path in &self.here {
            copies.entry(self.identity(path)).or_default().push(path);
        }
        copies
    }
}

/// The files in the library for each song, by its identity.
struct Copies<'a> {
    by_identity: HashMap<PathBuf, Vec<&'a PathBuf>>,
    /// The ones that have something.
    used: HashSet<PathBuf>,
}

impl Copies<'_> {
    /// Where to keep something for a song: at the copy that has something already, or at the first one. Without a
    /// copy, it waits under its identity.
    fn place(&self, identity: &Path) -> PathBuf {
        let copies = self.by_identity.get(identity).map(Vec::as_slice);
        let copies = copies.unwrap_or_default();
        let used = copies.iter().find(|copy| self.used.contains(**copy));
        let place = used.or(copies.first()).map(|copy| copy.as_path());
        place.unwrap_or(identity).to_owned()
    }

    /// Whether this is so for one of the copies of a song.
    fn is_any(&self, identity: &Path, has: impl Fn(&Path) -> bool) -> bool {
        let copies = self.by_identity.get(identity);
        copies.map_or_else(
            || has(identity),
            |copies| copies.iter().any(|copy| has(copy)),
        )
    }

    fn add(&self, here: &mut BTreeSet<PathBuf>, other: &BTreeSet<PathBuf>) {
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

    /// Puts another one into this one. What is here already stays as it is, and doing it again changes nothing.
    pub fn put_together(self, other: Self, files: &Files) -> Self {
        let mut copies = Copies {
            by_identity: files.copies(),
            used: HashSet::new(),
        };
        // Something that is kept for a file which is gone moves to the song itself.
        let mut here = self.with_paths(|path| {
            if files.here.contains(path) {
                path.to_owned()
            } else {
                copies.place(&files.identity(path))
            }
        });
        copies.used = here.songs().into_iter().cloned().collect();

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

    /// Takes in the names, and gives the history with the names as they are written here.
    fn take_names(&mut self, names: HashMap<String, i64>, sung: Vec<SungSong>) -> Vec<SungSong> {
        let mut singers = Singers::new(std::mem::take(&mut self.singers));
        // In one order, so that of two ways to write a new name always the same one stays.
        for (name, at) in names.into_iter().collect::<BTreeMap<_, _>>() {
            if let Some(name) = singers.spell(&name, std::iter::empty()) {
                let at = singers.used_at(&name).map_or(at, |used| used.max(at));
                singers.use_name(&name, at);
            }
        }
        let spelled = sung.into_iter().map(|song| SungSong {
            singer: song
                .singer
                .and_then(|name| singers.spell(&name, std::iter::empty())),
            ..song
        });
        let sung = spelled.collect();
        self.singers = singers.into_names();
        sung
    }

    /// Two entries for the same song in the same second are one. The others go in by their time. Both histories keep
    /// their own order, because somebody may have put the clock back.
    fn add_history(&mut self, sung: Vec<SungSong>, files: &Files, copies: &Copies) {
        let key = |song: &SungSong| (files.identity(&song.path), song.at);
        let places = self.history.iter().enumerate();
        let mut known: HashMap<_, _> = places.map(|(place, song)| (key(song), place)).collect();
        let mut new = Vec::new();
        let old = self.history.len();
        for song in sung {
            let next = old + new.len();
            let place_of = *known.entry(key(&song)).or_insert(next);
            if place_of < old {
                let here = &mut self.history[place_of];
                here.seconds = here.seconds.max(song.seconds);
                here.singer = here.singer.take().or(song.singer);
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
