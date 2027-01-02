//! The file that one computer writes and the others read. It is JSON, packed with gzip.

use std::{
    collections::{BTreeSet, HashMap},
    io::{self, Read, Write as _},
};

use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize};

use super::shared::{Entry, Name, NameId, Shared, Write, Writes};
use crate::{
    backup::{LAST_TIME, LONGEST_TEXT},
    digest::Digest,
    kept::{Files, Kept},
    singers::tidy,
    song::SongSettings,
};

/// Goes up when an older Qaraoke would read the file wrongly.
const FORMAT: u32 = 1;

/// The most bytes in a file after it is unpacked, so that a small one cannot ask for all memory. This is enough for 40
/// years with 10 songs each day, and for 5 in a bar with 100. Clearing the history makes room again. More would also take
/// longer each time somebody marks a favourite, because all of it is packed again.
pub(super) const LONGEST: u64 = 20_000_000;

/// The most entries in one of its lists. An entry of the history takes more memory than it takes in the file.
/// The bytes run out before that, unless very much was cleared.
const MOST: usize = 300_000;

/// How much of both limits other computers can fill. The rest is for what happens on this one.
const FROM_OTHERS: f64 = 5.0 / 6.0;

/// How much of what is left of that one file can take. So there is always room for the next one, whatever somebody puts into
/// the folder.
const FROM_ONE: f64 = 3.0 / 4.0;

/// How full a file may be with new hints about edits. What other computers bring goes by how full this one is, so hints must
/// leave room for what somebody did.
const WITH_HINTS: f64 = 1.0 / 2.0;

/// Why a file is left alone. The next look tries it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncTrouble {
    /// It is not whole, or something in it is wrong.
    Broken,
    /// A newer Qaraoke wrote it.
    Newer,
    TooLarge,
    /// It cannot be read now, or did not come in time. A service may have it only in the cloud.
    Away,
}

/// [`Write`] in the file: its number, computer and mark.
type WrittenWrite = (u64, u32, u32);

#[derive(Serialize, Deserialize)]
struct Written {
    /// For the person who opens it. Nobody else reads it.
    #[serde(skip_deserializing)]
    about: Vec<String>,
    format: u32,
    /// Every write that the computer knows. The others are places in this list.
    writes: Vec<WrittenWrite>,
    /// Each song as the digest of its files. What follows has the place in this list.
    songs: Vec<String>,
    favourites: Vec<(usize, Vec<usize>)>,
    settings: Vec<(usize, WrittenWrite, SongSettings)>,
    names: Vec<(NameId, String, i64)>,
    gone_names: Vec<NameId>,
    history: Vec<WrittenEntry>,
    cleared: Vec<u64>,
}

#[derive(Serialize, Deserialize)]
struct WrittenEntry {
    song: usize,
    at: i64,
    /// From before the computer had a folder.
    old: bool,
    writes: Vec<usize>,
    seconds: u32,
    /// Each with the place in the list of names, and the score.
    singers: Vec<(usize, Option<u8>)>,
    /// Each with the place in the list of songs, and a number that is higher for a later one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    edits: Vec<(usize, u32)>,
}

/// All that is read of a file from another version.
#[derive(Deserialize)]
struct Format {
    format: u32,
}

impl Shared {
    /// The file, with these lines at its start for the person who opens it. It is read again as a check, so that no
    /// computer writes what the others would refuse.
    pub fn to_bytes(&self, about: Vec<String>) -> Result<Vec<u8>, SyncTrouble> {
        // untested: numbers and texts always have a form in JSON
        let text = serde_json::to_vec(&self.written(about)).map_err(|_| SyncTrouble::Broken)?;
        let mut packed = GzEncoder::new(Vec::new(), Compression::default());
        let packed = packed.write_all(&text).and_then(|()| packed.finish());
        // untested: memory takes everything
        let packed = packed.map_err(|_| SyncTrouble::Broken)?;
        Self::from_bytes(&packed)?;
        Ok(packed)
    }

    /// Takes in what another computer knows, or nothing of it when that is too much. Its hints about edits never are what is too
    /// much: without room for them, the rest comes in alone. Gives whether it did.
    pub fn take_in(&mut self, other: &Self) -> bool {
        let mut other = other.clone();
        // What fits with its hints is never more than one file may take.
        if self.take_if(other.clone(), |_, after| has_room_for_hints(after)) {
            return true;
        }
        for entry in other.history.values_mut() {
            entry.edits.clear();
        }
        self.take_if(other, is_room_for)
    }

    /// Takes it in when nothing of it is new, or when this says so about how full the file is before and after that.
    fn take_if(&mut self, other: Self, fits: impl Fn([f64; 2], [f64; 2]) -> bool) -> bool {
        let mut both = self.clone();
        both.join(other);
        let fits = both == *self || fits(self.size(), both.size());
        if fits {
            *self = both;
        }
        fits
    }

