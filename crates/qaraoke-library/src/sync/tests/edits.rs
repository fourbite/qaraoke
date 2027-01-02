//! The same with songs that somebody edits, and with backups. Each of three songs has a file that is another one on each
//! computer until somebody copies it there.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use super::*;

const SONGS: u8 = 3;

/// What is at a place without a file.
const NONE: (u8, u8) = (u8::MAX, 0);

/// The file of a song after so many edits.
fn version(song: u8, version: u8) -> Digest {
    static DIGESTS: LazyLock<Vec<Digest>> = LazyLock::new(|| {
        let all = (0..=u8::MAX).flat_map(|song| (0..10).map(move |one| [7, song, one]));
        all.map(|one| Digest::of_bytes(&one)).collect()
    });
    DIGESTS[usize::from(song) * 10 + usize::from(version)].clone()
}

/// The song of a file at its identity, whichever version it is.
fn song_of(identity: &Path) -> u8 {
    let is_it = |song: &u8| (0..10).any(|one| version(*song, one).waiting_path() == identity);
    (0..=u8::MAX).find(is_it).unwrap()
}

fn place(song: u8) -> PathBuf {
    format!("/{song}.kar").into()
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Sing(usize, u8),
    Tune(usize, u8),
    Like(usize, u8),
    Unlike(usize, u8),
    /// The file of a song is this one from now on.
    Edit(usize, u8, u8),
    /// The files of two songs get the name of each other.
    Swap(usize, u8, u8),
    /// The file of the first song is a copy of the second one from now on.
    Replace(usize, u8, u8),
    /// The files of two songs get the name of each other, and the scan has read only the first one so far.
    Half(usize, u8, u8),
    /// A new song gets the name of the first one, and that gets the name of the second one, where nobody can read it so far.
    Hide(usize, u8, u8),
    /// The scan ends, and every file can be read.
    Rest(usize),
    /// Somebody stops to share. The next look begins again.
    Stop(usize),
    Look(usize),
    Save(usize),
    /// Brings back the last backup, of whichever computer.
    BringBack(usize),
    Clear(usize),
}

use self::Step::{
    BringBack, Clear, Edit, Half, Hide, Like, Look, Replace, Rest, Save, Sing, Stop, Swap, Tune,
    Unlike,
};

struct Computer {
    kept: Kept,
    member: Member,
    /// The song and the version that is at each place.
    files: [(u8, u8); SONGS as usize],
    /// What a scan that goes on did not read yet.
    unread: Vec<(u8, (u8, u8))>,
    /// What is in a file that cannot be read.
    hidden: Vec<(u8, (u8, u8))>,
    /// Files that were always there and cannot be read.
    copies: Vec<(u8, u8)>,
    /// What could not be read at the last look, and whether a song waited for it.
    last_unread: HashMap<PathBuf, (Digest, bool)>,
    last_look: HashMap<PathBuf, Digest>,
    /// The song for which each favourite was marked.
    marked: HashMap<PathBuf, Digest>,
    /// What was last at the places without a file.
    gone: HashMap<PathBuf, Digest>,
    random: Random,
    /// The choices that were made here or came in, each by its key. Every one has another.
    knows: BTreeSet<i8>,
}

#[derive(Default)]
struct World {
    computers: Vec<Computer>,
    folder: BTreeMap<u32, (Shared, BTreeSet<i8>)>,
    backup: Option<Kept>,
    sung: BTreeSet<(i64, PathBuf)>,
    /// The song of each choice, and whether the folder was shared by then.
    chosen: BTreeMap<i8, (u8, bool)>,
    /// The choices of which somebody knew who chose something else.
    undone: BTreeSet<i8>,
}

impl Computer {
    fn files(&self) -> Files {
        let songs = (0..SONGS).zip(self.files).filter(|(_, file)| *file != NONE);
        let digests = songs.map(|(at, (song, number))| (place(at), version(song, number)));
        let digests: HashMap<_, _> = digests.collect();
        let (unread, awaited) = self.unread_songs();
        Files {
            unread,
            awaited,
            away: self.hidden.iter().map(|(at, _)| place(*at)).collect(),
            here: digests.keys().cloned().collect(),
            digests: digests.into_iter().chain(self.gone.clone()).collect(),
            is_partial: !self.unread.is_empty(),
            last_look: self.last_look.clone(),
            marked: self.marked.clone(),
            ..Files::default()
        }
    }

    /// What is in each file that cannot be read.
    fn unread_files(&self) -> HashMap<PathBuf, Digest> {
        let hidden = self.hidden.iter().map(|(at, file)| (place(*at), *file));
        let copies = self.copies.iter();
        let copies = copies.map(|file| (format!("/copy/{file:?}").into(), *file));
        let files = hidden.chain(copies);
        files
            .map(|(path, (song, number))| (path, version(song, number)))
            .collect()
    }

