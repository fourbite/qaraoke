//! Between what is kept on this computer and what is shared: what changed here goes in, and what came in goes out.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, btree_map},
    path::{Path, PathBuf},
};

use sha2::{Digest as _, Sha256};

use super::{
    folder::is_id,
    shared::{Entry, Moment, Name, NameId, Shared, Write, Writes, join_highest, number, short},
};
use crate::{
    backup,
    digest::Digest,
    kept::{Copies, Files, Kept, Origin, Tuned},
    night::{ROOM, SungSong},
    singers::{known_as, tidy},
    song::SongSettings,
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

/// What is known about the edits of each song, by all of its entries together.
type Edits = HashMap<Digest, BTreeMap<Digest, u32>>;

/// What came in is put in with this.
struct Names {
    /// How each name is written here.
    texts: BTreeMap<NameId, String>,
}

/// Tells a file that only got another name from one that somebody edited. Both look the same at their path.
pub(crate) struct Moves<'a> {
    files: &'a Files,
    /// The songs that were here at the last look.
    had: HashSet<&'a Digest>,
    /// The songs that are at a path where they were not at the last look, or in a file that cannot be read now.
    came: HashSet<&'a Digest>,
    here: HashSet<&'a Digest>,
}

impl<'a> Moves<'a> {
    pub fn new(files: &'a Files) -> Self {
        let here = files.here.iter();
        let here = here.filter_map(|path| files.digests.get_key_value(path));
        let came = here
            .clone()
            .filter(|(path, song)| files.last_look.get(*path) != Some(*song));
        Self {
            files,
            had: files.last_look.values().collect(),
            came: came
                .map(|(_, song)| song)
                .chain(files.unread.keys())
                .collect(),
            here: here.clone().map(|(_, song)| song).collect(),
        }
    }

    /// Whether the song that is at this path now was here under another name.
    fn is_move(&self, path: &Path, now: &Digest) -> bool {
        self.files.is_settled(path)
            && self.files.last_look.get(path) != Some(now)
            && self.had.contains(now)
    }

    /// Whether the settings of the song of before belong to the one that is at their path now. They do not when one of the two
    /// only moved. A copy of the song of before that was there already says nothing.
    fn is_edit(&self, path: &Path, before: &Digest, now: &Digest) -> bool {
        self.files.is_settled(path) && !self.came.contains(before) && !self.is_move(path, now)
    }

    /// The same for settings that may have come to this path since the last look, as a backup puts them at their song. When the
    /// names of the files go back after that, nobody edited anything.
    fn is_tuned_edit(&self, path: &Path, before: &Digest, now: &Digest) -> bool {
        self.is_edit(path, before, now) && !self.is_back(path, before, now)
    }

    /// The song of these settings, when they are at a name that it does not have any more, without an edit. `None` as long as
    /// nobody can say that.
    pub fn left_behind<'b>(&self, path: &Path, tuned: &'b Tuned) -> Option<&'b Digest> {
        let Origin::SharedFor(before) = &tuned.origin else {
            return None;
        };
        let now = self.files.digest(path).filter(|now| now != before)?;
        let is_moved = self.files.is_settled(path) && !self.is_tuned_edit(path, before, &now);
        is_moved.then_some(before)
    }

    /// Whether the mark of the song of before belongs to the one that is at its path now. A mark that came to this path since the
    /// last look does not, when its song is here somewhere.
    fn is_marked_edit(&self, path: &Path, before: &Digest, now: &Digest) -> bool {
        let was_here = self.files.last_look.get(path) == Some(before);
        self.is_tuned_edit(path, before, now) && (was_here || !self.here.contains(before))
    }

    /// Whether both songs were here at the last look, and this one is at its path again. Then they only had the name of each
    /// other for a while.
    fn is_back(&self, path: &Path, before: &Digest, now: &Digest) -> bool {
        self.files.last_look.get(path) == Some(now) && self.had.contains(before)
    }
}

/// Where to show an entry.
struct Places<'a> {
    copies: &'a Copies<'a>,
    moves: Moves<'a>,
    /// At which song to show the entries of every song that somebody edited. Each is looked for once, because a file of
    /// another computer can have many entries of one song and many edits of it.
    edited: HashMap<Digest, Digest>,
}

impl<'a> Places<'a> {
    fn new(copies: &'a Copies<'a>, files: &'a Files, edits: Edits) -> Self {
        let edited = edits.into_iter().map(|(song, edits)| {
            let is_there = |song: &Digest| {
                copies.is_here(&song.waiting_path()) || files.unread.contains_key(song)
            };
            let shown = shown_at(&song, &edits, is_there);
            (song, shown)
        });
        Self {
            edited: edited.collect(),
            moves: Moves::new(files),
            copies,
        }
    }

