//! The plugins that read other kinds of song files. Docs/plugins.md says what they can do.
//!
//! The thread that scans, the one that reads the next song and the interface share one list. It is locked only to look
//! something up, never while a plugin works.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

use qaraoke_plugins::{Failure, Files, Part, Plugin, is_hidden};
use qaraoke_song::{Catcher, Encoding, Song, SongBytes, SongFinder, catch, read_part};

use super::{NotRead, Unread};
use crate::log::{self, Event};

/// All files of one song together. A `.kar` has up to 4 MB, and a little more has room beside it.
const MAX_INPUT: usize = 5 * 1024 * 1024;

/// After so many files in a row on which a plugin reaches a limit, the scan stops asking it. Each takes seconds, and no new
/// song is found meanwhile.
const MOST_LIMITS: u32 = 5;

/// How the reason of a plugin starts when the library keeps it for a file. The text of the plugin comes after it.
pub const SAYS: &str = "plugin-says:";

/// Why a plugin gave no song. It has no text of the plugin, because it goes into the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It is turned off, or was while it read. This says nothing about the file.
    Off,
    TooManySteps,
    TooMuchMemory,
    /// The computer has none left. This says nothing about the file either.
    NoFreeMemory,
    /// It ended itself.
    Stopped,
    /// Its answer is none.
    BadAnswer,
    /// Its answer is a song, and our own reader refuses that.
    BadSong,
    /// It says that it cannot read the file.
    Refused,
}

impl From<&Failure> for Fault {
    fn from(failure: &Failure) -> Self {
        match failure {
            Failure::Cancelled => Self::Off,
            Failure::TooManySteps => Self::TooManySteps,
            Failure::TooMuchMemory => Self::TooMuchMemory,
            Failure::NoFreeMemory => Self::NoFreeMemory,
            Failure::Stopped => Self::Stopped,
            Failure::OutsideMemory | Failure::TooLong | Failure::WrongParts => Self::BadAnswer,
            Failure::Refused(_) => Self::Refused,
        }
    }
}

/// The plugins that are on, the one that was turned on last at the end. Every copy is the same list.
#[derive(Clone)]
pub struct Plugins {
    on: Arc<Mutex<Vec<Arc<On>>>>,
    log: fn(Event),
}

impl Default for Plugins {
    fn default() -> Self {
        Self::new(log::write)
    }
}

impl Plugins {
    pub fn new(log: fn(Event)) -> Self {
        let on = Arc::default();
        Self { on, log }
    }

    /// From now on this one reads the files with its endings, also when another one did before. `hash` is the SHA-256 of
    /// its file.
    pub fn turn_on(&self, hash: String, plugin: Plugin) {
        let mut on = lock(&self.on);
        let same = on.iter().position(|one| one.hash == hash);
        // What it reads right now goes on.
        let one = same.map(|place| on.remove(place));
        on.push(one.unwrap_or_else(|| Arc::new(On::new(hash, plugin, self.log))));
    }

    /// Ends what it reads right now too.
    pub fn turn_off(&self, hash: &str) {
        let mut on = lock(&self.on);
        on.extract_if(.., |one| one.hash == hash)
            .for_each(|one| one.stop());
    }

    /// From now on exactly these are on, in this order. `new` has the ones that are not on yet, or that start afresh. One that
    /// is in neither is left out. What goes on being on goes on reading. Gives whether anything is different now.
    pub fn set(&self, wanted: &[String], mut new: HashMap<String, Plugin>) -> bool {
        let mut on = lock(&self.on);
        let hashes = |on: &[Arc<On>]| on.iter().map(|one| one.hash.clone()).collect::<Vec<_>>();
        let mut before = std::mem::take(&mut *on);
        let was = hashes(&before);
        let mut is_changed = false;
        for hash in wanted {
            let same = before.iter().position(|one| one.hash == *hash);
            if let Some(plugin) = new.remove(hash) {
                is_changed = true;
                on.push(Arc::new(On::new(hash.clone(), plugin, self.log)));
            } else if let Some(place) = same {
                on.push(before.remove(place));
            }
        }
        before.iter().for_each(|one| one.stop());
        is_changed || hashes(&on) != was
    }

    pub fn is_on(&self, hash: &str) -> bool {
        lock(&self.on).iter().any(|one| one.hash == hash)
    }

    /// Whether the scan does not ask this one any more.
    pub fn has_given_up(&self, hash: &str) -> bool {
        let on = lock(&self.on);
        on.iter().any(|one| one.hash == hash && one.has_given_up())
    }

    /// The SHA-256 of the one that reads this file.
    pub fn hash_of_reader(&self, path: &Path) -> Option<String> {
        self.reader_of(path).map(|one| one.hash.clone())
    }

    /// Ends whatever is read right now, and lets none begin. For the end of the app.
    pub fn stop(&self) {
        lock(&self.on).drain(..).for_each(|one| one.stop());
    }

    /// The one that reads this file.
    pub(super) fn reader_of(&self, path: &Path) -> Option<Arc<On>> {
        let ending = path.extension()?;
        let on = lock(&self.on);
        let mut last_first = on.iter().rev();
        let one = last_first.find(|one| {
            let mut opens = one.plugin.about().opens.iter();
            opens.any(|one| ending.eq_ignore_ascii_case(one))
        });
        one.cloned()
    }