    /// As the store does it.
    fn unread_songs(&self) -> (HashMap<Digest, String>, Vec<PathBuf>) {
        let (mut songs, mut awaited) = (HashMap::new(), Vec::new());
        for (path, song) in self.unread_files() {
            let last = self.last_unread.get(&path);
            let last = last.filter(|(last, _)| *last == song);
            let is_new = last.is_none() && self.last_look.get(&path) != Some(&song);
            let is_awaited = last.is_some_and(|(_, is_awaited)| *is_awaited)
                && self.last_look.contains_key(&song.waiting_path());
            let was_here = || self.last_look.values().any(|last| *last == song);
            if is_awaited || is_new && was_here() {
                songs.insert(song, String::new());
                awaited.push(path);
            }
        }
        (songs, awaited)
    }

    fn end_scan(&mut self) {
        let hidden = std::mem::take(&mut self.hidden);
        for (at, file) in std::mem::take(&mut self.unread).into_iter().chain(hidden) {
            self.put_file(at, file);
        }
    }

    /// As the store does it when a scan finds another file.
    fn put_file(&mut self, at: u8, file: (u8, u8)) {
        let before = self.files();
        for sung in &mut self.kept.history {
            if sung.path == place(at) {
                sung.song = before.sung(sung);
            }
        }
        self.bring_mark(at, file, &before);
        let old = std::mem::replace(&mut self.files[usize::from(at)], file);
        if file == NONE {
            if old != NONE {
                self.gone.insert(place(at), version(old.0, old.1));
            }
            return;
        }
        self.gone.remove(&place(at));
        let waiting = version(file.0, file.1).waiting_path();
        if self.kept.favourites.remove(&waiting) {
            self.kept.favourites.insert(place(at));
            self.note_marks();
        }
    }

    /// As the store does it.
    fn bring_mark(&mut self, at: u8, file: (u8, u8), files: &Files) {
        let path = place(at);
        let Some(song) = files.digests.get(&path) else {
            return;
        };
        let is_marked = |path: &PathBuf| self.kept.favourites.contains(path);
        let mut copies = files.here.iter().filter(|path| is_marked(path));
        let is_lost = file != NONE
            && version(file.0, file.1) != *song
            && self.marked.values().any(|marked| marked == song)
            && self.last_look.get(&path) != Some(song)
            && copies.all(|path| files.digests.get(path) != Some(song));
        let shared = self.member.shared.as_ref().filter(|_| is_lost);
        if shared.is_some_and(|shared| shared.favourites.contains_key(song))
            && self.kept.favourites.insert(path.clone())
        {
            self.marked.insert(path, song.clone());
        }
    }

    /// As the library does it for a backup and when the sharing ends.
    fn look_alone(&self) -> (Kept, Files) {
        let files = Files {
            is_last: true,
            ..self.files()
        };
        let kept = self.member.clone().look_alone(self.kept.clone(), &files);
        (kept, files)
    }

    fn stop(&mut self) {
        self.kept = self.look_alone().0;
        for tuned in self.kept.song_settings.values_mut() {
            tuned.origin = Origin::Chosen;
        }
        self.member = super::Computer::new(self.member.id + 10).member;
        self.last_look.clear();
        self.last_unread.clear();
        self.note_marks();
    }

    /// As the store does it: a mark that is there already stays the one for its song.
    fn note_marks(&mut self) {
        let files = self.files();
        let marks = &self.kept.favourites;
        self.marked.retain(|path, _| marks.contains(path));
        for path in marks {
            if let Some(song) = files.digest(path) {
                self.marked.entry(path.clone()).or_insert(song);
            }
        }
    }

    /// As the store does it.
    fn like(&mut self, song: u8) {
        let files = self.files();
        if self.kept.favourites.insert(place(song)) {
            self.note_marks();
            let digest = files.digest(&place(song)).unwrap();
            let (id, random) = (self.member.id, &mut self.random);
            if let Some(shared) = &mut self.member.shared {
                shared.mark_favourite(digest, id, random);
            }
        }
    }

    fn unlike(&mut self, song: u8) {
        let files = self.files();
        if self.kept.favourites.remove(&place(song)) {
            let digest = files.digest(&place(song)).unwrap();
            let before = files.marked_before(&place(song)).cloned();
            let marked = &self.marked;
            self.kept
                .favourites
                .retain(|path| files.here.contains(path) || marked.get(path) != Some(&digest));
            self.note_marks();
            let mut others = self.kept.favourites.iter();
            let mut others = others.by_ref().filter(|path| files.here.contains(*path));
            let is_last = others.all(|path| files.digest(path).as_ref() != Some(&digest));
            if let Some(shared) = self.member.shared.as_mut().filter(|_| is_last) {
                shared.take_favourite(&digest, before.as_ref());
            }
        }
    }
}

impl World {
    fn new() -> Self {
        let computer = |id: u32| Computer {
            kept: Kept::default(),
            member: super::Computer::new(id).member,
            files: std::array::from_fn(|song| (song as u8, 0)),
            unread: Vec::new(),
            hidden: Vec::new(),
            copies: Vec::new(),
            last_unread: HashMap::new(),
            last_look: HashMap::new(),
            marked: HashMap::new(),
            gone: HashMap::new(),
            random: Random::new([id as u8; 32]),
            knows: BTreeSet::new(),
        };
        Self {
            computers: (1..4).map(computer).collect(),
            ..Self::default()
        }
    }