    fn of(&self, song: &Digest) -> PathBuf {
        let shown = self.edited.get(song).unwrap_or(song);
        self.copies.place(&shown.waiting_path())
    }

    /// For an entry that is at this path already, with what is in the file there. It goes to a better song that came later, so
    /// that the order in which files come changes nothing. At a file, it does not wait for one, unless that is another song
    /// which only moved there, or its own is in a file that cannot be read now.
    fn again(&self, song: &Digest, path: PathBuf, now: Option<&Digest>) -> PathBuf {
        let shown = self.edited.get(song).unwrap_or(song);
        let has_better = || {
            Digest::waiting_at(&path).is_some()
                || self.copies.is_here(&shown.waiting_path())
                || self.moves.files.unread.contains_key(shown)
                || now.is_some_and(|now| self.moves.is_move(&path, now))
        };
        if now != Some(shown) && has_better() {
            self.of(song)
        } else {
            path
        }
    }
}

/// At the song itself or at the last edit of it that is here, also in a file that cannot be read now. Without any, an entry
/// waits for the last one.
fn shown_at(
    song: &Digest,
    edits: &BTreeMap<Digest, u32>,
    is_there: impl Fn(&Digest) -> bool,
) -> Digest {
    let mut last_first: Vec<_> = edits.iter().map(|(song, number)| (number, song)).collect();
    last_first.sort_unstable_by(|one, other| other.cmp(one));
    let edits = last_first.iter().map(|(_, edited)| *edited);
    let mut all = std::iter::once(song).chain(edits);
    let here = all.find(|song| is_there(song));
    let last = last_first.first().map_or(song, |(_, last)| last);
    here.unwrap_or(last).clone()
}

