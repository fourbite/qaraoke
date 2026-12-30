//! The plugins that read other kinds of song files. Docs/plugins.md says what they can do.
//!
//! The thread that scans, the one that reads the next song and the interface share one list. It is locked only to look
//! something up, never while a plugin works.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use qaraoke_plugins::{Failure, Files, Part, Plugin};
use qaraoke_song::{Catcher, Encoding, Song, SongBytes, SongFinder, catch, read_part};

use super::{NotRead, Unread, stem};
use crate::log::{self, Event};

/// All files of one song together. A `.kar` has up to 4 MB, and a little more has room beside it.
const MAX_INPUT: usize = 5 * 1024 * 1024;

/// How the reason of a plugin starts when the library keeps it for a file. The text of the plugin comes after it.
pub const SAYS: &str = "plugin-says:";

/// Why a plugin gave no song. It has no text of the plugin, because it goes into the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It is turned off, or was while it read. This says nothing about the file.
    Off,
    TooManySteps,
    TooMuchMemory,
    /// It ended itself.
    Stopped,
    /// Its answer is none.
    BadAnswer,
    /// It says that it cannot read the file.
    Refused,
}

impl From<&Failure> for Fault {
    fn from(failure: &Failure) -> Self {
        match failure {
            Failure::Cancelled => Self::Off,
            Failure::TooManySteps => Self::TooManySteps,
            Failure::TooMuchMemory => Self::TooMuchMemory,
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
        let Some(ending) = path.extension() else {
            return false;
        };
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
}

impl On {
    fn new(hash: String, plugin: Plugin, log: fn(Event)) -> Self {
        Self {
            hash,
            plugin,
            log,
            reads: Mutex::new(Some(Vec::new())),
            told: Mutex::default(),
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
        let files = self.ask(&parts, cancelled).inspect_err(|error| {
            self.tell(error.why);
        })?;
        let song = match files {
            Files::Kar(bytes) => SongBytes::Kar(bytes),
            Files::Ncn { mid, lyr, cur } => SongBytes::Ncn { mid, lyr, cur },
        };
        song.read(encoding, &stem(path)).map_err(NotRead::from)
    }

    fn ask(&self, parts: &[Part], cancelled: &Arc<AtomicBool>) -> Result<Files, NotRead> {
        let off = || NotRead::from(Fault::Off);
        lock(&self.reads)
            .as_mut()
            .ok_or_else(off)?
            .push(cancelled.clone());
        // untested: no plugin is known on which the box panics
        let result = catch(Catcher::Background, || {
            self.plugin.read(parts, cancelled).result
        })
        .unwrap_or(Err(Failure::Stopped));
        if let Some(reads) = lock(&self.reads).as_mut() {
            reads.retain(|one| !Arc::ptr_eq(one, cancelled));
        }
        result.map_err(|failure| NotRead {
            why: Unread::Plugin(Fault::from(&failure)),
            said: match failure {
                Failure::Refused(text) => plain(&text),
                _ => String::new(),
            },
        })
    }

    /// Writes a failure into the log, once for each kind.
    fn tell(&self, why: Unread) {
        let Unread::Plugin(fault) = why else {
            return;
        };
        let mut told = lock(&self.told);
        if fault != Fault::Off && !told.contains(&fault) {
            told.push(fault);
            (self.log)(Event::Plugin(fault));
        }
    }
}

/// A text of a plugin on one line, without what nobody sees or what turns the direction of the text. With these, it could
/// look like a text of the app.
fn plain(text: &str) -> String {
    let words = text.split(|letter: char| letter.is_whitespace() || letter.is_control());
    let words = words.map(|word| word.replace(is_hidden, ""));
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

fn is_hidden(letter: char) -> bool {
    matches!(letter,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}'
        | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

#[cfg(test)]
mod tests;
