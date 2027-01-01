//! Between what is kept on this computer and what is shared: what changed here goes in, and what came in goes out.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::PathBuf,
};

use sha2::{Digest as _, Sha256};

use super::{
    folder::is_id,
    shared::{Entry, Moment, Name, NameId, Shared, Write, known_as, number, short},
};
use crate::{
    backup,
    digest::Digest,
    index::fold,
    kept::{Copies, Files, Kept},
    night::{ROOM, SungSong},
};

/// Numbers that nobody can guess, from one that the system made.
pub(crate) struct Random {
    seed: [u8; 32],
    given: u64,
}

impl Random {
    pub fn new(seed: [u8; 32]) -> Self {
        Self { seed, given: 0 }
    }

    pub fn next(&mut self) -> u64 {
        self.given += 1;
        let sum = Sha256::new()
            .chain_update(self.seed)
            .chain_update(self.given.to_le_bytes())
            .finalize();
        number(&sum)
    }

    pub fn short(&mut self) -> u32 {
        (self.next() >> 32) as u32
    }

    /// The number in the name of a file.
    pub fn id(&mut self) -> u32 {
        loop {
            let id = self.short();
            if is_id(id) {
                return id;
            }
        }
    }
}

/// What came in is put in with this.
struct Names {
    /// How each name is written here.
    texts: BTreeMap<NameId, String>,
}

impl Shared {
    /// Takes in what was added or changed on this computer since the last time. What was taken away is not looked for:
    /// a song whose file changed or whose drive is gone would look the same. Whoever takes something away says so.
    ///
    /// `is_first` when the computer had no folder until now.
    pub fn note(
        &mut self,
        kept: &Kept,
        files: &Files,
        computer: u32,
        is_first: bool,
        random: &mut Random,
    ) {
        let write = self.next_write(computer, random);
        let ids = self.note_names(kept, random);
        let is_changed = [
            self.note_favourites(kept, files, write),
            self.note_settings(kept, files, write, is_first),
            self.note_history(kept, files, (!is_first).then_some(write), &ids),
        ];
        if is_changed.contains(&true) {
            self.seen.insert(write);
        }
    }

    fn next_write(&self, computer: u32, random: &mut Random) -> Write {
        Write {
            number: self.last_number() + 1,
            computer,
            mark: random.short(),
        }
    }

    /// The first time, nothing goes. An old entry that was cleared on another computer before this one came along is
    /// here as if it was new.
    pub fn keep_cleared(&mut self, others: &Self, computer: u32, random: &mut Random) {
        let write = self.next_write(computer, random);
        let mut is_changed = false;
        for (moment, entry) in &mut self.history {
            if others.cleared.contains(&short(moment)) {
                entry.writes.insert(write);
                is_changed = true;
            }
        }
        if is_changed {
            self.seen.insert(write);
        }
    }

    /// Gives the id of each name, by what [`fold`] makes of it.
    fn note_names(&mut self, kept: &Kept, random: &mut Random) -> HashMap<String, NameId> {
        let mut ids = HashMap::new();
        // One name can have an id from each computer. It is enough when one of them knows the last use.
        let mut last: HashMap<_, i64> = HashMap::new();
        for (id, name) in &self.names {
            let folded = fold(&name.text);
            ids.entry(folded.clone()).or_insert(*id);
            let at = last.entry(folded).or_insert(name.at);
            *at = name.at.max(*at);
        }
        let used: BTreeMap<_, _> = kept.singers.iter().collect();
        for (text, at) in used {
            let at = backup::time(*at);
            let folded = known_as(text);
            if last.get(&folded).is_some_and(|last| *last >= at) {
                continue;
            }
            let id = *ids.entry(folded).or_insert_with(|| random.next());
            let name = Name {
                text: backup::short(text),
                at,
            };
            self.names.entry(id).or_insert(name).at = at;
        }
        ids
    }

    fn note_favourites(&mut self, kept: &Kept, files: &Files, write: Write) -> bool {
        let before = self.favourites.len();
        for song in kept.favourites.iter().filter_map(|path| files.digest(path)) {
            let new = || [write].into();
            self.favourites.entry(song).or_insert_with(new);
        }
        self.favourites.len() > before
    }