/// The entries of a song that somebody edited, each with what is in its file now. One that waits for an edit, as after a backup
/// was brought back, is at no file that could have moved. When a known edit was at the path at the last look, that is what became
/// another one or moved, and not the song.
fn edited(kept: &Kept, files: &Files, edits: &Edits) -> Vec<(Moment, Digest)> {
    let moves = Moves::new(files);
    let is_edit = |path: &Path, song: &Digest, now: &Digest| {
        let known = edits.get(song).zip(files.last_look.get(path));
        let known = known.filter(|(edits, before)| edits.contains_key(*before));
        let before = known.map_or(song, |(_, before)| before);
        Digest::waiting_at(path).is_some() || moves.is_edit(path, before, now)
    };
    let edited = kept.history.iter().filter_map(|sung| {
        let (song, now) = files.sung(sung).zip(files.digest(&sung.path))?;
        let is_edit = song != now && is_edit(&sung.path, &song, &now);
        is_edit.then(|| ((song, backup::time(sung.at)), now))
    });
    edited.collect()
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
            self.note_favourites(kept, files, write, is_first),
            self.note_settings(kept, files, write),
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

    /// Gives the id of each name, by what [`known_as`] makes of it.
    fn note_names(&mut self, kept: &Kept, random: &mut Random) -> HashMap<String, NameId> {
        let mut ids = HashMap::new();
        // One name can have an id from each computer. It is enough when one of them knows the last use.
        let mut last: HashMap<_, i64> = HashMap::new();
        for (id, name) in &self.names {
            let folded = known_as(&name.text);
            ids.entry(folded.clone()).or_insert(*id);
            let at = last.entry(folded).or_insert(name.at);
            *at = name.at.max(*at);
        }
        let used: BTreeMap<_, _> = kept.singers.iter().collect();
        for (text, at) in used {
            let at = backup::time(*at);
            let folded = known_as(text);
            // Nobody sees anything in this one, and the others would refuse it. It stays here alone.
            if folded.is_empty() {
                continue;
            }
            if last.get(&folded).is_some_and(|last| *last >= at) {
                continue;
            }
            let id = *ids.entry(folded).or_insert_with(|| random.next());
            let name = Name {
                text: tidy(text),
                at,
            };
            // Another way to write it may have been here a moment ago, with a later use.
            let known = self.names.entry(id).or_insert(name);
            known.at = at.max(known.at);
        }
        ids
    }

    /// Whoever marks a song here shares that at once. So a mark that was made for another song than the one in the file now goes
    /// along only when somebody edited that, and nobody took it away from the edited song.
    fn note_favourites(
        &mut self,
        kept: &Kept,
        files: &Files,
        write: Write,
        is_first: bool,
    ) -> bool {
        let moves = Moves::new(files);
        let mut new: BTreeMap<_, Writes> = BTreeMap::new();
        for path in &kept.favourites {
            let song = files.digest(path);
            let Some(song) = song.filter(|song| !self.favourites.contains_key(song)) else {
                continue;
            };
            let before = files.marked_before(path).filter(|_| !is_first);
            let goes_in = before.is_none_or(|before| moves.is_marked_edit(path, before, &song));
            if goes_in {
                let along = before.and_then(|before| self.along(before, &song));
                let mut writes = along.unwrap_or_else(|| [write].into());
                writes.retain(|write| !self.seen.contains(write));
                new.entry(song).or_default().extend(writes);
            }
        }
        new.retain(|_, writes| !writes.is_empty());
        self.seen.extend(new.values().flatten());
        let is_changed = new.values().any(|writes| writes.contains(&write));
        self.favourites.extend(new);
        is_changed
    }

    /// Somebody marked a song here. That is new also when it was marked already, as after its mark was taken away from the
    /// edited one.
    pub fn mark_favourite(&mut self, song: Digest, computer: u32, random: &mut Random) {
        let write = self.next_write(computer, random);
        self.favourites.entry(song).or_default().insert(write);
        self.seen.insert(write);
    }

    /// A backup that was brought back here has these favourites.
    pub fn bring_favourites(
        &mut self,
        songs: impl Iterator<Item = Digest>,
        computer: u32,
        random: &mut Random,
    ) {
        let write = self.next_write(computer, random);
        for song in songs {
            if let btree_map::Entry::Vacant(new) = self.favourites.entry(song) {
                new.insert([write].into());
                self.seen.insert(write);
            }
        }
    }

    /// Of two copies of a song with other settings that somebody chose, the first one that is not as before counts for both.
    /// The ones from before this computer had a folder give way to every later one, whenever it comes along or reads the
    /// song. The ones that moved along with an edited song keep the write that they had. A file that only got another name takes
    /// nothing along, and in the middle of a scan nobody knows that yet. Gives whether somebody chose any.
    fn note_settings(&mut self, kept: &Kept, files: &Files, write: Write) -> bool {
        let mut all: Vec<_> = kept.song_settings.iter().collect();
        all.sort_by_key(|(_, tuned)| &tuned.origin);
        let mut changed = BTreeSet::new();
        let moves = Moves::new(files);
        for (path, Tuned { settings, origin }) in all {
            let Some(song) = files.digest(path) else {
                continue;
            };
            let known = self.settings.get(&song);
            let new = match origin {
                Origin::Chosen => {
                    let is_new = known.is_none_or(|(_, known)| known != settings);
                    let is_new = is_new && changed.insert(song.clone());
                    is_new.then(|| (write, settings.clone()))
                }
                Origin::SharedFor(before) => {
                    let moved = self.moved(before, &song);
                    moved
                        .filter(|_| moves.is_tuned_edit(path, before, &song))
                        .cloned()
                }
                Origin::FromBefore => {
                    let old = Write { number: 0, ..write };
                    known.is_none().then(|| (old, settings.clone()))
                }
            };
            if let Some(new) = new {
                self.settings.insert(song, new);
            }
        }
        !changed.is_empty()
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
        let folded = self
            .names
            .iter()
            .map(|(id, name)| (*id, known_as(&name.text)));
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

    /// Notes what is in the file of each entry now, when somebody edited it and no entry of that song says so. This goes after
    /// the others came in, because an entry that said so may have gone with them. Gives whether there is anything new.
    pub fn note_edits(&mut self, kept: &Kept, files: &Files) -> bool {
        let mut is_changed = false;
        let mut edits = self.edits();
        for (moment, now) in edited(kept, files, &edits) {
            let Some(entry) = self.history.get_mut(&moment) else {
                continue;
            };
            let (song, _) = moment;
            let known = edits.entry(song).or_default();
            if !known.contains_key(&now) {
                let last = known.values().max().copied().unwrap_or_default();
                // A made-up file can have the highest number there is. Then the order is lost, and nothing else.
                let number = last.saturating_add(1);
                known.insert(now.clone(), number);
                entry.edits.insert(now, number);
                is_changed = true;
            }
        }
        is_changed
    }

    fn edits(&self) -> Edits {
        let mut edits = Edits::new();
        for ((song, _), entry) in self.history.iter().filter(|(_, one)| !one.edits.is_empty()) {
            let known = edits.entry(song.clone()).or_default();
            *known = join_highest(std::mem::take(known), entry.edits.clone());
        }
        edits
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

    /// A name that is here already stays as it is written, and so does one that is not shared because it has nothing to see.
    fn names_here(&self, kept: &mut Kept) -> Names {
        let before = std::mem::take(&mut kept.singers).into_iter();
        let (hidden, before): (HashMap<_, _>, HashMap<_, _>) =
            before.partition(|(text, _)| known_as(text).is_empty());
        kept.singers = hidden;
        let mut spelled: HashMap<_, _> = before
            .into_keys()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .rev()
            .map(|text| (known_as(&text), text))
            .collect();
        let mut texts = BTreeMap::new();
        for (id, name) in &self.names {
            let text = spelled.entry(known_as(&name.text));
            let text = text.or_insert_with(|| name.text.clone()).clone();
            let at = kept.singers.entry(text.clone()).or_insert(name.at);
            *at = name.at.max(*at);
            texts.insert(*id, text);
        }
        Names { texts }
    }

    /// The mark of the song before stays at a path as long as nobody can say whether somebody edited that.
    fn put_favourites(&self, kept: &mut Kept, files: &Files, copies: &Copies) {
        kept.favourites.retain(|path| {
            let Some(song) = files.digest(path) else {
                return true;
            };
            let waits = files.marked_before(path).is_some() && !files.is_settled(path);
            self.favourites.contains_key(&song) || waits
        });
        let all = self.favourites.keys().map(Digest::waiting_path).collect();
        copies.add(&mut kept.favourites, &all);
    }

    /// Every copy that has settings gets the same ones. What is at a file of another song goes, because it belongs to the one of
    /// before. It stays as long as nobody can say whether somebody edited that.
    fn put_settings(&self, kept: &mut Kept, files: &Files, copies: &Copies) {
        let mut missing: BTreeMap<_, _> = self.settings.iter().collect();
        let shared = |song: &Digest, settings: &SongSettings| Tuned {
            settings: settings.clone(),
            origin: Origin::SharedFor(song.clone()),
        };
        kept.song_settings.retain(|path, tuned| {
            let Some(song) = files.digest(path) else {
                return true;
            };
            let waits = tuned.is_of_another(&song) && !files.is_settled(path);
            let known = self.settings.get_key_value(&song);
            if let Some((song, (_, settings))) = known {
                missing.remove(song);
                if !waits {
                    *tuned = shared(song, settings);
                }
            }
            waits || known.is_some()
        });
        for (song, (_, settings)) in missing {
            let place = copies.place(&song.waiting_path());
            kept.song_settings.insert(place, shared(song, settings));
        }
    }

    fn put_history(&self, kept: &mut Kept, files: &Files, copies: &Copies, names: &Names) {
        let places = Places::new(copies, files, self.edits());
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
            let now = files.digest(&sung.path);
            let path = places.again(&moment.0, sung.path, now.as_ref());
            let song = Some(moment.0);
            Some(names.fill(SungSong { path, song, ..sung }, entry))
        });
        let here: Vec<_> = here.collect();
        let mut new: Vec<_> = missing
            .into_iter()
            .map(|(moment, entry)| names.new_entry(moment, entry, &places))
            .collect();
        // Two of the same second stay in the order of their songs, on every computer.
        new.sort_by_key(|sung| sung.at);
        kept.history = put_between(here, new);
    }
}

