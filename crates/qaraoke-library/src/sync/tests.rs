//! Three computers and a folder, without a window, a file or a clock.

mod edits;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::LazyLock,
};

use fastrand::Rng;

use super::{
    Member, SyncFound,
    local::{Random, SMALLEST_STEP, STEP, put_between},
    shared::{Entry, Name, Shared, Write, short},
};
use crate::{
    digest::Digest,
    kept::{Files, Kept, Origin, Tuned},
    night::{ROOM, SungSong},
    song::SongSettings,
};

/// Something that happens on one of the computers.
#[derive(Clone, Copy, Debug)]
enum Step {
    Like(usize, u8),
    Unlike(usize, u8),
    /// Somebody with this name sings a song at this time.
    Sing(usize, u8, i64, &'static str),
    Clear(usize),
    /// Deletes a name.
    Forget(usize, &'static str),
    /// Another key for a song.
    Tune(usize, u8, i8),
    /// Looks at the folder and writes its own file.
    Look(usize),
    /// The last computer begins as a copy of this one. Until then it is not there.
    Copy(usize),
}

use Step::*;

/// Something that somebody did, as the test knows it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Done {
    Liked(u8, usize),
    /// It goes by its song and second. From before, it is the same on every computer.
    Sung(u8, i64, Option<usize>),
    Named(String, usize),
    Tuned(u8, i8, usize),
}

impl Done {
    /// The same, done by somebody else when it was done after this.
    fn again(self, after: usize) -> Self {
        let again = |when| if when > after { when + 5000 } else { when };
        match self {
            Self::Liked(song, when) => Self::Liked(song, again(when)),
            Self::Named(name, when) => Self::Named(name, again(when)),
            Self::Tuned(song, key, when) => Self::Tuned(song, key, again(when)),
            Self::Sung(song, at, when) => Self::Sung(song, at, when.map(again)),
        }
    }

    fn without_step(self) -> Self {
        match self {
            Self::Sung(song, at, _) => Self::Sung(song, at, None),
            other => other,
        }
    }
}

#[derive(Clone)]
struct Computer {
    kept: Kept,
    member: Member,
    random: u8,
    /// The step of its last look.
    looked: usize,
    /// All that was done here, or came in.
    knows: BTreeSet<Done>,
}

#[derive(Default)]
struct World {
    computers: BTreeMap<usize, Computer>,
    /// The files by the id of their computer, each with what the computer knew.
    folder: BTreeMap<u32, (Shared, BTreeSet<Done>)>,
    /// What somebody took away who knew of it.
    taken: BTreeSet<Done>,
    steps: usize,
}

fn digest(song: u8) -> Digest {
    static DIGESTS: LazyLock<Vec<Digest>> =
        LazyLock::new(|| (0..5).map(|song| Digest::of_bytes(&[song])).collect());
    DIGESTS[usize::from(song)].clone()
}

fn path(song: u8) -> PathBuf {
    digest(song).waiting_path()
}

fn sung(id: i64, song: u8, at: i64, name: &str) -> SungSong {
    SungSong {
        id,
        path: path(song),
        singer: Some(name.to_owned()),
        at,
        seconds: 60,
        score: Some(80),
        song: None,
    }
}

impl Computer {
    fn new(id: u32) -> Self {
        Self {
            kept: Kept::default(),
            member: Member {
                folder: PathBuf::new(),
                id,
                notices: BTreeSet::new(),
                good: Vec::new(),
                shared: None,
            },
            random: id as u8,
            looked: 0,
            knows: BTreeSet::new(),
        }
    }

    /// Somebody takes something away. Without a folder, nobody else has to know.
    fn take_away(&mut self, take: impl FnOnce(&mut Shared)) {
        self.member.shared.as_mut().map(take);
    }

    fn sing(&mut self, song: u8, at: i64, name: &str) {
        let last = self.kept.history.last().map_or(0, |last| last.id);
        let id = (last / ROOM + 1) * ROOM;
        self.kept.history.push(sung(id, song, at, name));
        self.kept.singers.insert(name.to_owned(), at);
    }
}

impl World {
    fn new(before: impl Fn(usize, &mut Computer)) -> Self {
        let mut world = Self {
            // What is from before was done before that.
            steps: 10,
            ..Self::default()
        };
        for place in 0..3 {
            let mut computer = Computer::new(place as u32 + 1);
            before(place, &mut computer);
            world.computers.insert(place, computer);
        }
        world
    }