    /// In every second case, each computer has a copy of every song that it can have, and cannot read it.
    fn of_case(case: u64) -> Self {
        let mut world = Self::new();
        if case % 2 == 1 {
            let songs = (0..2 * SONGS).flat_map(|song| (0..10).map(move |one| (song, one)));
            for computer in &mut world.computers {
                computer.copies = songs.clone().collect();
            }
        }
        world
    }

    fn go(&mut self, step: Step, now: usize) {
        let (Sing(at, _)
        | Tune(at, _)
        | Like(at, _)
        | Unlike(at, _)
        | Edit(at, ..)
        | Swap(at, ..)
        | Replace(at, ..)
        | Half(at, ..)
        | Hide(at, ..)
        | Rest(at)
        | Stop(at)
        | Look(at)
        | Save(at)
        | BringBack(at)
        | Clear(at)) = step;
        let computer = &mut self.computers[at];
        if !matches!(step, Look(_) | Save(_) | Stop(_)) {
            computer.end_scan();
        }
        match step {
            Sing(_, song) => {
                let last = computer.kept.history.last().map_or(0, |last| last.id);
                let entry = sung((last / ROOM + 1) * ROOM, 0, now as i64, "Ann");
                let path = place(song);
                self.sung.insert((entry.at, path.clone()));
                computer.kept.history.push(SungSong { path, ..entry });
            }
            Tune(_, song) => {
                let chosen = &self.chosen;
                let before = computer.knows.iter().copied();
                let before = before.filter(|key| chosen[key].0 == song);
                let is_shared = computer.member.shared.is_some();
                // Among the ones from before a folder was shared, nobody can say which is newer.
                let before = before.filter(|_| is_shared);
                self.undone.extend(before);
                let key = now as i8;
                self.chosen.insert(key, (song, is_shared));
                computer.knows.insert(key);
                let tuned = tuned(key, Origin::Chosen);
                computer.kept.song_settings.insert(place(song), tuned);
            }
            Like(_, song) => computer.like(song),
            Unlike(_, song) => computer.unlike(song),
            Edit(_, song, number) => computer.put_file(song, (song, number)),
            Swap(_, one, other) => {
                let files = [one, other].map(|song| computer.files[usize::from(song)]);
                computer.put_file(one, files[1]);
                computer.put_file(other, files[0]);
            }
            Replace(_, song, other) => {
                computer.put_file(song, computer.files[usize::from(other)]);
            }
            Half(_, one, other) => {
                let files = [one, other].map(|song| computer.files[usize::from(song)]);
                computer.put_file(one, files[1]);
                computer.unread.push((other, files[0]));
            }
            Hide(_, song, other) => {
                let file = computer.files[usize::from(song)];
                computer.put_file(song, (SONGS + now as u8, 0));
                computer.hidden.push((other, file));
            }
            Rest(_) => {}
            Stop(_) => {
                self.folder.remove(&computer.member.id);
                computer.stop();
            }
            Look(_) => self.look(at),
            // The same as in `Backup::new`.
            Save(_) => {
                let (mut kept, files) = computer.look_alone();
                for sung in &mut kept.history {
                    sung.song = files.sung(sung);
                }
                for tuned in kept.song_settings.values_mut() {
                    tuned.origin = Origin::FromBefore;
                }
                self.backup = Some(kept.with_paths(|path| files.identity(path)));
            }
            BringBack(_) => {
                if let Some(backup) = self.backup.clone() {
                    let songs = backup.favourites.iter();
                    let songs = songs.filter_map(|path| Digest::waiting_at(path));
                    let (id, random) = (computer.member.id, &mut computer.random);
                    if let Some(shared) = &mut computer.member.shared {
                        shared.bring_favourites(songs, id, random);
                    }
                    let kept = std::mem::take(&mut computer.kept);
                    // The same as in `Backup::bring_back`.
                    let files = Files {
                        is_last: true,
                        ..computer.files()
                    };
                    computer.kept = kept.put_together(backup, &files);
                    computer.note_marks();
                    for (place, sung) in (1..).zip(&mut computer.kept.history) {
                        sung.id = place * ROOM;
                    }
                }
            }
            Clear(_) => {
                computer.kept.history.clear();
                computer.member.shared.as_mut().map(Shared::clear_history);
            }
        }
    }

    fn look(&mut self, at: usize) {
        let computer = &mut self.computers[at];
        let mut found = SyncFound::default();
        for (id, (other, knows)) in &self.folder {
            found.computers.push((*id, other.clone()));
            computer.knows.extend(knows);
        }
        let (files, random) = (computer.files(), &mut computer.random);
        let kept = std::mem::take(&mut computer.kept);
        let is_first = computer.member.shared.is_none();
        let together = computer.member.come_together(kept, &files, found, random);
        computer.kept = together.kept;
        let file = (together.file.shared, computer.knows.clone());
        self.folder.insert(computer.member.id, file);
        // About a file out of reach, the last one still counts.
        let is_near = |path: &PathBuf| !files.away.contains(path);
        if is_first {
            computer.marked.clear();
        } else if !files.is_partial {
            computer.marked.retain(|path, _| !is_near(path));
        }
        computer.note_marks();
        if !files.is_partial {
            let last = &mut computer.last_look;
            last.retain(|path, _| files.here.contains(path));
            let near = files.digests.iter();
            let near = near.filter(|(path, _)| files.here.contains(*path) && is_near(path));
            last.extend(near.map(|(path, song)| (path.clone(), song.clone())));
            let found = files.here.iter().filter(|path| is_near(path));
            let found: HashSet<_> = found.filter_map(|path| files.digests.get(path)).collect();
            let waiting = files.unread.keys().filter(|song| !found.contains(*song));
            last.extend(waiting.map(|song| (song.waiting_path(), song.clone())));
            let unread = computer.unread_files().into_iter();
            let unread = unread.map(|(path, song)| {
                let is_awaited = files.awaited.contains(&path);
                (path, (song, is_awaited))
            });
            computer.last_unread = unread.collect();
        }
        // Another look without a change in between is the same as none.
        let (mut again, kept) = (computer.member.clone(), computer.kept.clone());
        let (files, nothing) = (computer.files(), SyncFound::default());
        let together = again.come_together(kept, &files, nothing, &mut computer.random);
        assert_eq!(again, computer.member);
        assert_eq!(together.kept, computer.kept);
    }