    /// Of two copies of a song with other settings, the first one that is not as before counts for both. Settings from
    /// before this computer had a folder give way to every later one, whenever it comes along or reads the song. Gives
    /// whether there are others.
    fn note_settings(&mut self, kept: &Kept, files: &Files, write: Write, is_first: bool) -> bool {
        let is_old = |path: &PathBuf| is_first || files.from_before.contains(path);
        let mut all: Vec<_> = kept.song_settings.iter().collect();
        all.sort_by_key(|(path, _)| is_old(path));
        let mut changed = BTreeSet::new();
        let mut is_changed = false;
        for (path, settings) in all {
            let Some(song) = files.digest(path) else {
                continue;
            };
            let is_old = is_old(path);
            let known = self.settings.get(&song);
            let is_new = known.is_none_or(|(_, known)| known != settings && !is_old);
            if is_new && changed.insert(song.clone()) {
                let number = if is_old { 0 } else { write.number };
                let write = Write { number, ..write };
                self.settings.insert(song, (write, settings.clone()));
                is_changed |= !is_old;
            }
        }
        is_changed
    }

    /// Without a write, the entries are from before.
    fn note_history(
        &mut self,
        kept: &Kept,
        files: &Files,
        write: Option<Write>,
        ids: &HashMap<String, NameId>,
    ) -> bool {
        let before = self.history.len();
        let folded = self.names.iter().map(|(id, name)| (*id, fold(&name.text)));
        let folded: HashMap<_, _> = folded.collect();
        for sung in &kept.history {
            let Some(song) = files.sung(sung) else {
                continue;
            };
            let new = || Entry {
                is_old: write.is_none(),
                writes: write.into_iter().collect(),
                ..Entry::default()
            };
            let entry = self
                .history
                .entry((song, backup::time(sung.at)))
                .or_insert_with(new);
            entry.seconds = entry.seconds.max(sung.seconds);
            let Some(name) = sung.singer.as_deref().map(known_as) else {
                continue;
            };
            // Somebody may have typed the same name on two computers. The entry has the id of one of them.
            let mut known = entry.singers.keys().copied();
            let id = known.find(|id| folded.get(id) == Some(&name));
            if let Some(id) = id.or_else(|| ids.get(&name).copied()) {
                let score = entry.singers.entry(id).or_default();
                *score = sung.score.max(*score);
            }
        }
        write.is_some() && self.history.len() > before
    }

    /// Gives what this computer has after this. A song that nobody looked into stays as it is, and so does everything
    /// that is not shared.
    pub fn put_into(&self, kept: Kept, files: &Files) -> Kept {
        let (mut kept, copies) = kept.at_the_songs(files);
        let names = self.names_here(&mut kept);
        self.put_favourites(&mut kept, files, &copies);
        self.put_settings(&mut kept, files, &copies);
        self.put_history(&mut kept, files, &copies, &names);
        kept
    }

    /// A name that is here already stays as it is written.
    fn names_here(&self, kept: &mut Kept) -> Names {
        let before = std::mem::take(&mut kept.singers);
        let mut spelled: HashMap<_, _> = before
            .into_keys()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .rev()
            .map(|text| (known_as(&text), text))
            .collect();
        let mut texts = BTreeMap::new();
        for (id, name) in &self.names {
            let text = spelled.entry(fold(&name.text));
            let text = text.or_insert_with(|| name.text.clone()).clone();
            let at = kept.singers.entry(text.clone()).or_insert(name.at);
            *at = name.at.max(*at);
            texts.insert(*id, text);
        }
        Names { texts }
    }

    fn put_favourites(&self, kept: &mut Kept, files: &Files, copies: &Copies) {
        kept.favourites.retain(|path| {
            let song = files.digest(path);
            song.is_none_or(|song| self.favourites.contains_key(&song))
        });
        let all = self.favourites.keys().map(Digest::waiting_path).collect();
        copies.add(&mut kept.favourites, &all);
    }

