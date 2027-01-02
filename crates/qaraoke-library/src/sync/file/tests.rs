//! Files of other computers, also ones that are damaged or made up.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use fastrand::Rng;
use serde_json::{Value, json};

use super::*;
use crate::sync::shared::short as short_number;

/// How long random files are made in one test.
const TIME: Duration = Duration::from_secs(1);

fn pack(text: &[u8]) -> Vec<u8> {
    let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(text).unwrap();
    packed.finish().unwrap()
}

fn unpack(bytes: &[u8]) -> Vec<u8> {
    let mut text = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut text).unwrap();
    text
}

/// What a computer has that did a bit of everything.
fn full() -> Shared {
    let song = |number: u8| Digest::of_bytes(&[number]);
    let one = write((1, 7, 100));
    let two = write((2, 8, 200));
    let tuned = SongSettings {
        key: -3,
        encoding: Some("windows-874".into()),
        ..SongSettings::default()
    };
    let entry = |is_old, writes: &[Write], singers: &[(NameId, Option<u8>)]| Entry {
        is_old,
        writes: writes.iter().copied().collect(),
        seconds: 200,
        singers: singers.iter().copied().collect(),
        edits: [(song(7), 2), (song(8), 1)].into(),
    };
    let ann = Name {
        text: "แอน".into(),
        at: 500,
    };
    let bo = Name {
        text: "Bo".into(),
        at: 0,
    };
    Shared {
        seen: [one, two].into(),
        favourites: [(song(1), [one].into()), (song(2), [one, two].into())].into(),
        settings: [
            (song(1), (two, tuned.clone())),
            (song(3), (write((0, 9, 1)), tuned)),
        ]
        .into(),
        history: [
            (
                (song(1), 500),
                entry(false, &[two], &[(11, Some(90)), (12, None)]),
            ),
            ((song(4), 100), entry(true, &[], &[])),
        ]
        .into(),
        cleared: [short_number(&(song(9), 50))].into(),
        names: [(11, ann), (12, bo)].into(),
        gone_names: [13].into(),
    }
}