    /// Everybody gets the same files and looks until nothing is new, and then all have the same.
    fn check(mut self, steps: &[Step]) {
        for computer in &mut self.computers {
            computer.end_scan();
            (0..SONGS).for_each(|song| computer.put_file(song, (song, 9)));
        }
        for at in [0, 1, 2, 0, 1, 2, 0, 1, 2] {
            self.look(at);
        }
        let first = &self.computers[0].kept;
        for computer in &self.computers {
            let history = computer.kept.history.iter();
            let history: Vec<_> = history.map(|sung| (sung.at, sung.path.clone())).collect();
            let once: BTreeSet<_> = history.iter().cloned().collect();
            assert_eq!(history.len(), once.len(), "{steps:?}");
            let is_moved = steps
                .iter()
                .any(|step| matches!(step, Swap(..) | Replace(..) | Half(..) | Hide(..) | Stop(_)));
            if is_moved || steps.iter().any(|step| matches!(step, Clear(_))) {
                let first = first.history.iter();
                let first: BTreeSet<_> = first.map(|sung| (sung.at, sung.path.clone())).collect();
                assert_eq!(once, first, "{steps:?}");
                if !steps.iter().any(|step| matches!(step, Clear(_))) {
                    assert_eq!(once.len(), self.sung.len(), "{steps:?}");
                }
            } else {
                // Each at its song, also for who got the file late.
                assert_eq!(once, self.sung, "{steps:?}");
            }
            for song in 0..SONGS {
                let is_liked = |kept: &Kept| kept.favourites.contains(&place(song));
                assert_eq!(is_liked(&computer.kept), is_liked(first), "{steps:?}");
                let likes = |step: &Step| matches!(step, Like(_, one) if *one == song);
                let is_any = steps.iter().any(likes);
                if !is_moved && !steps.iter().any(|step| matches!(step, Unlike(..))) {
                    assert_eq!(is_liked(first), is_any, "{steps:?}");
                }
                let tuned = |kept: &Kept| kept.song_settings.get(&place(song)).cloned();
                let tuned = [&computer.kept, first].map(tuned);
                assert_eq!(tuned[0], tuned[1], "{steps:?}");
                if !is_moved {
                    self.check_key(song, tuned[0].as_ref().map(|one| one.settings.key), steps);
                }
            }
        }
    }

    /// Nobody knew of this choice and chose something else. One from before the folder was shared gives way to all others.
    fn check_key(&self, song: u8, key: Option<i8>, steps: &[Step]) {
        let chosen = self.chosen.iter().filter(|(_, (one, _))| *one == song);
        let chosen: BTreeMap<_, _> = chosen.map(|(key, (_, shared))| (*key, *shared)).collect();
        let Some(key) = key else {
            return assert!(chosen.is_empty(), "{steps:?}");
        };
        assert!(!self.undone.contains(&key), "{key} {steps:?}");
        let is_shared = chosen.values().any(|is_shared| *is_shared);
        assert_eq!(chosen[&key], is_shared, "{key} {steps:?}");
    }
}

fn run(steps: &[Step]) {
    run_in(World::new(), steps);
}

fn run_in(mut world: World, steps: &[Step]) {
    for (now, step) in (1..).zip(steps) {
        world.go(*step, now);
    }
    world.check(steps);
}

#[test]
fn a_mark_from_between_two_edits_stays() {
    run(&[Look(0), Edit(0, 1, 1), Like(0, 1), Edit(0, 1, 2)]);
}

#[test]
fn an_edit_that_is_taken_back_keeps_the_later_choice() {
    run(&[
        Tune(0, 1),
        Look(0),
        Look(1),
        Edit(0, 1, 1),
        Tune(0, 1),
        Look(0),
        Edit(0, 1, 0),
        Look(0),
        Look(1),
    ]);
}

