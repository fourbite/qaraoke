//! The same with songs that somebody edits, and with backups. Each of three songs has a file that is another one on each
//! computer until somebody copies it there.

use super::*;

const SONGS: u8 = 3;

/// The file of a song after so many edits.
fn version(song: u8, version: u8) -> Digest {
    static DIGESTS: LazyLock<Vec<Digest>> =
        LazyLock::new(|| (0..40).map(|one| Digest::of_bytes(&[7, one])).collect());
    DIGESTS[usize::from(song * 10 + version)].clone()
}

fn place(song: u8) -> PathBuf {
    format!("/{song}.kar").into()
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Sing(usize, u8),
    Tune(usize, u8),
    /// The file of a song is this one from now on.
    Edit(usize, u8, u8),
    Look(usize),
    Save(usize),
    /// Brings back the last backup, of whichever computer.
    BringBack(usize),
    Clear(usize),
}

use self::Step::{BringBack, Clear, Edit, Look, Save, Sing, Tune};

struct Computer {
    kept: Kept,
    member: Member,
    files: [u8; SONGS as usize],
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
        let songs = (0..SONGS).zip(self.files);
        let digests = songs.map(|(song, number)| (place(song), version(song, number)));
        Files {
            digests: digests.collect(),
            here: (0..SONGS).map(place).collect(),
            ..Files::default()
        }
    }

    /// As the store does it when a scan finds another file.
    fn edit(&mut self, song: u8, number: u8) {
        let before = self.files();
        for sung in &mut self.kept.history {
            if sung.path == place(song) {
                sung.song = before.sung(sung);
            }
        }
        self.files[usize::from(song)] = number;
    }
}

impl World {
    fn new() -> Self {
        let computer = |id: u32| Computer {
            kept: Kept::default(),
            member: super::Computer::new(id).member,
            files: [0; SONGS as usize],
            random: Random::new([id as u8; 32]),
            knows: BTreeSet::new(),
        };
        Self {
            computers: (1..4).map(computer).collect(),
            ..Self::default()
        }
    }

    fn go(&mut self, step: Step, now: usize) {
        let (Sing(at, _)
        | Tune(at, _)
        | Edit(at, ..)
        | Look(at)
        | Save(at)
        | BringBack(at)
        | Clear(at)) = step;
        let computer = &mut self.computers[at];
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
            Edit(_, song, number) => computer.edit(song, number),
            Look(_) => self.look(at),
            // The same as in `Backup::new`.
            Save(_) => {
                let files = computer.files();
                let mut kept = computer.kept.clone();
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
                    let kept = std::mem::take(&mut computer.kept);
                    computer.kept = kept.put_together(backup, &computer.files());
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
        let together = computer.member.come_together(kept, &files, found, random);
        computer.kept = together.kept;
        let file = (together.file.shared, computer.knows.clone());
        self.folder.insert(computer.member.id, file);
        // Another look without a change in between is the same as none.
        let (mut again, kept) = (computer.member.clone(), computer.kept.clone());
        let together = again.come_together(kept, &files, SyncFound::default(), random);
        assert_eq!(again, computer.member);
        assert_eq!(together.kept, computer.kept);
    }

    /// Everybody gets the same files and looks until nothing is new, and then all have the same.
    fn check(mut self, steps: &[Step]) {
        for computer in &mut self.computers {
            (0..SONGS).for_each(|song| computer.edit(song, 9));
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
            if steps.iter().any(|step| matches!(step, Clear(_))) {
                let first = first.history.iter();
                let first: BTreeSet<_> = first.map(|sung| (sung.at, sung.path.clone())).collect();
                assert_eq!(once, first, "{steps:?}");
            } else {
                // Each at its song, also for who got the file late.
                assert_eq!(once, self.sung, "{steps:?}");
            }
            for song in 0..SONGS {
                let tuned = |kept: &Kept| kept.song_settings.get(&place(song)).cloned();
                let tuned = [&computer.kept, first].map(tuned);
                assert_eq!(tuned[0], tuned[1], "{steps:?}");
                self.check_key(song, tuned[0].as_ref().map(|one| one.settings.key), steps);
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
    let mut world = World::new();
    for (now, step) in (1..).zip(steps) {
        world.go(*step, now);
    }
    world.check(steps);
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
                match random.u8(0..16) {
                    0..3 => Sing(at, song),
                    3..5 => Tune(at, song),
                    5..8 => Edit(random.usize(0..3), song, random.u8(0..4)),
                    8 => Save(at),
                    9 | 10 => BringBack(random.usize(0..3)),
                    11 if clears => Clear(at),
                    _ => Look(at),
                }
            })
            .collect();
        run(&steps);
    }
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
