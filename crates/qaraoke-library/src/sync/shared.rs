//! What one computer knows, in a form in which any number of them come together in any order and end the same.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest as _, Sha256};

use crate::{digest::Digest, singers::known_as, song::SongSettings};

/// What a computer changed between two looks at the folder. The mark is random. So two copies of one computer, which
/// have its id and go on with the same number, still make two writes.
///
/// The order is the one in which settings win: by the number, and with the same one by the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Write {
    /// One higher than every number that the computer had seen, so that no clock is needed.
    pub number: u64,
    pub computer: u32,
    pub mark: u32,
}

/// The most writes of a favourite that go along when its song is edited. A real one has about one for each computer, and a
/// made-up file must not fill the list of all writes.
const MOST_ALONG: usize = 50;

impl Write {
    /// The one with which the mark of a song goes along to the edited song. It is the same on every computer that sees the
    /// edit, so that a mark that was taken away from the edited song stays away. No computer has the number 0.
    fn along_to(self, edited: &Digest) -> Self {
        let sum = Sha256::new()
            .chain_update(self.computer.to_le_bytes())
            .chain_update(self.mark.to_le_bytes())
            .chain_update(edited.as_str())
            .finalize();
        Self {
            number: self.number,
            computer: 0,
            mark: (number(&sum) >> 32) as u32,
        }
    }
}

pub(crate) type Writes = BTreeSet<Write>;

/// Random, so that a name that is typed again after it was deleted is another one.
pub(crate) type NameId = u64;

/// An entry of the history, without its song and time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    /// It was there before the computer had a folder, and goes by its song and second alone.
    pub is_old: bool,
    pub writes: Writes,
    pub seconds: u32,
    /// Who sang it, each with the score. More than one only when two computers had another name for the same second.
    pub singers: BTreeMap<NameId, Option<u8>>,
    /// What computers saw in the file of the song after somebody edited it, each with a number that is higher for a later
    /// one. It only says where to show the entry, and one entry of a song is enough to know it.
    pub edits: BTreeMap<Digest, u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Name {
    pub text: String,
    /// When it was used last, in seconds since 1970.
    pub at: i64,
}

/// A song and the second in which it was sung.
pub(crate) type Moment = (Digest, i64);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shared {
    /// The writes that this computer knows. What was made with one of them and is not here was taken away. All of them
    /// stay: a computer that was copied long ago may come back at any time.
    pub seen: Writes,
    pub favourites: BTreeMap<Digest, Writes>,
    pub settings: BTreeMap<Digest, (Write, SongSettings)>,
    pub history: BTreeMap<Moment, Entry>,
    /// The old entries that were cleared, each as the [`short`] number of its moment.
    pub cleared: BTreeSet<u64>,
    pub names: BTreeMap<NameId, Name>,
    /// The names that were deleted. Nothing but the ids is left of them.
    pub gone_names: BTreeSet<NameId>,
}

impl Shared {
    /// Takes in what another computer knows. The order in which computers come together changes nothing, and neither
    /// does doing it again.
    pub fn join(&mut self, other: Self) {
        let both = [&self.seen, &other.seen];
        self.favourites = join_keyed(
            std::mem::take(&mut self.favourites),
            other.favourites,
            |_, here, there| {
                let writes = still_there([&here, &there], both);
                (!writes.is_empty()).then_some(writes)
            },
        );
        self.cleared.extend(other.cleared);
        let cleared = &self.cleared;
        self.history = join_keyed(
            std::mem::take(&mut self.history),
            other.history,
            |moment, here, there| {
                let writes = still_there([&here.writes, &there.writes], both);
                let is_old = (here.is_old || there.is_old) && !cleared.contains(&short(moment));
                (is_old || !writes.is_empty()).then(|| Entry {
                    is_old,
                    writes,
                    seconds: here.seconds.max(there.seconds),
                    singers: join_highest(here.singers, there.singers),
                    edits: join_highest(here.edits, there.edits),
                })
            },
        );
        for (song, theirs) in other.settings {
            let last = match self.settings.remove(&song) {
                Some(ours) => ours.max(theirs),
                None => theirs,
            };
            self.settings.insert(song, last);
        }
        self.join_names(other.names, other.gone_names);
        self.seen.extend(other.seen);
    }

    fn join_names(&mut self, names: BTreeMap<NameId, Name>, gone: BTreeSet<NameId>) {
        for (id, name) in names {
            let ours = self.names.entry(id).or_insert_with(|| name.clone());
            ours.at = ours.at.max(name.at);
            // Nobody changes a name, but a made-up file may have another one for it.
            ours.text = std::mem::take(&mut ours.text).min(name.text);
        }
        self.forget(gone);
    }