/// Each case depends on its number only, so that it can be repeated.
#[test]
fn edits_and_backups_end_the_same_everywhere() {
    for case in 0..600 {
        let mut random = Rng::with_seed(case);
        let clears = random.bool();
        // The last one joins late in half of them, often with a backup.
        let late = if random.bool() { 40 } else { 0 };
        let steps: Vec<_> = (0..random.usize(5..80))
            .map(|now| {
                let computers = if now < late { 2 } else { 3 };
                let (at, song) = (random.usize(0..computers), random.u8(0..SONGS));
                match random.u8(0..18) {
                    0..3 => Sing(at, song),
                    3..5 => Tune(at, song),
                    5..8 => Edit(random.usize(0..3), song, random.u8(0..4)),
                    8 => Save(at),
                    9 | 10 => BringBack(random.usize(0..3)),
                    11 if clears => Clear(at),
                    12 => Like(at, song),
                    13 if clears => Unlike(at, song),
                    _ => Look(at),
                }
            })
            .collect();
        run_in(World::of_case(case), &steps);
    }
}

/// The same when files also get other names, and when another song replaces one. Nobody can say then where an entry of a song
/// that is gone belongs, but it is there once, and at the same place everywhere.
#[test]
fn files_that_move_end_the_same_everywhere() {
    for case in 0..600 {
        let mut random = Rng::with_seed(case);
        let steps: Vec<_> = (0..random.usize(5..80))
            .map(|_| {
                let (at, song) = (random.usize(0..3), random.u8(0..SONGS));
                let other = (song + random.u8(1..SONGS)) % SONGS;
                match random.u8(0..20) {
                    0..3 => Sing(at, song),
                    3..5 => Tune(at, song),
                    5 | 6 => Edit(at, song, random.u8(0..4)),
                    7 => Swap(at, song, other),
                    8 => Half(at, song, other),
                    9 => Replace(at, song, other),
                    10 => Save(at),
                    11 => BringBack(at),
                    12 => Like(at, song),
                    13 => Unlike(at, song),
                    14 => Hide(at, song, other),
                    15 => Stop(at),
                    _ => Look(at),
                }
            })
            .collect();
        run_in(World::of_case(case), &steps);
    }
}

/// Every file has the key that somebody chose last for its song.
fn check_keys(computer: &Computer, keys: &BTreeMap<u8, i8>, case: u64) {
    for (at, (own, _)) in (0..SONGS).zip(&computer.files) {
        let tuned = computer.kept.song_settings.get(&place(at));
        let key = tuned.map(|tuned| tuned.settings.key);
        assert_eq!(key.as_ref(), keys.get(own), "case {case}");
    }
}

/// Without an edit, each song keeps the last choice for it and its entries, whatever the names of the files are.
#[test]
fn files_that_only_swap_their_names_keep_everything() {
    for case in 0..300 {
        let mut random = Rng::with_seed(case);
        let mut world = World::of_case(case);
        world.backup = Some(Kept::default());
        let mut keys = BTreeMap::new();
        let mut entries = BTreeSet::new();
        let mut liked = BTreeSet::new();
        (0..3).for_each(|at| world.look(at));
        for now in 1..random.usize(5..40) {
            let (at, song) = (random.usize(0..3), random.u8(0..SONGS));
            // It knows all that happened before, and the others hear of this.
            world.look(at);
            let (own, _) = world.computers[at].files[usize::from(song)];
            let step = match random.u8(0..6) {
                0 => {
                    keys.insert(own, now as i8);
                    Tune(at, song)
                }
                1 => {
                    entries.insert((now as i64, own));
                    Sing(at, song)
                }
                2 => Swap(at, song, (song + 1) % SONGS),
                3 => {
                    liked.insert(own);
                    Like(at, song)
                }
                4 => {
                    liked.remove(&own);
                    Unlike(at, song)
                }
                _ => Half(at, song, (song + 1) % SONGS),
            };
            world.go(step, now);
            let is_moved = matches!(step, Swap(..) | Half(..));
            if is_moved && random.bool() {
                // A backup from a moment ago or from long before, and then files get other names again, or the ones from before.
                let backup = world.backup.as_ref().unwrap();
                liked.extend(backup.favourites.iter().map(|path| song_of(path)));
                world.go(BringBack(at), now);
                check_keys(&world.computers[at], &keys, case);
                if random.bool() {
                    let first = random.u8(0..SONGS);
                    world.go(Swap(at, first, (first + 1) % SONGS), now);
                }
            } else if is_moved && random.bool() {
                // The others know all of it. What only this computer has would give way to what they have.
                (0..3)
                    .filter(|one| *one != at)
                    .for_each(|one| world.look(one));
                world.go(Stop(at), now);
            }
            world.look(at);
            world.go(Rest(at), now);
            world.look(at);
            if random.u8(0..4) == 0 {
                world.go(Save(at), now);
            }
        }
        for at in [0, 1, 2] {
            world.look(at);
            check_keys(&world.computers[at], &keys, case);
            let Computer { kept, files, .. } = &world.computers[at];
            for (place_of, (own, _)) in (0..SONGS).zip(files) {
                let is_liked = kept.favourites.contains(&place(place_of));
                assert_eq!(is_liked, liked.contains(own), "case {case}");
            }
            let own = |sung: &SungSong| {
                let here = (0..SONGS).find(|one| place(*one) == sung.path).unwrap();
                (sung.at, files[usize::from(here)].0)
            };
            let shown: BTreeSet<_> = kept.history.iter().map(own).collect();
            assert_eq!(shown, entries, "case {case}");
            assert!(world.folder.values().all(|(shared, _)| {
                shared.history.values().all(|entry| entry.edits.is_empty())
            }));
        }
    }
}