    /// Forgets everything of this kind that the computer knows.
    fn take(&mut self, place: usize, is_it: impl Fn(&Done) -> bool) {
        let knows = &self.computers[&place].knows;
        let taken: Vec<_> = knows.iter().filter(|done| is_it(done)).cloned().collect();
        let computer = self.computers.get_mut(&place).unwrap();
        if computer.member.shared.is_none() {
            // Nobody else hears of it. It is as if this computer never had it.
            computer.knows.retain(|done| !taken.contains(done));
        } else {
            self.taken.extend(taken);
        }
    }

    fn go(&mut self, step: Step) {
        self.steps += 1;
        let now = self.steps;
        if let Copy(from) = step {
            let mut copy = self.computers[&from].clone();
            copy.random += 100;
            // What nobody wrote down yet, each of the two brings along by itself, as computers that never met.
            let knows = copy.knows.into_iter();
            let knows = knows.filter(|done| {
                matches!(done, Done::Sung(_, _, None)) || !self.taken.contains(done)
            });
            copy.knows = knows.map(|done| done.again(copy.looked)).collect();
            self.computers.insert(2, copy);
            return;
        }
        let (Like(place, _) | Unlike(place, _) | Sing(place, ..) | Clear(place)) = step else {
            return self.go_on(step, now);
        };
        if !self.computers.contains_key(&place) {
            return;
        }
        match step {
            Unlike(_, song) => self.take(
                place,
                |done| matches!(done, Done::Liked(s, _) if *s == song),
            ),
            Clear(_) => self.take(place, |done| matches!(done, Done::Sung(..))),
            _ => {}
        }
        let computer = self.computers.get_mut(&place).unwrap();
        match step {
            Like(_, song) if computer.kept.favourites.insert(path(song)) => {
                computer.knows.insert(Done::Liked(song, now));
            }
            Unlike(_, song) if computer.kept.favourites.remove(&path(song)) => {
                computer.take_away(|shared| shared.take_favourite(&digest(song), None));
            }
            Sing(_, song, at, name) => {
                // A name that is known here is the same one, and goes with it.
                if !computer.kept.singers.contains_key(name) {
                    computer.knows.insert(Done::Named(name.to_owned(), now));
                }
                computer.sing(song, at, name);
                computer.knows.insert(Done::Sung(song, at, Some(now)));
            }
            Clear(_) => {
                computer.kept.history.clear();
                computer.take_away(Shared::clear_history);
            }
            _ => {}
        }
    }

    fn go_on(&mut self, step: Step, now: usize) {
        let (Forget(place, _) | Tune(place, ..) | Look(place)) = step else {
            unreachable!();
        };
        if !self.computers.contains_key(&place) {
            return;
        }
        match step {
            Forget(_, name) => {
                self.take(place, |done| matches!(done, Done::Named(n, _) if n == name));
                let computer = self.computers.get_mut(&place).unwrap();
                computer.kept.singers.remove(name);
                for sung in &mut computer.kept.history {
                    if sung.singer.take_if(|singer| singer == name).is_some() {
                        sung.score = None;
                    }
                }
                computer.take_away(|shared| shared.forget_name(name));
            }
            Tune(_, song, key) => {
                self.take(
                    place,
                    |done| matches!(done, Done::Tuned(s, ..) if *s == song),
                );
                let computer = self.computers.get_mut(&place).unwrap();
                let settings = SongSettings {
                    key,
                    ..SongSettings::default()
                };
                let origin = Origin::Chosen;
                let tuned = Tuned { settings, origin };
                computer.kept.song_settings.insert(path(song), tuned);
                computer.knows.insert(Done::Tuned(song, key, now));
            }
            _ => self.look(place, now),
        }
    }

