use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    time::Duration,
};

use qaraoke_song::{Channel, Encoding, Message};

use super::*;
use crate::{
    reader::{Plugins, read_song},
    words,
};

/// A folder for one test, gone at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("qaraoke-demo-{name}-{}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(name: &str) -> (Song, crate::reader::Melody) {
    let folder = Folder::new(name);
    write(&folder.0).unwrap();
    read_song(
        &folder.0.join(FILE_NAME),
        None,
        &Plugins::default(),
        &Default::default(),
    )
    .unwrap()
}

#[test]
fn its_names_are_the_same_everywhere() {
    let (song, _) = read("names");
    assert_eq!(song.title, "Auld Lang Syne");
    assert_eq!(song.artist.as_deref(), Some("Robert Burns"));
    assert_eq!(song.encoding, Encoding::Utf8);
    assert_eq!(FILE_NAME, format!("{}.kar", song.title));
    for text in [words::TRY_DEMO.thai, words::TRY_DEMO.english] {
        assert!(text.contains(&song.title));
    }
}

#[test]
fn the_words_are_the_ones_of_burns() {
    let chorus = "\
For auld lang syne, my jo,
For auld lang syne,
We'll tak' a cup o' kindness yet,
For auld lang syne.";
    let verses = [
        "\
Should auld acquaintance be forgot,
And never brought to mind?
Should auld acquaintance be forgot,
And auld lang syne!",
        "\
We twa hae run about the braes,
And pou'd the gowans fine;
But we've wander'd mony a weary fit,
Sin' auld lang syne.",
        "\
And there's a hand, my trusty fiere!
And gie's a hand o' thine!
And we'll tak' a right gude-willie waught,
For auld lang syne.",
    ];
    let (song, _) = read("words");
    let lines: Vec<_> = song.lyrics.iter().map(|line| line.text()).collect();
    let all = verses.map(|verse| format!("{verse}\n{chorus}")).join("\n");
    assert_eq!(lines, all.lines().collect::<Vec<_>>());
}

#[test]
fn a_band_plays_and_the_guide_melody_follows_the_words() {
    let (song, melody) = read("band");
    let channel = |number| Channel::from_number(number).unwrap();
    let is_note = |message| matches!(message, Message::NoteOn { .. });
    let notes = song.music.events().iter().filter(|e| is_note(e.message));
    let playing: BTreeSet<_> = notes.clone().map(|e| e.channel.number()).collect();
    // Guitar, bass, strings, guide melody, bells and drums.
    assert_eq!(playing, BTreeSet::from([1, 2, 3, 4, 5, 10]));
    assert_eq!(melody.guess, Some(channel(4)));

    // Each syllable is sung together with a note of the guide melody.
    let guide = notes.filter(|e| e.channel == channel(4));
    let guide: BTreeSet<_> = guide.map(|e| e.time).collect();
    for line in &song.lyrics {
        for character in line.characters() {
            assert!(guide.contains(&character.start), "{}", line.text());
        }
    }
}

/// Nobody waits long for the first word, and the song is as long as a song is.
#[test]
fn the_words_come_soon() {
    let (song, _) = read("time");
    let first = song.lyrics[0].first_start();
    assert_eq!(first, Duration::from_secs(5));
    let length = song.music.duration().as_secs();
    assert!((120..180).contains(&length), "{length}");
}

#[test]
fn a_whole_file_is_left_alone_and_one_that_was_cut_off_is_made_again() {
    let folder = Folder::new("again");
    let path = folder.0.join(FILE_NAME);
    write(&folder.0).unwrap();
    let whole = fs::read(&path).unwrap();
    // Writing to it would fail now.
    let set_read_only = |is_read_only| {
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(is_read_only);
        fs::set_permissions(&path, permissions).unwrap();
    };
    set_read_only(true);
    let again = write(&folder.0);
    set_read_only(false);
    again.unwrap();

    fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    write(&folder.0).unwrap();
    assert_eq!(fs::read(&path).unwrap(), whole);
}

/// People save their own songs in the same folder.
#[test]
fn a_song_of_somebody_with_the_same_name_is_left_alone() {
    let folder = Folder::new("own");
    fs::create_dir_all(&folder.0).unwrap();
    let path = folder.0.join(FILE_NAME);
    for own in ["short", &"MThd and more ".repeat(10_000)] {
        fs::write(&path, own).unwrap();
        write(&folder.0).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), own);
    }
}

/// A sixteenth, at the speed of the song before its last line.
const STEP: Duration = Duration::from_micros(156_250);

/// What one channel plays in the bar that starts after this many beats: each key with its sixteenths, where
/// `#` starts a note and `=` holds it.
fn bar(song: &Song, channel: u8, beats: u32) -> Vec<(u8, String)> {
    let start = STEP * beats * 4;
    let mut keys = BTreeMap::<u8, String>::new();
    let events = song.music.events().iter();
    let mut started = [None; 128];
    for event in events.filter(|event| event.channel.number() == channel) {
        // A note ends a moment before the next step.
        let step = |time: Duration| ((time - start).as_secs_f64() / STEP.as_secs_f64()).round();
        let is_inside = event.time >= start && event.time < start + STEP * 16;
        match event.message {
            Message::NoteOn { note, .. } if is_inside => {
                started[usize::from(note)] = Some(step(event.time) as usize);
            }
            Message::NoteOff { note } => {
                if let Some(first) = started[usize::from(note)].take() {
                    let steps = keys.entry(note).or_insert_with(|| ".".repeat(16));
                    let last = step(event.time) as usize;
                    let held = format!("#{}", "=".repeat(last - first - 1));
                    steps.replace_range(first..last, &held);
                }
            }
            _ => {}
        }
    }
    keys.into_iter().collect()
}