/// Somebody marks songs and takes that away while new songs come and files get other names, as often as they like, also before a
/// look and in the middle of a scan. What they saw at that moment counts. Only after a favourite was taken away between two
/// looks, files that had other names by then do not get others again: its mark may still be at a name that it comes back to. In half of the cases, the computers begin to share
/// before they have any song.
#[test]
fn favourites_go_with_their_songs_whenever_files_swap_their_names() {
    for case in 0..1200 {
        let mut random = Rng::with_seed(case);
        let mut world = World::of_case(case);
        let mut liked = BTreeSet::new();
        let mut steps = Vec::new();
        if random.bool() {
            let computers = world.computers.iter_mut();
            computers.for_each(|computer| computer.files = [NONE; SONGS as usize]);
        }
        (0..3).for_each(|at| world.look(at));
        for _ in 0..random.usize(1..8) {
            let at = random.usize(0..3);
            world.look(at);
            let (mut is_moved, mut is_taken) = (false, false);
            for now in 0..random.usize(1..10) {
                let song = random.u8(0..SONGS);
                let other = (song + random.u8(1..SONGS)) % SONGS;
                let step = match random.u8(0..10) {
                    0..4 => {
                        world.computers[at].end_scan();
                        let Computer { kept, files, .. } = &world.computers[at];
                        let file = files[usize::from(song)];
                        if file == NONE {
                            Look(at)
                        } else if kept.favourites.contains(&place(song)) {
                            liked.remove(&file.0);
                            Unlike(at, song)
                        } else {
                            liked.insert(file.0);
                            Like(at, song)
                        }
                    }
                    4 | 5 if !is_taken => Swap(at, song, other),
                    6 if !is_taken => Half(at, song, other),
                    // A song that this computer does not have comes to a free place.
                    7 | 8 => {
                        world.computers[at].end_scan();
                        let files = &world.computers[at].files;
                        let new = random.u8(0..2 * SONGS);
                        let is_free = files[usize::from(song)] == NONE;
                        if is_free && files.iter().all(|(own, _)| *own != new) {
                            world.computers[at].put_file(song, (new, 0));
                        }
                        Rest(at)
                    }
                    _ => Look(at),
                };
                is_moved |= matches!(step, Swap(..) | Half(..));
                is_taken |= is_moved && matches!(step, Unlike(..));
                if matches!(step, Look(_)) && world.computers[at].unread.is_empty() {
                    (is_moved, is_taken) = (false, false);
                }
                steps.push(step);
                world.go(step, now);
            }
            world.go(Rest(at), 0);
            world.look(at);
        }
        for at in [0, 1, 2] {
            world.look(at);
            let Computer { kept, files, .. } = &world.computers[at];
            for (one, file) in (0..SONGS).zip(files).filter(|(_, file)| **file != NONE) {
                let is_liked = kept.favourites.contains(&place(one));
                assert_eq!(is_liked, liked.contains(&file.0), "case {case} {steps:?}");
            }
        }
    }
}

/// Everybody looks before and after each step, so it is always known what is an edit and what a move. Then nothing that belongs
/// to one song is ever at another one.
#[test]
fn nothing_goes_to_another_song_when_files_are_edited_and_then_swapped() {
    for case in 0..200 {
        let mut random = Rng::with_seed(case);
        let mut world = World::of_case(case);
        (0..3).for_each(|at| world.look(at));
        let (mut keys, mut entries) = (BTreeMap::new(), BTreeMap::new());
        let mut steps = Vec::new();
        for now in 1..random.usize(5..60) {
            let (at, song) = (random.usize(0..3), random.u8(0..SONGS));
            let (own, _) = world.computers[at].files[usize::from(song)];
            let other = (song + random.u8(1..SONGS)) % SONGS;
            let step = match random.u8(0..10) {
                0 => {
                    keys.insert(now as i8, own);
                    Tune(at, song)
                }
                1 | 2 => {
                    entries.insert(now as i64, own);
                    Sing(at, song)
                }
                3 | 4 => {
                    let version = (own, random.u8(0..4));
                    world.computers[at].put_file(song, version);
                    Rest(at)
                }
                5 => Swap(at, song, other),
                6 => Half(at, song, other),
                // A song that nobody knew goes in front, and the one that was there gets the name of the next.
                7 => {
                    let computer = &mut world.computers[at];
                    computer.put_file(other, computer.files[usize::from(song)]);
                    computer.put_file(song, (SONGS + now as u8, 0));
                    Rest(at)
                }
                8 => Hide(at, song, other),
                _ => Look(at),
            };
            steps.push(step);
            world.go(step, now);
            // A backup, or the end of the sharing, goes by what the scan found.
            world.go(Save(at), now);
            let backup = world.backup.as_ref().unwrap();
            for sung in &backup.history {
                assert_eq!(
                    song_of(&sung.path),
                    entries[&sung.at],
                    "case {case} {steps:?}"
                );
            }
            for (path, tuned) in &backup.song_settings {
                let own = keys[&tuned.settings.key];
                assert_eq!(song_of(path), own, "case {case} {steps:?}");
            }
            // Nobody remembers after that what was edited, or which song is in a file that cannot be read. So the scan is at its
            // end.
            let Computer { hidden, unread, .. } = &world.computers[at];
            if hidden.is_empty() && unread.is_empty() && random.u8(0..4) == 0 {
                steps.push(Stop(at));
                world.go(Stop(at), now);
            }
            world.look(at);
            world.go(Rest(at), now);
            world.look(at);
            for Computer { kept, files, .. } in &world.computers {
                let song_at = |path: &PathBuf| {
                    let here = (0..SONGS).find(|one| place(*one) == *path);
                    here.map(|one| files[usize::from(one)].0)
                };
                for sung in &kept.history {
                    let own = song_at(&sung.path);
                    assert!(
                        own.is_none_or(|own| own == entries[&sung.at]),
                        "case {case} {steps:?}"
                    );
                }
                for (path, tuned) in &kept.song_settings {
                    let own = song_at(path);
                    assert!(
                        own.is_none_or(|own| own == keys[&tuned.settings.key]),
                        "case {case} {steps:?}"
                    );
                }
            }
        }
    }
}