    /// Notes the edits that are here, or none of them when there is no room for hints. They only say where to show an entry, and
    /// one song that is edited here can be a new edit of very many songs that somebody made up.
    pub fn take_edits(&mut self, kept: &Kept, files: &Files) {
        let mut noted = self.clone();
        if noted.note_edits(kept, files) && has_room_for_hints(noted.size()) {
            *self = noted;
        }
    }

    /// How much of a file this fills: by its longest list, and by its bytes. It is full at 1.
    fn size(&self) -> [f64; 2] {
        let written = self.written(Vec::new());
        let mut bytes = Counted(0);
        // untested: counting never fails
        let _ = serde_json::to_writer(&mut bytes, &written);
        [
            written.longest() as f64 / MOST as f64,
            bytes.0 as f64 / LONGEST as f64,
        ]
    }

    fn written(&self, about: Vec<String>) -> Written {
        let write = |write: &Write| (write.number, write.computer, write.mark);
        let places: HashMap<_, _> = self.seen.iter().map(write).zip(0..).collect();
        let places = |writes: &Writes| writes.iter().map(|one| places[&write(one)]).collect();
        let songs = self.favourites.keys().chain(self.settings.keys());
        let songs = songs.chain(self.history.keys().map(|(song, _)| song));
        let songs = songs.chain(self.history.values().flat_map(|entry| entry.edits.keys()));
        let songs: BTreeSet<_> = songs.collect();
        let song: HashMap<_, _> = songs.iter().copied().zip(0..).collect();
        let name: HashMap<_, _> = self.names.keys().zip(0..).collect();
        let entry = |((sung, at), entry): (&(Digest, i64), &Entry)| WrittenEntry {
            song: song[sung],
            at: *at,
            old: entry.is_old,
            writes: places(&entry.writes),
            seconds: entry.seconds,
            singers: entry
                .singers
                .iter()
                .map(|(id, score)| (name[id], *score))
                .collect(),
            edits: (entry.edits.iter())
                .map(|(edited, number)| (song[edited], *number))
                .collect(),
        };
        let favourites = self.favourites.iter();
        let settings = self.settings.iter();
        let names = self.names.iter();
        Written {
            about,
            format: FORMAT,
            writes: self.seen.iter().map(write).collect(),
            songs: songs.iter().map(|song| song.as_str().to_owned()).collect(),
            favourites: favourites
                .map(|(liked, writes)| (song[liked], places(writes)))
                .collect(),
            settings: settings
                .map(|(tuned, (when, settings))| (song[tuned], write(when), settings.clone()))
                .collect(),
            names: names
                .map(|(id, name)| (*id, name.text.clone(), name.at))
                .collect(),
            gone_names: self.gone_names.iter().copied().collect(),
            history: self.history.iter().map(entry).collect(),
            cleared: self.cleared.iter().copied().collect(),
        }
    }

    /// Reads and checks a file. Nothing of one with a mistake is used, because what is missing in a file counts as taken
    /// away.
    pub fn from_bytes(packed: &[u8]) -> Result<Self, SyncTrouble> {
        Self::from_text(&unpack(packed)?)
    }

    pub(super) fn from_text(text: &[u8]) -> Result<Self, SyncTrouble> {
        let broken = |_| SyncTrouble::Broken;
        // A newer one may have another shape, and is not broken.
        let Format { format } = serde_json::from_slice(text).map_err(broken)?;
        if format > FORMAT {
            return Err(SyncTrouble::Newer);
        }
        let written: Written = serde_json::from_slice(text).map_err(broken)?;
        if written.longest() > MOST {
            return Err(SyncTrouble::TooLarge);
        }
        written.check().ok_or(SyncTrouble::Broken)
    }
}

/// Whether what another computer knows may come in, by how full the file is before and after that.
fn is_room_for(before: [f64; 2], after: [f64; 2]) -> bool {
    let mut both = before.into_iter().zip(after);
    both.all(|(before, after)| {
        let room = (FROM_OTHERS - before) * FROM_ONE;
        after - before <= room.max(0.0)
    })
}

fn has_room_for_hints(after: [f64; 2]) -> bool {
    after.iter().all(|full| *full <= WITH_HINTS)
}

/// Counts the bytes that are written, and keeps none.
struct Counted(usize);

impl io::Write for Counted {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    // untested: there is nothing to do
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The text in a file, without a look at what it says.
pub(super) fn unpack(packed: &[u8]) -> Result<Vec<u8>, SyncTrouble> {
    let mut text = Vec::new();
    let unpacked = GzDecoder::new(packed)
        .take(LONGEST + 1)
        .read_to_end(&mut text);
    if text.len() as u64 > LONGEST {
        return Err(SyncTrouble::TooLarge);
    }
    // This also finds a file that is cut off, and with its checksum nearly every other damage.
    unpacked.map_err(|_: io::Error| SyncTrouble::Broken)?;
    Ok(text)
}

impl Written {
    fn longest(&self) -> usize {
        let lengths = [
            self.writes.len(),
            self.songs.len(),
            self.favourites.len(),
            self.settings.len(),
            // Together, so that there is always room to note that a name or the history is taken away.
            self.names.len() + self.gone_names.len(),
            self.history.len() + self.cleared.len(),
            self.history.iter().map(|entry| entry.edits.len()).sum(),
        ];
        lengths.into_iter().max().unwrap_or_default()
    }