    /// Every copy that has settings gets the same ones.
    fn put_settings(&self, kept: &mut Kept, files: &Files, copies: &Copies) {
        let mut missing: BTreeMap<_, _> = self.settings.iter().collect();
        for (path, settings) in &mut kept.song_settings {
            let song = files.digest(path);
            if let Some((_, shared)) = song.as_ref().and_then(|song| self.settings.get(song)) {
                settings.clone_from(shared);
                song.map(|song| missing.remove(&song));
            }
        }
        for (song, (_, settings)) in missing {
            let place = copies.place(&song.waiting_path());
            kept.song_settings.insert(place, settings.clone());
        }
    }

    fn put_history(&self, kept: &mut Kept, files: &Files, copies: &Copies, names: &Names) {
        let mut missing: BTreeMap<_, _> = self.history.iter().collect();
        let here = std::mem::take(&mut kept.history);
        let moment = |sung: &SungSong| Some((files.sung(sung)?, backup::time(sung.at)));
        let is_waiting = |sung: &SungSong| Digest::waiting_at(&sung.path).is_some();
        let at_a_song = here.iter().filter(|sung| !is_waiting(sung));
        let at_a_song: HashSet<_> = at_a_song.filter_map(moment).collect();
        let here = here.into_iter().filter_map(|sung| {
            let Some(moment) = moment(&sung) else {
                return Some(sung);
            };
            // A backup from before the song was edited brings the same entry a second time.
            if is_waiting(&sung) && at_a_song.contains(&moment) {
                return None;
            }
            let entry = self.history.get(&moment)?;
            missing.remove(&moment);
            let song = Some(moment.0);
            Some(names.fill(SungSong { song, ..sung }, entry))
        });
        let here: Vec<_> = here.collect();
        let mut new: Vec<_> = missing
            .into_iter()
            .map(|(moment, entry)| names.new_entry(moment, entry, copies))
            .collect();
        // Two of the same second stay in the order of their songs, on every computer.
        new.sort_by_key(|sung| sung.at);
        kept.history = put_between(here, new);
    }
}

impl Names {
    fn fill(&self, sung: SungSong, entry: &Entry) -> SungSong {
        // Every computer takes the first one, when there is more than one.
        let singer = entry.singers.iter().next();
        SungSong {
            singer: singer.and_then(|(id, _)| self.texts.get(id).cloned()),
            score: singer.and_then(|(_, score)| *score),
            seconds: entry.seconds,
            ..sung
        }
    }

    fn new_entry(&self, (song, at): &Moment, entry: &Entry, copies: &Copies) -> SungSong {
        let sung = SungSong {
            id: 0,
            path: copies.place(&song.waiting_path()),
            singer: None,
            at: *at,
            seconds: 0,
            score: None,
            song: Some(song.clone()),
        };
        self.fill(sung, entry)
    }
}

/// Puts the new entries where their time is, and gives them ids that fit there. The ones that are here keep theirs, and
/// their order, because somebody may have put the clock back.
pub(super) fn put_between(here: Vec<SungSong>, new: Vec<SungSong>) -> Vec<SungSong> {
    let mut new = new.into_iter().peekable();
    let mut all: Vec<SungSong> = Vec::with_capacity(here.len() + new.len());
    // No room is left there after dozens of looks, each with an entry between the same two. They go to the end then.
    let mut late = Vec::new();
    for sung in here {
        let mut earlier: Vec<_> =
            std::iter::from_fn(|| new.next_if(|new| new.at < sung.at)).collect();
        let before = all.last().map_or(0, |last| last.id);
        let step = (sung.id - before) / (earlier.len() as i64 + 1);
        if step == 0 {
            late.append(&mut earlier);
        }
        for (place, entry) in (1..).zip(earlier) {
            all.push(SungSong {
                id: before + place * step,
                ..entry
            });
        }
        all.push(sung);
    }
    let last = all.last().map_or(0, |last| last.id);
    // An entry that is being saved in this moment has a whole multiple of the room.
    let ends = ((last + ROOM / 2) / ROOM..).map(|place| place * ROOM + ROOM / 2);
    let rest = late.into_iter().chain(new).zip(ends);
    all.extend(rest.map(|(sung, id)| SungSong { id, ..sung }));
    all
}