/// Moon was edited on a drive that went away before the look. Its last scan may not have come to its end.
#[test]
fn an_edit_out_of_reach_counts_when_it_is_back() {
    let (mut member, mut random) = (super::Computer::new(1).member, Random::new([1; 32]));
    let mut look = |number, is_away: bool, kept: Kept| {
        let files = Files {
            digests: [(place(0), version(0, number))].into(),
            here: [place(0)].into(),
            away: is_away.then(|| place(0)).into_iter().collect(),
            last_look: [(place(0), version(0, 0))].into(),
            ..Files::default()
        };
        let kept = member.come_together(kept, &files, SyncFound::default(), &mut random);
        let shared = member.shared.clone().unwrap();
        (kept.kept, shared.settings.contains_key(&version(0, 1)))
    };
    let kept = Kept {
        song_settings: [(place(0), tuned(4, Origin::Chosen))].into(),
        ..Kept::default()
    };
    let (kept, _) = look(0, false, kept);
    let before = Origin::SharedFor(version(0, 0));
    assert_eq!(kept.song_settings[&place(0)], tuned(4, before.clone()));
    let (kept, is_shared) = look(1, true, kept);
    assert!(!is_shared);
    assert_eq!(kept.song_settings[&place(0)], tuned(4, before));
    let (kept, is_shared) = look(1, false, kept);
    assert!(is_shared);
    let after = Origin::SharedFor(version(0, 1));
    assert_eq!(kept.song_settings[&place(0)], tuned(4, after));
}

/// Files of one song, and a history of it.
fn here(number: u8, history: Vec<SungSong>) -> (Kept, Files) {
    let files = Files {
        digests: [(place(0), version(0, number))].into(),
        here: [place(0)].into(),
        ..Files::default()
    };
    let kept = Kept {
        history,
        ..Kept::default()
    };
    (kept, files)
}

/// So many made-up songs, or edits of one.
fn many(count: u32) -> impl Iterator<Item = (Digest, u32)> {
    (0..count).map(|number| (Digest::of_bytes(&number.to_le_bytes()), number))
}

fn old_entry(edits: BTreeMap<Digest, u32>) -> Entry {
    Entry {
        is_old: true,
        edits,
        ..Entry::default()
    }
}

#[test]
fn many_entries_of_a_song_with_many_edits_take_a_time_that_nobody_notices() {
    const MANY: u32 = 20_000;
    let song = version(0, 0);
    let mut shared = Shared::default();
    let entries = (1..MANY).map(|at| ((song.clone(), at.into()), old_entry(BTreeMap::new())));
    shared.history = entries.collect();
    let first = old_entry(many(MANY).collect());
    shared.history.insert((song, 0), first);
    let (kept, files) = here(1, Vec::new());
    let begin = std::time::Instant::now();
    let kept = shared.put_into(kept, &files);
    let took = begin.elapsed();
    assert_eq!(kept.history.len(), MANY as usize);
    // It takes minutes when each entry goes through all edits.
    assert!(took < std::time::Duration::from_secs(10), "{took:?}");
}

#[test]
fn an_entry_goes_to_the_song_itself_then_to_the_last_edit_that_is_here() {
    let edits = [(version(0, 1), 1), (version(0, 2), 3), (version(0, 3), 2)];
    let mut shared = Shared::default();
    let moment = (version(0, 0), 5);
    shared.history.insert(moment, old_entry(edits.into()));
    let shown = |here: &[u8]| {
        let paths = || here.iter().map(|number| place(*number));
        let digests = paths().zip(here.iter().map(|number| version(0, *number)));
        let files = Files {
            digests: digests.collect(),
            here: paths().collect(),
            ..Files::default()
        };
        let kept = shared.put_into(Kept::default(), &files);
        kept.history[0].path.clone()
    };
    assert_eq!(shown(&[0, 1, 2, 3]), place(0));
    assert_eq!(shown(&[1, 2, 3]), place(2));
    assert_eq!(shown(&[1, 3]), place(3));
    assert_eq!(shown(&[1]), place(1));
    assert_eq!(shown(&[4]), version(0, 2).waiting_path());
}