    fn look(&mut self, place: usize, now: usize) {
        let computer = self.computers.get_mut(&place).unwrap();
        let seed = [computer.random, now as u8, (now >> 8) as u8];
        let mut random = Random::new(std::array::from_fn(|at| seed[at % 3]));
        let files = Files::default();
        computer.looked = now;
        if computer.member.shared.is_none() {
            let knows = std::mem::take(&mut computer.knows).into_iter();
            computer.knows = knows.map(Done::without_step).collect();
            for (other, _) in self.folder.values() {
                let is_cleared = |song: u8, at| other.cleared.contains(&short(&(digest(song), at)));
                let cleared = computer.knows.iter().filter_map(|done| match done {
                    Done::Sung(song, at, None) if is_cleared(*song, *at) => {
                        Some(Done::Sung(*song, *at, Some(now)))
                    }
                    _ => None,
                });
                let cleared: Vec<_> = cleared.collect();
                computer.knows.extend(cleared);
            }
        }
        let mut found = SyncFound::default();
        for (id, (other, knows)) in &self.folder {
            found.computers.push((*id, other.clone()));
            computer.knows.extend(knows.iter().cloned());
        }
        let kept = std::mem::take(&mut computer.kept);
        let together = (computer.member).come_together(kept, &files, found, &mut random);
        computer.kept = together.kept;
        assert!(together.file.troubles.is_empty());
        if let Some(left) = together.file.left {
            self.folder.remove(&left);
        }
        let file = (together.file.shared, computer.knows.clone());
        self.folder.insert(computer.member.id, file);
        // Another look without a change in between is the same as none.
        let (mut again, nothing) = (computer.member.clone(), SyncFound::default());
        let kept = computer.kept.clone();
        let together = again.come_together(kept, &files, nothing, &mut random);
        assert_eq!(again, computer.member);
        assert_eq!(together.kept, computer.kept);
    }