#[test]
fn a_file_comes_back_as_it_was_and_begins_with_words_for_people() {
    let full = full();
    let bytes = full.to_bytes(vec!["ชื่อคน".into()]).unwrap();
    assert_eq!(Shared::from_bytes(&bytes), Ok(full.clone()));
    assert!(unpack(&bytes).starts_with(r#"{"about":["ชื่อคน"],"format":1,"#.as_bytes()));
    // The same state is the same file, so that nobody writes one without a reason.
    assert_eq!(full.to_bytes(vec!["ชื่อคน".into()]).unwrap(), bytes);
    let nothing = Shared::default();
    let bytes = nothing.to_bytes(Vec::new()).unwrap();
    assert_eq!(Shared::from_bytes(&bytes), Ok(nothing));
}

/// The file with one of its parts replaced.
fn with(part: &str, value: Value) -> Result<Shared, SyncTrouble> {
    let mut file: Value =
        serde_json::from_slice(&unpack(&full().to_bytes(vec![]).unwrap())).unwrap();
    file[part] = value;
    Shared::from_bytes(&pack(&serde_json::to_vec(&file).unwrap()))
}

#[test]
fn a_file_with_one_wrong_thing_is_not_used_at_all() {
    let settings = json!({"key": 0, "speed": 100, "has_guide_melody": true, "guide_channel": null,
        "lyric_offset_ms": 0, "encoding": null});
    let mut long = settings.clone();
    long["encoding"] = "x".repeat(LONGEST_TEXT + 1).into();
    let entry = |song: usize, at: i64, old: bool, writes: Value, singers: Value| json!([{"song": song, "at": at, "old": old, "writes": writes, "seconds": 1, "singers": singers}]);
    let edited = |edits: Value| {
        let mut entry = entry(0, 1, true, json!([]), json!([]));
        entry[0]["edits"] = edits;
        entry
    };
    let wrong = [
        ("writes", json!([[1, 7, 100], [3, 8, 200]])),
        ("writes", json!([[1, 7, 100]])),
        ("writes", json!([[3, 7, 100], [3, 7, 100], [3, 7, 100]])),
        ("writes", json!([[u64::MAX, 7, 100], [2, 8, 200]])),
        ("songs", json!(["no song"])),
        ("songs", json!([])),
        ("favourites", json!([[0, []]])),
        ("favourites", json!([[0, [2]]])),
        ("favourites", json!([[6, [0]]])),
        ("settings", json!([[0, [1, 7, 101], settings]])),
        ("settings", json!([[0, [1, 7, 100], long]])),
        ("settings", json!([[6, [1, 7, 100], settings]])),
        ("names", json!([[11, "a", 0]])),
        ("names", json!([[11, "a", -1], [12, "b", 0]])),
        ("names", json!([[11, "a", LAST_TIME + 1], [12, "b", 0]])),
        ("names", json!([[11, "\u{200b}", -1], [12, "b", 0]])),
        ("history", entry(6, 1, true, json!([]), json!([]))),
        ("history", entry(0, -1, true, json!([]), json!([]))),
        ("history", entry(0, 1, false, json!([]), json!([]))),
        ("history", entry(0, 1, false, json!([2]), json!([]))),
        ("history", entry(0, 1, true, json!([]), json!([[2, null]]))),
        ("history", entry(0, 1, true, json!([]), json!([[0, 0]]))),
        ("history", entry(0, 1, true, json!([]), json!([[0, 101]]))),
        ("history", edited(json!([[6, 1]]))),
        ("history", edited(json!([[0, -1]]))),
        ("cleared", json!("x")),
        ("format", json!("1")),
    ];
    for (part, value) in wrong {
        let told = format!("{part}: {value}");
        assert_eq!(with(part, value), Err(SyncTrouble::Broken), "{told:.200}");
    }
    let fine = [
        (
            "history",
            entry(0, LAST_TIME, true, json!([]), json!([[0, 100], [1, 1]])),
        ),
        (
            "names",
            json!([[11, "a".repeat(100), LAST_TIME], [12, "b", 0]]),
        ),
        ("settings", json!([[0, [1, 7, 100], settings]])),
        ("history", edited(json!([[0, u32::MAX]]))),
    ];
    for (part, value) in fine {
        assert!(with(part, value).is_ok(), "{part}");
    }
}

/// A build from before names were tidied could write one.
#[test]
fn a_name_in_which_nobody_sees_anything_is_left_out_of_a_file() {
    for hidden in ["  ", "\u{200b}\u{202e}"] {
        let read = with("names", json!([[11, hidden, 5], [12, "b", 0]])).unwrap();
        let mut expected = full();
        expected.names.remove(&11);
        expected.names.get_mut(&12).unwrap().text = "b".into();
        let moment = (Digest::of_bytes(&[1]), 500);
        let entry = expected.history.get_mut(&moment).unwrap();
        // Bo sang it too, and stays.
        entry.singers = [(12, None)].into();
        assert_eq!(read, expected, "{hidden:?}");
    }
}

#[test]
fn a_name_from_a_file_is_tidied_like_one_that_is_typed() {
    let hidden = "\u{200b}".repeat(100);
    for (text, tidy) in [
        ("Ann\nLee\u{2028}May\r\n".to_owned(), "Ann Lee May"),
        ("\u{202e}A\u{7}nn\u{2069}".to_owned(), "Ann"),
        (hidden + "Ann", "Ann"),
        (format!("{} bc", "a".repeat(99)), &"a".repeat(99)),
        (
            format!("{}bc", "a".repeat(99)),
            &format!("{}b", "a".repeat(99)),
        ),
    ] {
        let read = with("names", json!([[11, text, 5], [12, "b", 0]])).unwrap();
        assert_eq!(read.names[&11].text, tidy, "{text:?}");
        // What is written of it comes back the same.
        let bytes = read.to_bytes(vec![]).unwrap();
        assert_eq!(Shared::from_bytes(&bytes), Ok(read));
    }
}

#[test]
fn a_newer_file_and_one_that_is_too_large_say_so() {
    assert_eq!(with("format", json!(2)), Err(SyncTrouble::Newer));
    // Another shape is no damage then.
    let newer = pack(br#"{"format": 9, "songs": 1}"#);
    assert_eq!(Shared::from_bytes(&newer), Err(SyncTrouble::Newer));

    // A small file that asks for a lot of memory.
    let mut text = vec![b' '; LONGEST as usize];
    let packed = pack(&text);
    assert!(packed.len() < 200_000);
    assert_eq!(Shared::from_bytes(&packed), Err(SyncTrouble::Broken));
    text.push(b' ');
    assert_eq!(Shared::from_bytes(&pack(&text)), Err(SyncTrouble::TooLarge));

    let numbers = |count: usize| Value::from((0..count).collect::<Vec<_>>());
    // Two entries and two names are there too, and each may be taken away one day.
    for part in ["cleared", "gone_names"] {
        assert!(with(part, numbers(MOST - 2)).is_ok());
        assert_eq!(with(part, numbers(MOST - 1)), Err(SyncTrouble::TooLarge));
    }
    // All entries together may have so many edits.
    let edits = |count: usize| {
        let mut entry =
            json!({"song": 0, "at": 1, "old": true, "writes": [], "seconds": 1, "singers": []});
        entry["edits"] = vec![json!([0, 1]); count].into();
        entry
    };
    let fits = json!([edits(MOST / 2), edits(MOST / 2)]);
    assert!(with("history", fits).is_ok());
    let too_many = json!([edits(MOST / 2), edits(MOST / 2 + 1)]);
    assert_eq!(with("history", too_many), Err(SyncTrouble::TooLarge));
    let mut full = with("cleared", numbers(MOST - 2)).unwrap();
    full.gone_names = (100..100 + MOST as u64 - 2).collect();
    full.clear_history();
    full.forget_name("แอน");
    full.forget_name("Bo");
    assert!(full.to_bytes(vec![]).is_ok());
}

#[test]
fn more_than_the_others_would_read_is_not_written() {
    let mut full = full();
    full.cleared = (0..=MOST as u64).collect();
    assert_eq!(full.to_bytes(vec![]), Err(SyncTrouble::TooLarge));
}

#[test]
fn a_file_is_as_full_as_its_longest_list_and_its_bytes() {
    let mut full = full();
    let bytes = unpack(&full.to_bytes(vec![]).unwrap()).len();
    assert_eq!(full.size()[1], bytes as f64 / LONGEST as f64);
    full.cleared = (0..MOST as u64 / 2 - 2).collect();
    assert_eq!(full.size()[0], 0.5);
}

#[test]
fn one_file_takes_only_a_part_of_the_room_that_is_left() {
    let fits = |before, after| {
        let both = [[(before, after), (0., 0.)], [(0., 0.), (before, after)]];
        let both = both.map(|[list, bytes]| is_room_for([list.0, bytes.0], [list.1, bytes.1]));
        assert_eq!(both[0], both[1]);
        both[0]
    };
    assert!(fits(0., 0.62) && !fits(0., 0.63));
    assert!(fits(0.5, 0.74) && !fits(0.5, 0.76));
    // Some is always left for this computer.
    assert!(!fits(0.84, 0.85));
    // What takes no more room always comes in.
    assert!(fits(0.9, 0.9) && fits(0.9, 0.5));
}

#[test]
fn a_damaged_file_is_refused_or_as_it_was() {
    let full = full();
    let bytes = full.to_bytes(vec![]).unwrap();
    for length in 0..bytes.len() {
        assert_eq!(
            Shared::from_bytes(&bytes[..length]),
            Err(SyncTrouble::Broken)
        );
    }
    let begin = Instant::now();
    // Each case depends on its number only, so that it can be repeated.
    for case in 0.. {
        let mut random = Rng::with_seed(case);
        let mut damaged = bytes.clone();
        for _ in 0..random.usize(1..4) {
            let place = random.usize(0..damaged.len());
            damaged[place] = random.u8(..);
        }
        let read = Shared::from_bytes(&damaged);
        // The head of the packing says when and where it was made, which nobody reads.
        assert!(read.is_err() || read.as_ref() == Ok(&full), "case {case}");
        if begin.elapsed() > TIME {
            break;
        }
    }
}

/// Somebody can make a file whose checksum is right.
#[test]
fn a_made_up_file_never_ends_in_a_panic() {
    let full = full();
    let text = unpack(&full.to_bytes(vec![]).unwrap());
    let begin = Instant::now();
    let mut read = 0;
    for case in 0.. {
        let mut random = Rng::with_seed(case);
        let mut made_up = text.clone();
        for _ in 0..random.usize(1..4) {
            let place = random.usize(0..made_up.len());
            let signs = b"0123456789[]{},:\"-truefalsn";
            made_up[place] = signs[random.usize(0..signs.len())];
        }
        if let Ok(other) = Shared::from_bytes(&pack(&made_up)) {
            read += 1;
            let mut here = full.clone();
            here.join(other);
            assert!(here.to_bytes(vec![]).is_ok(), "case {case}");
        }
        if begin.elapsed() > TIME {
            break;
        }
    }
    assert!(read > 0);
}

/// A year in a bar with 100 songs a day, of 3,000 that it has. Two people with a name sing each of them.
fn a_year_in_a_bar(is_old: bool) -> Shared {
    let songs: Vec<_> = (0..3_000_u32)
        .map(|song| Digest::of_bytes(&song.to_le_bytes()))
        .collect();
    let writes: Vec<_> = (1..=2 * 365)
        .map(|number| write((number, 3_123_456_789, 2_654_435_761)))
        .collect();
    let name = |id: u64| {
        let text = format!("Name {id}");
        (
            u64::MAX - id,
            Name {
                text,
                at: 1_800_000_000,
            },
        )
    };
    let names: BTreeMap<_, _> = (0..50).map(name).collect();
    let ids: Vec<_> = names.keys().copied().collect();
    let entry = |sung: usize| {
        let (day, at) = (sung / 100, 1_800_000_000 + sung as i64 * 860);
        let singers = [sung % 50, (sung + 1) % 50].map(|who| (ids[who], Some(85)));
        let entry = Entry {
            is_old,
            writes: (!is_old).then_some(writes[2 * day]).into_iter().collect(),
            seconds: 200,
            singers: singers.into(),
            edits: BTreeMap::new(),
        };
        ((songs[sung * 31 % songs.len()].clone(), at), entry)
    };
    Shared {
        history: (0..36_500).map(entry).collect(),
        seen: writes.iter().copied().collect(),
        names,
        ..Shared::default()
    }
}

/// These numbers are in docs/formats.md.
#[test]
fn a_bar_fills_a_file_in_more_than_five_years_and_clearing_makes_room() {
    let mut bar = a_year_in_a_bar(false);
    let [list, bytes] = bar.size();
    assert!(
        list < bytes && (5.0..6.0).contains(&(1.0 / bytes)),
        "{bytes}"
    );
    bar.clear_history();
    assert!(bar.size().iter().all(|full| *full < 0.01));

    // Entries from before the folder leave a number each, which counts like an entry but is much shorter.
    let mut before = a_year_in_a_bar(true);
    let [list, bytes] = before.size();
    before.clear_history();
    let [list_after, bytes_after] = before.size();
    assert_eq!(list_after, list);
    assert!(bytes_after < bytes / 4.0, "{bytes_after} of {bytes}");
}
