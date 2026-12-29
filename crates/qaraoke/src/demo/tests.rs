use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    time::Duration,
};

use qaraoke_song::{Channel, Encoding, Message, Song};
use sha2::{Digest, Sha256};

use super::*;
use crate::{
    reader::{Melody, read_song},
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

fn read(name: &str) -> (Song, Melody) {
    let folder = Folder::new(name);
    write(&folder.0).unwrap();
    read_song(&folder.0.join(FILE_NAME), None).unwrap()
}

/// Every song of the app, as it is read from its file.
fn read_all(name: &str) -> Vec<(&'static str, Song, Melody)> {
    let folder = Folder::new(name);
    write(&folder.0).unwrap();
    let songs = OTHERS.iter().chain([&FIRST]);
    let read = songs.map(|song| {
        let (read, melody) = read_song(&folder.0.join(song.file_name), None).unwrap();
        (song.file_name, read, melody)
    });
    read.collect()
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

#[track_caller]
fn assert_words(file_name: &str, title: &str, artist: &str, words: &str) {
    let songs = read_all(title);
    let (_, song, _) = songs.iter().find(|(name, ..)| *name == file_name).unwrap();
    assert_eq!(song.title, title);
    assert_eq!(song.artist.as_deref(), Some(artist));
    let lines: Vec<_> = song.lyrics.iter().map(|line| line.text()).collect();
    assert_eq!(lines, words.lines().collect::<Vec<_>>());
}

#[test]
fn two_songs_are_in_thai() {
    assert_words(
        "ลาวดวงเดือน.kar",
        "ลาวดวงเดือน",
        "กรมหมื่นพิไชยมหินทโรดม",
        "\
โอ้ละหนอ ดวงเดือนเอย
พี่มาเว้ารักเจ้าสาวคำดวง
โอ้ดึกแล้วหนอ พี่ขอลาล่วง
อกพี่เป็นห่วง รักเจ้าดวงเดือนเอย
ขอลาแล้ว เจ้าแก้วโกสุม
พี่นี้รักเจ้าหนอ ขวัญตาเรียม
จะหาไหนมาเทียม โอ้เจ้าดวงเดือนเอย
จะหาไหนมาเทียม โอ้เจ้าดวงเดือนเอย
หอมกลิ่นเกสร เกสรดอกไม้
หอมกลิ่นคล้าย คล้ายเจ้าสูของเรียมเอย
หอมกลิ่นเกสร เกสรดอกไม้
หอมกลิ่นคล้าย คล้ายเจ้าสูของเรียมเอย
หอมกลิ่นกรุ่นครัน หอมนั้นยังบ่เลย
เนื้อหอมทรามเชย เอย เราละเหนอ
เนื้อหอมทรามเชย เอย เราละเหนอ",
    );
    let once = "\
พวกเราเหล่ามาชุมนุม
ต่างกุมใจรักสมัครสมาน
ล้วนมิตรจิตชื่นบาน
สราญเริงอยู่ทุกผู้ทุกนาม
อันความกลมเกลียว
กันเป็นใจเดียวประเสริฐศรี
ทุกสิ่งประสงค์จงใจ
จักเสร็จสมได้ด้วยสามัคคี";
    assert_words(
        "สามัคคีชุมนุม.kar",
        "สามัคคีชุมนุม",
        "เจ้าพระยาพระเสด็จสุเรนทราธิบดี",
        &format!("{once}\n{once}"),
    );
}

#[test]
fn one_song_is_for_a_birthday() {
    let once = "\
Happy birthday to you,
Happy birthday to you,
Happy birthday, dear friend,
Happy birthday to you!";
    assert_words(
        "Happy Birthday to You.kar",
        "Happy Birthday to You",
        "Mildred J. Hill, Patty Smith Hill",
        &[once; 3].join("\n"),
    );
}

#[test]
fn one_song_is_for_the_end_of_the_year() {
    assert_words(
        "Deck the Halls.kar",
        "Deck the Halls",
        "Thomas Oliphant",
        "\
Deck the halls with boughs of holly,
Fa la la la la, la la la la,
'Tis the season to be jolly,
Fa la la la la, la la la la,
Don we now our gay apparel,
Fa la la, la la la, la la la,
Troll the ancient Christmas carol,
Fa la la la la, la la la la.
See the blazing Yule before us,
Fa la la la la, la la la la,
Strike the harp and join the chorus,
Fa la la la la, la la la la,
Follow me in merry measure,
Fa la la, la la la, la la la,
While I tell of Christmas treasure,
Fa la la la la, la la la la.
Fast away the old year passes,
Fa la la la la, la la la la,
Hail the new, ye lads and lasses,
Fa la la la la, la la la la,
Sing we joyous all together,
Fa la la, la la la, la la la,
Heedless of the wind and weather,
Fa la la la la, la la la la.",
    );
}

/// Another file would be read again by every library that has the song, so a change here has to be meant. Listen to
/// a song from start to end before its sum changes.
#[test]
fn every_file_has_the_same_bytes_each_time() {
    let sums = [
        ("Auld Lang Syne.kar", "c70a97149744e39a"),
        ("Deck the Halls.kar", "c6b9bd8fa891182b"),
        ("Happy Birthday to You.kar", "49ee0b1623d72f57"),
        ("ลาวดวงเดือน.kar", "20e7615e70f6dbac"),
        ("สามัคคีชุมนุม.kar", "c923a1beaeb05c18"),
    ];
    let folder = Folder::new("sums");
    write(&folder.0).unwrap();
    let files = fs::read_dir(&folder.0).unwrap();
    let files = files.map(|file| {
        let file = file.unwrap();
        let sum = Sha256::digest(fs::read(file.path()).unwrap());
        let sum: String = sum
            .iter()
            .take(8)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        (file.file_name().into_string().unwrap(), sum)
    });
    let sums = sums.map(|(name, sum)| (name.to_owned(), sum.to_owned()));
    assert_eq!(files.collect::<BTreeMap<_, _>>(), BTreeMap::from(sums));
}

/// The offered song needs none of the others.
#[test]
fn a_song_that_cannot_be_written_does_not_stop_the_rest() {
    let folder = Folder::new("rest");
    let [first, rest @ ..] = OTHERS else {
        unreachable!("there are others")
    };
    // A folder in the place of its file.
    fs::create_dir_all(folder.0.join(first.file_name)).unwrap();
    write(&folder.0).unwrap();
    for song in rest.iter().chain([&FIRST]) {
        assert!(folder.0.join(song.file_name).is_file());
    }
}

#[test]
fn a_band_plays_and_the_guide_melody_follows_the_words() {
    for (name, song, melody) in read_all("band") {
        let channel = |number| Channel::from_number(number).unwrap();
        let is_note = |message| matches!(message, Message::NoteOn { .. });
        let notes = song.music.events().iter().filter(|e| is_note(e.message));
        let playing: BTreeSet<_> = notes.clone().map(|e| e.channel.number()).collect();
        // Guitar, bass, strings, guide melody, bells and drums.
        assert_eq!(playing, BTreeSet::from([1, 2, 3, 4, 5, 10]), "{name}");
        assert_eq!(melody.guess, Some(channel(4)), "{name}");

        // Each syllable is sung together with a note of the guide melody.
        let guide = notes.filter(|e| e.channel == channel(4));
        let guide: BTreeSet<_> = guide.map(|e| e.time).collect();
        for line in &song.lyrics {
            for character in line.characters() {
                assert!(guide.contains(&character.start), "{}", line.text());
            }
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

    for (name, song, _) in read_all("times") {
        let first = song.lyrics[0].first_start();
        assert!(first < Duration::from_secs(9), "{name}: {first:?}");
    }
}

#[test]
fn a_whole_file_is_left_alone_and_a_broken_one_is_made_again() {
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
    let bytes = FIRST.file().unwrap();
    let name = b"\xFF\x03\x05Words";
    assert!(bytes.windows(name.len()).any(|part| part == name));
}