    /// Whether a file belongs to another one beside it, which a plugin reads together with it.
    pub(super) fn is_part(&self, path: &Path, finder: &mut SongFinder) -> bool {
        let ending = path.extension().unwrap_or_default();
        let on = lock(&self.on).clone();
        on.iter().any(|one| {
            let about = one.plugin.about();
            let mut with = about.with.iter();
            with.any(|with| ending.eq_ignore_ascii_case(with))
                && about.opens.iter().any(|opens| {
                    let song = finder.beside(path, opens).ok().flatten();
                    let reader = song.and_then(|song| self.reader_of(&song));
                    reader.is_some_and(|reader| Arc::ptr_eq(&reader, one))
                })
        })
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing is left half done where these are locked.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A plugin that is on.
pub(super) struct On {
    pub hash: String,
    plugin: Plugin,
    log: fn(Event),
    /// The flags that end what it reads right now. `None` when it is off, which it stays: turned on again, it is a new one.
    reads: Mutex<Option<Vec<Arc<AtomicBool>>>>,
    /// What is in the log already. Thousands of files can fail in the same way.
    told: Mutex<Vec<Fault>>,
    /// The files since the last one that did not reach a limit.
    limits: AtomicU32,
}

impl On {
    fn new(hash: String, plugin: Plugin, log: fn(Event)) -> Self {
        Self {
            hash,
            plugin,
            log,
            reads: Mutex::new(Some(Vec::new())),
            told: Mutex::default(),
            limits: AtomicU32::new(0),
        }
    }

    fn has_given_up(&self) -> bool {
        self.limits.load(Ordering::Relaxed) >= MOST_LIMITS
    }

    /// The same as [`On::read`] for the scan, which has thousands of files and no person who waits for one of them.
    pub fn scan(
        &self,
        path: &Path,
        encoding: Option<Encoding>,
        finder: &mut SongFinder,
    ) -> Result<Song, NotRead> {
        if self.has_given_up() {
            return Err(Unread::Plugin(Fault::Off).into());
        }
        let result = self.read(path, encoding, finder, &Arc::default());
        self.count(result.as_ref().err().map(|error| error.why));
        result
    }

    fn count(&self, why: Option<Unread>) {
        match why {
            Some(Unread::Plugin(Fault::TooManySteps | Fault::TooMuchMemory)) => {
                self.limits.fetch_add(1, Ordering::Relaxed);
                if self.has_given_up() {
                    (self.log)(Event::PluginGivenUp);
                }
            }
            // The computer or the person ended it, which says nothing about the next file.
            Some(Unread::Plugin(Fault::Off | Fault::NoFreeMemory)) => {}
            _ => self.limits.store(0, Ordering::Relaxed),
        }
    }

    fn stop(&self) {
        let reads = lock(&self.reads).take().unwrap_or_default();
        reads
            .iter()
            .for_each(|cancelled| cancelled.store(true, Ordering::Relaxed));
    }

    /// The file and those that the plugin wants beside it, as far as they are there. Without one that it needs, the plugin
    /// has to say so.
    pub fn files(&self, path: &Path, finder: &mut SongFinder) -> Result<Vec<PathBuf>, NotRead> {
        let mut files = vec![path.to_owned()];
        for ending in &self.plugin.about().with {
            let file = finder.beside(path, ending)?;
            files.extend(file.filter(|file| !files.contains(file)));
        }
        Ok(files)
    }

    /// Reads a song through the plugin and then through our own reader. When `cancelled` becomes true, it ends soon
    /// after.
    pub fn read(
        &self,
        path: &Path,
        encoding: Option<Encoding>,
        finder: &mut SongFinder,
        cancelled: &Arc<AtomicBool>,
    ) -> Result<Song, NotRead> {
        let mut parts = Vec::new();
        let mut room = MAX_INPUT;
        for file in self.files(path, finder)? {
            let bytes = read_part(&file, room)?;
            room -= bytes.len();
            let ending = file.extension().unwrap_or_default().to_string_lossy();
            parts.push((ending.to_ascii_lowercase(), bytes));
        }
        let parts: Vec<Part> = parts
            .iter()
            .map(|(name, bytes)| (&**name, &**bytes))
            .collect();
        let files = self.ask(&parts, cancelled).inspect_err(|failure| {
            self.tell(Fault::from(failure));
        })?;
        let song = match files {
            Files::Kar(bytes) => SongBytes::Kar(bytes),
            Files::Ncn { mid, lyr, cur } => SongBytes::Ncn { mid, lyr, cur },
        };
        song.read(encoding, path).map_err(|_| {
            // Whoever sees this has a good file. What is broken came from the plugin.
            self.tell(Fault::BadSong);
            Unread::Plugin(Fault::BadSong).into()
        })
    }

    fn ask(&self, parts: &[Part], cancelled: &Arc<AtomicBool>) -> Result<Files, Failure> {
        lock(&self.reads)
            .as_mut()
            .ok_or(Failure::Cancelled)?
            .push(cancelled.clone());
        // untested: no plugin is known on which the box panics
        let result = catch(Catcher::Background, || {
            self.plugin.read(parts, cancelled).result
        })
        .unwrap_or(Err(Failure::Stopped));
        if let Some(reads) = lock(&self.reads).as_mut() {
            reads.retain(|one| !Arc::ptr_eq(one, cancelled));
        }
        result
    }

    /// Writes a failure into the log, once for each kind.
    fn tell(&self, fault: Fault) {
        let mut told = lock(&self.told);
        if fault != Fault::Off && !told.contains(&fault) {
            told.push(fault);
            (self.log)(Event::Plugin(fault));
        }
    }
}

/// A text of a plugin on one line, without what nobody sees or what turns the direction of the text. With these, it could
/// look like a text of the app.
pub(super) fn plain(text: &str) -> String {
    let words = text.split(|letter: char| letter.is_whitespace() || letter.is_control());
    let words = words.map(|word| word.replace(is_hidden, ""));
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

#[cfg(test)]
mod tests;