    /// These names are gone, and the entries stay without them.
    fn forget(&mut self, gone: BTreeSet<NameId>) {
        self.gone_names.extend(gone);
        let gone = &self.gone_names;
        self.names.retain(|id, _| !gone.contains(id));
        for entry in self.history.values_mut() {
            entry.singers.retain(|id, _| !gone.contains(id));
        }
    }

    /// Whether somebody else goes on with the id of this computer, as after it was copied: the other one knows a write
    /// of it that this computer never made.
    pub fn is_copied(&self, computer: u32, other: &Self) -> bool {
        let mut writes = other.seen.iter();
        writes.any(|write| write.computer == computer && !self.seen.contains(write))
    }

    /// The highest number that this computer has seen. Each is one higher than one before it, so it is never higher
    /// than there are writes.
    pub fn last_number(&self) -> u64 {
        let last = self.seen.last();
        last.map_or(0, |write| write.number)
    }

    /// The settings of a song that somebody edited, when they were chosen later than what the new song has.
    pub fn moved(&self, before: &Digest, now: &Digest) -> Option<&(Write, SongSettings)> {
        let settings = self.settings.get(before)?;
        (self.settings.get(now) < Some(settings)).then_some(settings)
    }

    /// The writes with which a favourite goes along when somebody edits its song. `None` when it is none that is shared.
    pub fn along(&self, before: &Digest, edited: &Digest) -> Option<Writes> {
        let writes = self.favourites.get(before)?.iter().take(MOST_ALONG);
        Some(writes.map(|write| write.along_to(edited)).collect())
    }

    /// Somebody took a favourite away here. When the mark was made for the song before, it does not go along from there
    /// either, here or on another computer.
    pub fn take_favourite(&mut self, song: &Digest, before: Option<&Digest>) {
        let along = before.and_then(|before| self.along(before, song));
        self.seen.extend(along.unwrap_or_default());
        self.favourites.remove(song);
    }

    /// Somebody cleared the history here, without the entries that nobody could see yet. What another computer has and
    /// this one does not know stays there.
    pub fn clear_history(&mut self) {
        let history = std::mem::take(&mut self.history);
        let old = history.iter().filter(|(_, entry)| entry.is_old);
        self.cleared.extend(old.map(|(moment, _)| short(moment)));
    }

    /// Somebody deleted a name here, with every way to write it.
    pub fn forget_name(&mut self, name: &str) {
        let name = known_as(name);
        let ids = self.names.iter();
        let ids = ids.filter(|(_, known)| known_as(&known.text) == name);
        self.forget(ids.map(|(id, _)| *id).collect());
    }
}

/// The writes for which something is there after two computers came together: the ones that both have, and the ones that
/// only one has because the other did not see them yet.
fn still_there([here, there]: [&Writes; 2], [saw_here, saw_there]: [&Writes; 2]) -> Writes {
    let stay = here
        .iter()
        .filter(|write| there.contains(write) || !saw_there.contains(write));
    let come = there.iter().filter(|write| !saw_here.contains(write));
    stay.chain(come).copied().collect()
}

/// All of both, each with the higher of its two values.
pub(super) fn join_highest<K: Ord, V: Ord + Default>(
    mut here: BTreeMap<K, V>,
    there: BTreeMap<K, V>,
) -> BTreeMap<K, V> {
    for (key, theirs) in there {
        let ours = here.entry(key).or_default();
        *ours = std::mem::take(ours).max(theirs);
    }
    here
}

/// Goes through what one of the two has, or both.
fn join_keyed<K: Ord, V: Default>(
    here: BTreeMap<K, V>,
    mut there: BTreeMap<K, V>,
    join: impl Fn(&K, V, V) -> Option<V>,
) -> BTreeMap<K, V> {
    let mut all = BTreeMap::new();
    for (key, value) in here {
        let other = there.remove(&key).unwrap_or_default();
        if let Some(value) = join(&key, value, other) {
            all.insert(key, value);
        }
    }
    for (key, other) in there {
        if let Some(value) = join(&key, V::default(), other) {
            all.insert(key, value);
        }
    }
    all
}

/// A number for an old entry that was cleared. It says nothing about the song to somebody who does not have it.
pub(crate) fn short((song, at): &Moment) -> u64 {
    let sum = Sha256::new()
        .chain_update(song.as_str())
        .chain_update(at.to_le_bytes())
        .finalize();
    number(&sum)
}

/// The first bytes of a sum.
pub(super) fn number(sum: &[u8]) -> u64 {
    u64::from_be_bytes(std::array::from_fn(|place| sum[place]))
}