    /// `None` when something in it cannot be.
    fn check(self) -> Option<Shared> {
        let writes: Vec<_> = self.writes.into_iter().map(write).collect();
        let songs: Option<Vec<_>> = self.songs.iter().map(|s| Digest::from_text(s)).collect();
        let names: Vec<_> = self.names.iter().map(name).collect::<Option<_>>()?;
        // A build from before names were tidied could write one in which nobody sees anything. Only that one is left out.
        let is_seen = |name: &Name| !name.text.is_empty();
        let ids: Vec<_> = names
            .iter()
            .map(|(id, name)| is_seen(name).then_some(*id))
            .collect();
        let shared = Shared {
            seen: writes.iter().copied().collect(),
            names: names
                .into_iter()
                .filter(|(_, name)| is_seen(name))
                .collect(),
            gone_names: self.gone_names.into_iter().collect(),
            cleared: self.cleared.into_iter().collect(),
            ..Shared::default()
        };
        // Each number is one higher than one before it. A made-up one near the end of all numbers would leave no room.
        if shared.last_number() > shared.seen.len() as u64 {
            return None;
        }
        let lists = Lists {
            writes: &writes,
            songs: &songs?,
            names: &ids,
        };
        let favourites = self.favourites.iter().map(|song| lists.favourite(song));
        let settings = self.settings.into_iter();
        let settings = settings.map(|song| lists.settings(song, &shared.seen));
        let history = self.history.iter().map(|entry| lists.entry(entry));
        Some(Shared {
            favourites: favourites.collect::<Option<_>>()?,
            settings: settings.collect::<Option<_>>()?,
            history: history.collect::<Option<_>>()?,
            ..shared
        })
    }
}

/// What the numbers in a file stand for.
struct Lists<'a> {
    writes: &'a [Write],
    songs: &'a [Digest],
    /// `None` for a name that was left out.
    names: &'a [Option<NameId>],
}

impl Lists<'_> {
    fn song(&self, place: usize) -> Option<Digest> {
        self.songs.get(place).cloned()
    }

    fn writes(&self, places: &[usize]) -> Option<Writes> {
        let writes = places.iter().map(|place| self.writes.get(*place).copied());
        writes.collect()
    }

    fn favourite(&self, (song, writes): &(usize, Vec<usize>)) -> Option<(Digest, Writes)> {
        let writes = self.writes(writes).filter(|writes| !writes.is_empty())?;
        Some((self.song(*song)?, writes))
    }

    fn settings(
        &self,
        (song, when, settings): (usize, WrittenWrite, SongSettings),
        seen: &Writes,
    ) -> Option<(Digest, (Write, SongSettings))> {
        let when = write(when);
        // The ones from before a computer had a folder belong to no write.
        let is_known = when.number == 0 || seen.contains(&when);
        let encoding = settings.encoding.as_ref().map_or(0, String::len);
        let song = self.song(song)?;
        (is_known && encoding <= LONGEST_TEXT).then_some((song, (when, settings)))
    }

    fn entry(&self, entry: &WrittenEntry) -> Option<((Digest, i64), Entry)> {
        let writes = self.writes(&entry.writes)?;
        let singer = |(place, score): &(usize, Option<u8>)| {
            let is_fine = score.is_none_or(|score| (1..=100).contains(&score));
            let id = self.names.get(*place).filter(|_| is_fine)?;
            Some(id.map(|id| (id, *score)))
        };
        let singers = entry.singers.iter().map(singer);
        let singers: Vec<_> = singers.collect::<Option<_>>()?;
        let edit = |(place, number): &(usize, u32)| Some((self.song(*place)?, *number));
        let edits = entry.edits.iter().map(edit).collect::<Option<_>>()?;
        let is_fine = (entry.old || !writes.is_empty()) && is_time(entry.at);
        let known = Entry {
            is_old: entry.old,
            writes,
            seconds: entry.seconds,
            singers: singers.into_iter().flatten().collect(),
            edits,
        };
        let song = self.song(entry.song)?;
        is_fine.then_some(((song, entry.at), known))
    }
}

fn write((number, computer, mark): WrittenWrite) -> Write {
    Write {
        number,
        computer,
        mark,
    }
}

fn name((id, text, at): &(NameId, String, i64)) -> Option<(NameId, Name)> {
    let text = tidy(text);
    is_time(*at).then_some((*id, Name { text, at: *at }))
}

fn is_time(at: i64) -> bool {
    (0..=LAST_TIME).contains(&at)
}

#[cfg(test)]
mod tests;