#[test]
fn entries_at_two_copies_of_a_song_stay_where_they_are() {
    let paths = [place(0), place(1)];
    let files = Files {
        digests: paths.clone().map(|path| (path, version(0, 0))).into(),
        here: paths.clone().into(),
        ..Files::default()
    };
    let history = (1..).zip(&paths).map(|(at, path)| SungSong {
        path: path.clone(),
        ..sung(at * ROOM, 0, at, "Ann")
    });
    let kept = Kept {
        history: history.collect(),
        ..Kept::default()
    };
    let (mut member, mut random) = (super::Computer::new(1).member, Random::new([1; 32]));
    let together = member.come_together(kept, &files, SyncFound::default(), &mut random);
    let shown = together.kept.history.into_iter().map(|sung| sung.path);
    assert!(shown.eq(paths));
}

/// Another computer says that very many songs became the one that is here, and then somebody edits that.
#[test]
fn edits_never_fill_the_room_for_what_happens_here() {
    const COUNT: u32 = 1000;
    for (cleared, is_noted) in [(100, true), (260_000, false)] {
        let mut shared = Shared {
            cleared: (0..cleared).collect(),
            ..Shared::default()
        };
        let edits: BTreeMap<_, _> = [(version(0, 1), 1)].into();
        let entries = many(COUNT).map(|(song, at)| ((song, at.into()), old_entry(edits.clone())));
        shared.history = entries.collect();
        let history = many(COUNT).map(|(song, at)| SungSong {
            path: place(0),
            song: Some(song),
            ..sung(at.into(), 0, at.into(), "Ann")
        });
        let (kept, files) = here(2, history.collect());
        shared.take_edits(&kept, &files);
        let edits = shared.history.values().map(|entry| entry.edits.len());
        let expected = if is_noted { 2 } else { 1 };
        assert!(
            edits.into_iter().all(|edits| edits == expected),
            "{cleared}"
        );
        assert!(shared.to_bytes(Vec::new()).is_ok());
    }
}

#[test]
fn the_highest_number_that_somebody_made_up_is_no_harm() {
    let mut shared = Shared::default();
    let edits = [(version(0, 1), u32::MAX)];
    let moment = (version(0, 0), 5);
    shared
        .history
        .insert(moment.clone(), old_entry(edits.into()));
    let entry = SungSong {
        path: place(0),
        song: Some(moment.0.clone()),
        ..sung(1, 0, 5, "Ann")
    };
    let (kept, files) = here(2, vec![entry]);
    assert!(shared.note_edits(&kept, &files));
    assert_eq!(shared.history[&moment].edits[&version(0, 2)], u32::MAX);
    assert!(!shared.note_edits(&kept, &files));
}

/// A made-up file has very many songs that became a real one, and more hints beside them. Then somebody edits that song.
#[test]
fn hints_never_keep_what_else_is_new_from_the_others() {
    for (songs, more, is_taken) in [(70_000, 100_000, false), (30_000, 30_000, true)] {
        let edits: BTreeMap<_, _> = [(version(0, 1), 1)].into();
        let entries = many(songs).map(|(song, at)| ((song, at.into()), old_entry(edits.clone())));
        let mut made_up = Shared {
            history: entries.collect(),
            ..Shared::default()
        };
        let hints = many(songs + more).skip(songs as usize);
        let moment = (version(1, 0), 0);
        made_up
            .history
            .insert(moment.clone(), old_entry(hints.collect()));
        let [mut one, mut two] = [Shared::default(), Shared::default()];
        assert!(one.take_in(&made_up) && two.take_in(&made_up));
        assert_eq!(one.history.len(), made_up.history.len());
        assert_eq!(one.history[&moment].edits.is_empty(), !is_taken);

        let history = many(songs).map(|(song, at)| SungSong {
            path: place(0),
            song: Some(song),
            ..sung(at.into(), 0, at.into(), "Ann")
        });
        let (kept, files) = here(2, history.collect());
        one.take_edits(&kept, &files);
        let write = Write {
            number: 1,
            computer: 1,
            mark: 1,
        };
        one.seen.insert(write);
        one.favourites.insert(version(0, 2), [write].into());
        assert!(two.take_in(&one), "{songs}");
        assert_eq!(two.favourites, one.favourites);
    }
}

/// A made-up file has very many marks for one song, and then somebody edits that here.
#[test]
fn an_edited_favourite_brings_only_a_few_writes_along() {
    let writes = (0..100_000).map(|mark| Write {
        number: 1,
        computer: 0xa1,
        mark,
    });
    let writes: BTreeSet<_> = writes.collect();
    let mut shared = Shared {
        seen: writes.clone(),
        favourites: [(version(0, 0), writes)].into(),
        ..Shared::default()
    };
    let (mut kept, mut files) = here(1, Vec::new());
    kept.favourites.insert(place(0));
    files.marked.insert(place(0), version(0, 0));
    files.last_look.insert(place(0), version(0, 0));
    shared.note(&kept, &files, 0xa2, false, &mut Random::new([1; 32]));
    assert_eq!(shared.favourites[&version(0, 1)].len(), 50);
    assert_eq!(shared.seen.len(), 100_050);
}