#[track_caller]
fn assert_bar(song: &Song, channel: u8, beats: u32, expected: &[(u8, &str)]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|(k, s)| (*k, (*s).to_owned()))
        .collect();
    assert_eq!(bar(song, channel, beats), expected, "channel {channel}");
}

/// The first tune starts one beat before the first bar.
const fn beats(bars: u32) -> u32 {
    1 + 4 * bars
}

#[test]
fn a_verse_is_quiet() {
    let (song, _) = read("verse");
    let first = beats(2);
    assert_bar(
        &song,
        1,
        first,
        &[
            (57, "#=......#=......"),
            (60, "..#=..#=..#=..#="),
            (65, "....#=......#=.."),
        ],
    );
    assert_bar(&song, 2, first, &[(41, "#=======#=======")]);
    assert_bar(&song, 3, first, &[]);
    assert_bar(
        &song,
        4,
        first,
        &[(65, "#=====#=#===...."), (69, "............#===")],
    );
    assert_bar(&song, 5, first, &[]);
    assert_bar(
        &song,
        10,
        first,
        &[
            (36, "#.......#......."),
            (37, "....#.......#..."),
            (42, "#.#.#.#.#.#.#.#."),
        ],
    );
    // The last bar leads to the chorus.
    assert_bar(
        &song,
        10,
        beats(9),
        &[
            (36, "#.......#......."),
            (38, "....#.......##.."),
            (42, "#.#.#.#.#.#....."),
            (45, "...............#"),
            (48, "..............#."),
        ],
    );
}

#[test]
fn everybody_plays_in_the_chorus() {
    let (song, _) = read("chorus");
    let first = beats(10);
    assert_bar(
        &song,
        1,
        first,
        &[
            (57, "#=......#=......"),
            (60, "..#=..#=........"),
            (62, "..........#=..#="),
            (65, "....#=......#=.."),
        ],
    );
    assert_bar(
        &song,
        2,
        first,
        &[
            (38, "........#=====.."),
            (41, "#=====.........."),
            (45, "..............#="),
            (48, "......#=........"),
        ],
    );
    assert_bar(
        &song,
        3,
        first,
        &[
            (57, "#=======#======="),
            (60, "#=======........"),
            (62, "........#======="),
            (65, "#=======#======="),
        ],
    );
    assert_bar(
        &song,
        4,
        first,
        &[
            (65, "............#==="),
            (69, "......#=#===...."),
            (72, "#=====.........."),
        ],
    );
    assert_bar(
        &song,
        10,
        first,
        &[
            (36, "#.......#.#....."),
            (38, "....#.......#..."),
            (42, "#.#.#.#.#.#.#.#."),
            (49, "#===............"),
        ],
    );
}

#[test]
fn bells_play_the_tune_where_nobody_sings() {
    let (song, _) = read("bells");
    let between = beats(34);
    assert_bar(&song, 4, between, &[]);
    assert_bar(
        &song,
        5,
        between,
        &[
            (65, "............#==="),
            (69, "......#=#===...."),
            (72, "#=====.........."),
        ],
    );
}

/// The last line is slower and slower, and everybody ends together on one long chord.
#[test]
fn the_end_takes_its_time() {
    let (song, _) = read("end");
    let last_word = song.lyrics.last().unwrap().last_start();
    assert_eq!(last_word.as_millis(), 133_352);
    assert_eq!(song.music.duration().as_millis(), 139_668);
    let chord = last_word + Duration::from_secs(3);
    let events = song.music.events().iter();
    let end = events.filter(|e| e.time.abs_diff(chord) < Duration::from_millis(5));
    let keys = end.filter_map(|event| match event.message {
        Message::NoteOn { note, .. } => Some((event.channel.number(), note)),
        _ => None,
    });
    let expected = [
        (1, 57),
        (1, 60),
        (1, 65),
        (2, 41),
        (3, 57),
        (3, 60),
        (3, 65),
        (10, 36),
        (10, 49),
    ];
    assert_eq!(keys.collect::<BTreeSet<_>>(), BTreeSet::from(expected));
}

/// Other players look for the words in a track with this name.
#[test]
fn the_words_have_their_track() {
    let bytes = song::file().unwrap();
    let name = b"\xFF\x03\x05Words";
    assert!(bytes.windows(name.len()).any(|part| part == name));
}

#[test]
fn the_song_without_a_file_is_the_same() {
    let (from_file, _) = read("same");
    let song = super::song();
    assert_eq!(song.title, from_file.title);
    assert_eq!(song.lyrics, from_file.lyrics);
    assert_eq!(song.music, from_file.music);
}