    /// Everybody looks until nothing is new, and then all have to have the same: everything that nobody took away.
    fn check(mut self, steps: &[Step]) {
        for _ in 0..2 {
            for place in 0..3 {
                self.go(Look(place));
            }
        }
        let all: BTreeSet<_> = self.computers.values().flat_map(|one| &one.knows).collect();
        let left: Vec<_> = all
            .into_iter()
            .filter(|done| !self.taken.contains(done))
            .collect();
        let liked = left.iter().filter_map(|done| match done {
            Done::Liked(song, _) => Some(path(*song)),
            _ => None,
        });
        let liked: BTreeSet<_> = liked.collect();
        let sung = left.iter().filter_map(|done| match done {
            Done::Sung(song, at, _) => Some((*at, path(*song))),
            _ => None,
        });
        let sung: BTreeSet<_> = sung.collect();
        let named = left.iter().filter_map(|done| match done {
            Done::Named(name, _) => Some(name.clone()),
            _ => None,
        });
        let named: BTreeSet<_> = named.collect();
        let first = &self.computers[&0].kept;
        for computer in self.computers.values() {
            let kept = &computer.kept;
            assert_eq!(kept.favourites, liked, "{steps:?}");
            let history = kept.history.iter().map(|sung| (sung.at, sung.path.clone()));
            assert_eq!(history.clone().collect::<BTreeSet<_>>(), sung, "{steps:?}");
            assert_eq!(history.count(), sung.len(), "{steps:?}");
            assert!(kept.history.is_sorted_by_key(|sung| sung.id), "{steps:?}");
            let singers: BTreeSet<_> = kept.singers.keys().cloned().collect();
            assert_eq!(singers, named, "{steps:?}");
            assert_eq!(who_sang(kept), who_sang(first), "{steps:?}");
            assert_eq!(kept.song_settings, first.song_settings, "{steps:?}");
        }
        for (song, tuned) in &first.song_settings {
            let settings = &tuned.settings;
            let mut chosen = left.iter();
            let is_left = chosen.any(|done| {
                matches!(done, Done::Tuned(s, key, _) if path(*s) == *song && *key == settings.key)
            });
            assert!(is_left, "{} {left:?} {steps:?}", settings.key);
        }
    }
}

type Sung = (i64, PathBuf, Option<String>, Option<u8>, u32);

fn who_sang(kept: &Kept) -> BTreeSet<Sung> {
    let history = kept.history.iter().cloned();
    let history = history.map(|sung| (sung.at, sung.path, sung.singer, sung.score, sung.seconds));
    history.collect()
}

/// Calls it with every order of the steps.
fn every_order(steps: &mut [Step], from: usize, check: &mut impl FnMut(&[Step])) {
    if from == steps.len() {
        return check(steps);
    }
    for other in from..steps.len() {
        steps.swap(from, other);
        every_order(steps, from + 1, check);
        steps.swap(from, other);
    }
}

fn in_every_order<const N: usize>(before: fn(usize, &mut Computer), mut steps: [Step; N]) {
    every_order(&mut steps, 0, &mut |steps| {
        let mut world = World::new(before);
        // A copy comes from somewhere. Until then there are two.
        if steps.iter().any(|step| matches!(step, Copy(_))) {
            world.computers.remove(&2);
        }
        steps.iter().for_each(|step| world.go(*step));
        world.check(steps);
    });
}

/// The same old entry on all of them, as after a backup, and one that only the first one has.
fn from_before(place: usize, computer: &mut Computer) {
    computer.sing(1, 100, "Ann");
    computer.knows.insert(Done::Sung(1, 100, None));
    computer.knows.insert(Done::Named("Ann".into(), 1 + place));
    if place == 0 {
        computer.sing(2, 200, "Ann");
        computer.knows.insert(Done::Sung(2, 200, None));
    }
    // Each has another score for it, and all have to end with the highest.
    computer.kept.history[0].score = Some(80 + place as u8);
    computer.kept.favourites.insert(path(1));
    computer.knows.insert(Done::Liked(1, 1 + place));
}

fn nothing(_: usize, _: &mut Computer) {}

#[test]
fn a_favourite_goes_only_where_somebody_took_it_away_who_saw_it() {
    in_every_order(
        nothing,
        [
            Like(0, 1),
            Like(1, 1),
            Unlike(1, 1),
            Like(2, 2),
            Look(0),
            Look(1),
            Look(2),
        ],
    );
    in_every_order(
        from_before,
        [
            Unlike(0, 1),
            Like(0, 1),
            Unlike(2, 1),
            Look(0),
            Look(1),
            Look(2),
            Look(0),
        ],
    );
}

#[test]
fn a_history_that_was_cleared_keeps_what_nobody_saw_there() {
    in_every_order(
        nothing,
        [
            Sing(0, 1, 10, "Ann"),
            Sing(1, 2, 20, "Bo"),
            Clear(0),
            Look(0),
            Look(1),
            Look(2),
            Look(0),
        ],
    );
    in_every_order(
        from_before,
        [
            Sing(1, 2, 300, "Bo"),
            Clear(1),
            Look(0),
            Look(1),
            Look(2),
            Look(1),
            Clear(0),
        ],
    );
}

#[test]
fn a_name_that_was_deleted_stays_away_until_somebody_types_it_again() {
    in_every_order(
        nothing,
        [
            Sing(0, 1, 10, "Ann"),
            Sing(1, 2, 20, "Ann"),
            Forget(1, "Ann"),
            Look(0),
            Look(1),
            Look(2),
            Look(1),
        ],
    );
    in_every_order(
        from_before,
        [
            Forget(0, "Ann"),
            Sing(0, 1, 10, "Ann"),
            Forget(2, "Ann"),
            Look(0),
            Look(1),
            Look(2),
            Look(0),
        ],
    );
}

#[test]
fn a_setting_that_was_changed_after_seeing_the_other_one_wins() {
    in_every_order(
        nothing,
        [
            Tune(0, 1, 1),
            Tune(1, 1, 2),
            Tune(2, 1, 3),
            Look(0),
            Look(1),
            Look(2),
            Look(0),
        ],
    );
}

#[test]
fn a_copied_computer_loses_nothing() {
    in_every_order(
        nothing,
        [
            Like(0, 1),
            Copy(0),
            Like(2, 2),
            Look(0),
            Look(2),
            Look(1),
            Sing(0, 3, 30, "Bo"),
        ],
    );
    in_every_order(
        from_before,
        [
            Copy(0),
            Unlike(2, 1),
            Clear(2),
            Look(0),
            Look(2),
            Look(1),
            Tune(0, 1, 4),
        ],
    );
}

/// Longer ones than every order would allow. Each case depends on its number only, so that it can be repeated.
#[test]
fn any_steps_end_the_same_everywhere() {
    const NAMES: [&str; 3] = ["Ann", "Bo", "แนน"];
    for case in 0..1500 {
        let mut random = Rng::with_seed(case);
        let is_copied = random.bool();
        let mut world = World::new(if random.bool() { from_before } else { nothing });
        let mut steps = Vec::new();
        for at in 0..random.usize(5..60) {
            let (place, song) = (random.usize(0..3), random.u8(1..4));
            let name = NAMES[random.usize(0..3)];
            steps.push(match random.u8(0..13) {
                0 | 1 => Like(place, song),
                2 => Unlike(place, song),
                3..=5 => Sing(place, song, 1000 + at as i64, name),
                6 if random.bool() => Clear(place),
                7 => Forget(place, name),
                8 => Tune(place, song, random.i8(-12..=12)),
                _ => Look(place),
            });
        }
        if is_copied {
            world.computers.remove(&2);
            steps.insert(random.usize(0..steps.len()), Copy(random.usize(0..2)));
        }
        steps.iter().for_each(|step| world.go(*step));
        world.check(&steps);
    }
}

#[test]
fn entries_fit_between_others_until_there_is_no_room() {
    let entry = |id, at| sung(id, 1, at, "Ann");
    let here = vec![
        entry(ROOM, 100),
        entry(2 * ROOM, 50),
        entry(2 * ROOM + 1, 300),
    ];
    let new = vec![
        entry(0, 10),
        entry(0, 60),
        entry(0, 200),
        entry(0, 400),
        entry(0, 500),
    ];
    let all = put_between(here, new);
    let all: Vec<_> = all.iter().map(|sung| (sung.id, sung.at)).collect();
    // Between the last two of before is no number left, so that one goes to the end.
    let expected = [
        (ROOM / 3, 10),
        (ROOM / 3 * 2, 60),
        (ROOM, 100),
        (2 * ROOM, 50),
        (2 * ROOM + 1, 300),
        (2 * ROOM + 1 + STEP, 200),
        (2 * ROOM + 1 + 2 * STEP, 400),
        (2 * ROOM + 1 + 3 * STEP, 500),
    ];
    assert_eq!(all, expected);
}

/// The song that is being saved has the next whole multiple of the room.
#[test]
fn entries_at_the_end_stay_below_the_next_song_until_its_room_is_used_up() {
    let ids = |last: i64, new: i64| -> Vec<i64> {
        let here = vec![sung(last, 1, 100, "Ann")];
        let new = (1..=new).map(|at| sung(0, 1, 100 + at, "Ann")).collect();
        let all = put_between(here, new);
        all.iter().skip(1).map(|sung| sung.id).collect()
    };
    assert_eq!(ids(ROOM, 2), [ROOM + STEP, ROOM + 2 * STEP]);
    // Very many, or the last ones that fit, lie closer together.
    let many = ids(ROOM, 100_000);
    assert!(many.is_sorted_by(|one, next| next - one >= SMALLEST_STEP));
    assert!(many[0] > ROOM && many[99_999] < 2 * ROOM);
    let end = 2 * ROOM;
    assert_eq!(
        ids(end - 3 * SMALLEST_STEP, 2),
        [end - 2 * SMALLEST_STEP, end - SMALLEST_STEP]
    );
    // One more does not fit.
    assert_eq!(
        ids(end - 3 * SMALLEST_STEP, 3),
        [end + STEP, end + 2 * STEP, end + 3 * STEP]
    );
}

/// As on a computer where nobody sings.
#[test]
fn entries_that_come_one_by_one_keep_their_order_and_leave_room() {
    let mut all = Vec::new();
    for at in 1..=3000 {
        all = put_between(all, vec![sung(0, 1, at * 10, "Ann")]);
    }
    let late = (1..3000).map(|at| sung(0, 1, at * 10 + 5, "Bo")).collect();
    let all = put_between(all, late);
    assert_eq!(all.len(), 5999);
    assert!(all.is_sorted_by(|one, next| one.at < next.at && one.id < next.id));
    assert!(all.iter().all(|sung| sung.id % ROOM != 0));
}

#[test]
fn an_entry_of_the_same_second_goes_after_the_one_that_is_here() {
    let here = vec![sung(ROOM, 1, 100, "Ann")];
    let all = put_between(here, vec![sung(0, 2, 100, "Bo")]);
    let songs: Vec<_> = all.into_iter().map(|sung| sung.path).collect();
    assert_eq!(songs, [path(1), path(2)]);
}

#[test]
fn of_two_texts_for_one_name_every_computer_takes_the_same() {
    let named = |text: &str| Shared {
        names: [(
            1,
            Name {
                text: text.into(),
                at: 5,
            },
        )]
        .into(),
        ..Shared::default()
    };
    for [ours, theirs] in [["Ann", "Bo"], ["Bo", "Ann"]] {
        let mut shared = named(ours);
        shared.join(named(theirs));
        assert_eq!(shared.names[&1].text, "Ann");
    }
}

fn tuned(key: i8, origin: Origin) -> Tuned {
    let settings = SongSettings {
        key,
        ..SongSettings::default()
    };
    Tuned { settings, origin }
}

#[test]
fn of_two_copies_the_settings_that_somebody_chose_go_first() {
    use Origin::{Chosen, FromBefore, SharedFor};
    let [before, song] = [1, 2].map(digest);
    let paths = ["/away/moon.kar", "/moon.kar"].map(PathBuf::from);
    let files = Files {
        digests: paths.clone().map(|path| (path, song.clone())).into(),
        ..Files::default()
    };
    let note = |settings: &[(i8, Origin)], shared: &mut Shared| {
        let settings = settings.iter().cloned();
        let settings = settings.map(|(key, origin)| tuned(key, origin));
        let kept = Kept {
            song_settings: paths.iter().cloned().zip(settings).collect(),
            ..Kept::default()
        };
        shared.note(&kept, &files, 1, false, &mut Random::new([1; 32]));
        let (write, settings) = &shared.settings[&song];
        (write.number, settings.key, shared.seen.len())
    };
    let none = Shared::default;
    let old = [(1, FromBefore), (5, Chosen)];
    assert_eq!(note(&old, &mut none()), (1, 5, 1));
    assert_eq!(note(&[(4, Chosen), (5, Chosen)], &mut none()), (1, 4, 1));
    // Alone they go along, and every later one wins.
    let mut shared = none();
    assert_eq!(note(&old[..1], &mut shared), (0, 1, 0));
    assert_eq!(note(&[(5, Chosen)], &mut shared), (1, 5, 1));
    assert_eq!(note(&old[..1], &mut shared), (1, 5, 1));
    // The same once more is no change.
    assert_eq!(note(&[(5, Chosen)], &mut shared), (1, 5, 1));

    // What moved along brings the write that it had, and no new one.
    let moved = [(3, SharedFor(before.clone()))];
    let known = |number| {
        let write = Write {
            number,
            computer: 7,
            mark: 7,
        };
        (write, tuned(3, Chosen).settings)
    };
    let mut shared = none();
    shared.settings.insert(before.clone(), known(4));
    assert_eq!(note(&moved, &mut shared), (4, 3, 0));
    // The same ones are not later.
    assert_eq!(shared.moved(&before, &song), None);
    shared.settings.insert(before, known(2));
    assert_eq!(note(&moved, &mut shared), (4, 3, 0));
}

/// A song on a drive that is away has no digest yet.
#[test]
fn a_song_that_nobody_looked_into_stays_here_and_is_not_shared() {
    let mut computer = Computer::new(1);
    let unknown = PathBuf::from("/away/moon.kar");
    computer.kept.favourites = [unknown.clone()].into();
    computer.kept.song_settings = [(unknown.clone(), tuned(3, Origin::Chosen))].into();
    computer.sing(1, 100, "Ann");
    computer.sing(2, 200, "Ann");
    computer.kept.history[0].path = unknown;
    let files = Files::default();
    let mut random = Random::new([1; 32]);
    let mut shared = Shared::default();
    shared.note(&computer.kept, &files, 1, true, &mut random);
    let counts = (shared.favourites.len(), shared.settings.len());
    assert_eq!((counts, shared.history.len()), ((0, 0), 1));
    let mut kept = shared.put_into(computer.kept.clone(), &files);
    let songs = kept.history.iter_mut().map(|sung| sung.song.take());
    assert_eq!(songs.collect::<Vec<_>>(), [None, Some(digest(2))]);
    assert_eq!(kept, computer.kept);
}

#[test]
fn a_name_that_is_only_in_the_history_is_not_shared() {
    let mut computer = Computer::new(1);
    computer.sing(1, 100, "Ann");
    computer.kept.singers.clear();
    let mut shared = Shared::default();
    let mut random = Random::new([1; 32]);
    shared.note(&computer.kept, &Files::default(), 1, true, &mut random);
    assert!(shared.names.is_empty());
    let entries: Vec<_> = shared.history.values().collect();
    assert!(entries.len() == 1 && entries[0].singers.is_empty());
}

/// Names that older versions let somebody type.
#[test]
fn no_name_on_a_computer_stops_it_from_sharing() {
    let hidden = "\u{200b}".repeat(100);
    let names = [&format!("{hidden}Ann"), "B\u{202e}o", "\u{2066}\u{3164}"];
    let mut world = World::new(|place, computer| {
        for (at, name) in (100..).zip(names).filter(|_| place == 0) {
            computer.sing(1, at, name);
        }
    });
    world.look(0, 11);
    let (file, _) = &world.folder[&1];
    let bytes = file.to_bytes(Vec::new()).unwrap();
    assert_eq!(Shared::from_bytes(&bytes).as_ref(), Ok(file));
    world.look(1, 12);
    world.look(2, 13);
    for place in [1, 2] {
        let kept = &world.computers[&place].kept;
        let singers = kept.history.iter().map(|sung| sung.singer.as_deref());
        // A name in which nobody sees anything is nobody's.
        assert_eq!(singers.collect::<Vec<_>>(), [Some("Ann"), Some("Bo"), None]);
        let known: BTreeMap<_, _> = kept.singers.clone().into_iter().collect();
        let expected = [("Ann".to_owned(), 100), ("Bo".to_owned(), 101)];
        assert_eq!(known, expected.into());
    }
    // Where they were typed, they stay as they are, each with its score.
    let kept = &world.computers[&0].kept;
    let singers = kept.history.iter().map(|sung| sung.singer.as_deref());
    assert_eq!(singers.collect::<Vec<_>>(), names.map(Some));
    assert!(kept.history.iter().all(|sung| sung.score == Some(80)));
    assert_eq!(kept.singers.len(), 3);
}

#[test]
fn of_two_ways_to_write_a_name_the_later_use_counts() {
    for (plain, hidden) in [(1000, 100), (100, 1000)] {
        let mut world = World::new(|place, computer| {
            if place == 0 {
                computer.sing(1, plain, "Mali");
                computer.sing(2, hidden, "Mali\u{202e}");
            }
        });
        world.look(0, 11);
        world.look(1, 12);
        for place in [0, 1] {
            let singers = &world.computers[&place].kept.singers;
            let expected = [("Mali".to_owned(), 1000)];
            assert_eq!(*singers, expected.into(), "{place} {plain}");
        }
    }
}

#[test]
fn an_entry_with_a_hidden_name_still_learns_how_long_it_was() {
    let mut computer = Computer::new(1);
    computer.sing(1, 100, "\u{2800}");
    let files = Files::default();
    let mut shared = Shared::default();
    let mut random = Random::new([1; 32]);
    shared.note(&computer.kept, &files, 1, true, &mut random);
    let mut entries = shared.history.values_mut();
    entries.next().unwrap().seconds = 200;
    let kept = shared.put_into(computer.kept, &files);
    let sung = &kept.history[0];
    let singer = sung.singer.as_deref();
    assert_eq!((singer, sung.seconds), (Some("\u{2800}"), 200));
}

/// Brings together what a look found in which these files were good.
fn look_found(member: &mut Member, good: &[u32]) {
    let found = SyncFound {
        computers: good.iter().map(|id| (*id, Shared::default())).collect(),
        ..SyncFound::default()
    };
    let mut random = Random::new([1; 32]);
    member.come_together(Kept::default(), &Files::default(), found, &mut random);
}

#[test]
fn the_files_that_were_good_first_stay_in_front() {
    let mut member = Member::new(
        PathBuf::new(),
        &SyncFound::default(),
        &mut Random::new([2; 32]),
    );
    let own = member.id;
    look_found(&mut member, &[7]);
    look_found(&mut member, &[7, 3]);
    assert_eq!(member.good, [7, own, 3]);
    // Neither one that is broken or away for once, nor a look at nothing, changes that.
    look_found(&mut member, &[3]);
    look_found(&mut member, &[]);
    assert_eq!(member.good, [7, own, 3]);

    // There are more than can be read. The ones from before stay, although their files are not there.
    let many: Vec<_> = (100..150).collect();
    look_found(&mut member, &many);
    let all: Vec<_> = [7, own, 3].into_iter().chain(100..147).collect();
    assert_eq!(member.good, all);
}