impl Names {
    fn fill(&self, sung: SungSong, entry: &Entry) -> SungSong {
        let is_hidden = |name: &String| known_as(name).is_empty();
        if entry.singers.is_empty() && sung.singer.as_ref().is_some_and(is_hidden) {
            let seconds = entry.seconds;
            return SungSong { seconds, ..sung };
        }
        // Every computer takes the first one, when there is more than one.
        let singer = entry.singers.iter().next();
        SungSong {
            singer: singer.and_then(|(id, _)| self.texts.get(id).cloned()),
            score: singer.and_then(|(_, score)| *score),
            seconds: entry.seconds,
            ..sung
        }
    }

    fn new_entry(&self, (song, at): &Moment, entry: &Entry, places: &Places) -> SungSong {
        let sung = SungSong {
            id: 0,
            path: places.of(song),
            singer: None,
            at: *at,
            seconds: 0,
            score: None,
            song: Some(song.clone()),
        };
        self.fill(sung, entry)
    }
}

/// How far apart new entries lie at the end. About a thousand of them fit below the next song that is sung here, and
/// others still fit between two of them.
pub(super) const STEP: i64 = ROOM >> 10;

/// Closer together than this, they would leave too little between them.
pub(super) const SMALLEST_STEP: i64 = 1 << 12;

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
    let rest: Vec<_> = late.into_iter().chain(new).collect();
    let (start, step) = place_at_end(last, rest.len() as i64);
    let rest = (1..).zip(rest);
    all.extend(rest.map(|(place, sung)| SungSong {
        id: start + place * step,
        ..sung
    }));
    all
}

/// After which id so many new entries go at the end, and how far apart. A song that was sung here may be on its way to
/// the disk in this moment. It has the next whole multiple of the room, and they go before it as long as they fit there.
fn place_at_end(last: i64, entries: i64) -> (i64, i64) {
    let next = (last / ROOM + 1) * ROOM;
    let step = |room: i64| (room / (entries + 1)).min(STEP);
    let here = step(next - last);
    if here < SMALLEST_STEP {
        (next, step(ROOM))
    } else {
        (last, here)
    }
}
