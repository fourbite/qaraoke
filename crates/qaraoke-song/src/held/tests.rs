use std::time::Duration;

use super::*;
use crate::{
    Song, kar, ncn,
    test_files::{QUARTER, TEXT, Text, cur, file, lines, song},
};

/// A song whose words are these texts, each with its millisecond.
fn sung(words: &[(u32, &str)]) -> Song {
    let texts: Vec<Text> = words
        .iter()
        .map(|(at, text)| (*at, TEXT, text.as_bytes()))
        .collect();
    kar::read(&song(QUARTER, &[&texts]), None, "").unwrap()
}

/// Notes on channel 1, each with its first and last millisecond.
fn music(notes: &[(u32, u32)]) -> Music {
    let mut last = 0;
    let mut events: Vec<(u32, &[u8])> = Vec::new();
    for (start, end) in notes {
        events.push((start - last, &[0x90, 60, 100]));
        events.push((end - start, &[0x80, 60, 0]));
        last = *end;
    }
    Music::from_midi(&file(0, QUARTER, &[&events])).unwrap()
}

/// When the colour reaches each character that shows, in milliseconds.
fn reached(lines: &[LyricLine]) -> Vec<Vec<(&str, u128)>> {
    let of_line = |line: &LyricLine| {
        let characters = line.characters.iter();
        // Not a method of the line, because the text has to live longer than it.
        characters
            .map(|c| (c.bytes.clone(), c.reached.as_millis()))
            .collect::<Vec<_>>()
    };
    lines
        .iter()
        .map(|line| {
            let characters = of_line(line).into_iter();
            characters
                .map(|(bytes, at)| (&line.text[bytes], at))
                .collect()
        })
        .collect()
}

/// The milliseconds only, without a guide melody.
fn alone(words: &[(u32, &str)]) -> Vec<Vec<u128>> {
    with_notes(words, &[])
}

/// The milliseconds only, with these notes as the guide melody.
fn with_notes(words: &[(u32, &str)], notes: &[(u32, u32)]) -> Vec<Vec<u128>> {
    let mut lines = sung(words).lyrics;
    if notes.is_empty() {
        follow_melody(&mut lines, &music(&[(0, 9000)]), None);
    } else {
        follow_melody(&mut lines, &music(notes), Channel::from_number(1));
    }
    let times = |line: Vec<(&str, u128)>| line.into_iter().map(|(_, at)| at).collect();
    reached(&lines).into_iter().map(times).collect()
}

#[test]
fn the_colour_moves_through_a_held_syllable() {
    assert_eq!(
        alone(&[(1000, "abcd"), (1800, "e"), (1900, "f")]),
        [[1000, 1200, 1400, 1600, 1800, 1900]]
    );
}

#[test]
fn thai_moves_by_whole_characters() {
    let mut song = sung(&[(1000, "ผู้ที่"), (1600, "น้ำปิ่น"), (2500, "/ก")]);
    follow_melody(&mut song.lyrics, &song.music, None);
    assert_eq!(
        reached(&song.lyrics)[0],
        [
            ("ผู้", 1000),
            ("ที่", 1300),
            // Halfway to the next line.
            ("น้ำ", 1600),
            ("ปิ่", 1750),
            ("น", 1900)
        ]
    );
    let sung = |at| song.lyrics[0].sung_bytes(Duration::from_millis(at));
    assert_eq!(
        [999, 1000, 1299, 1300].map(sung),
        [0, "ผู้".len(), "ผู้".len(), "ผู้ที่".len()]
    );
}

#[test]
fn a_short_syllable_changes_at_once() {
    assert_eq!(
        alone(&[(1000, "ab"), (1299, "cd"), (1599, "e")]),
        [[1000, 1000, 1299, 1449, 1599]]
    );
}

#[test]
fn a_long_syllable_takes_a_second() {
    assert_eq!(
        alone(&[(1000, "ab"), (6000, "cd")]),
        [[1000, 1500, 6000, 6500]]
    );
}

#[test]
fn a_line_is_full_before_the_next_one_takes_its_place() {
    // Halfway through a short gap, and a second before the next line at the latest.
    assert_eq!(
        alone(&[(1000, "ab"), (1800, "/cd"), (3800, "/e")]),
        [vec![1000, 1200], vec![1800, 2300], vec![3800]]
    );
}

#[test]
fn a_space_takes_no_time() {
    assert_eq!(
        alone(&[(1000, "ab "), (1600, " c d"), (2400, "e")]),
        [[1000, 1300, 1300, 1600, 1600, 1600, 2000, 2400]]
    );
}

#[test]
fn the_characters_follow_the_notes() {
    let words = [(1000, "abcd"), (2000, "e")];
    let notes = |inside: &[(u32, u32)]| {
        let mut notes = inside.to_vec();
        notes.push((2000, 2500));
        with_notes(&words, &notes).remove(0)
    };
    // Two characters for each note.
    assert_eq!(
        notes(&[(1000, 1600), (1600, 2000)]),
        [1000, 1300, 1600, 1800, 2000]
    );
    // One note has more characters than the other two.
    assert_eq!(
        notes(&[(1000, 1400), (1400, 1500), (1500, 2000)]),
        [1000, 1200, 1400, 1500, 2000]
    );
    // More notes than characters.
    assert_eq!(
        notes(&[
            (1000, 1100),
            (1100, 1200),
            (1200, 1300),
            (1300, 1500),
            (1500, 1600),
            (1600, 1700),
            (1700, 1800),
            (1800, 2000)
        ]),
        [1000, 1200, 1500, 1700, 2000]
    );
}

#[test]
fn the_colour_is_through_when_the_note_ends() {
    let words = [(1000, "ab"), (2000, "cd"), (3000, "e")];
    assert_eq!(
        with_notes(&words, &[(1000, 1400), (2000, 2299), (3000, 3100)]),
        [[1000, 1200, 2000, 2000, 3000]]
    );
    // A note that is held into the next syllable.
    assert_eq!(
        with_notes(&words, &[(1000, 2400), (3000, 3100)]),
        [[1000, 1500, 2000, 2500, 3000]]
    );
}

#[test]
fn a_note_belongs_to_the_syllable_it_starts_near() {
    let words = [(1000, "ab"), (2000, "cd"), (2900, "e")];
    // The first two are a little late and a little early.
    assert_eq!(
        with_notes(&words, &[(1080, 1600), (1920, 2600), (2900, 3000)]),
        [[1000, 1300, 2000, 2300, 2900]]
    );
    // A little more, and they are second notes.
    assert_eq!(
        with_notes(&words, &[(1081, 1600), (1919, 2000), (2900, 3000)]),
        [[1000, 1081, 2000, 2450, 2900]]
    );
}

#[test]
fn notes_after_a_second_come_too_late() {
    for second in [2000, 2500] {
        let notes = [(1000, second), (second, 4000), (4000, 4100)];
        assert_eq!(
            with_notes(&[(1000, "ab"), (4000, "c")], &notes),
            [[1000, 1500, 4000]]
        );
    }
}

#[test]
fn a_note_without_an_end_lasts_until_the_next_syllable() {
    let events: &[(u32, &[u8])] = &[(1000, &[0x90, 60, 100]), (1000, &[0x90, 62, 100])];
    let music = Music::from_midi(&file(0, QUARTER, &[events])).unwrap();
    let mut lines = sung(&[(1000, "ab"), (1800, "c")]).lyrics;
    follow_melody(&mut lines, &music, Channel::from_number(1));
    assert_eq!(reached(&lines), [[("a", 1000), ("b", 1400), ("c", 1800)]]);
}

#[test]
fn the_times_of_the_file_stay() {
    let mut song = sung(&[(1000, "ab"), (1800, "cd"), (3000, "/ef")]);
    let before = song.clone();
    follow_melody(&mut song.lyrics, &song.music, None);
    assert_ne!(song.lyrics, before.lyrics);
    assert_eq!(lines(&song), lines(&before));
    let ends = |song: &Song| {
        let ends = song
            .lyrics
            .iter()
            .map(|l| (l.first_start(), l.last_start()));
        ends.collect::<Vec<_>>()
    };
    assert_eq!(ends(&song), ends(&before));
}

#[test]
fn another_melody_replaces_the_one_before() {
    let mut lines = sung(&[(1000, "ab"), (2000, "c")]).lyrics;
    let first = music(&[(1000, 1300), (1300, 2000)]);
    let second = music(&[(1000, 1200), (2000, 2100)]);
    for (music, b) in [(&first, 1300), (&second, 1000)] {
        follow_melody(&mut lines, music, Channel::from_number(1));
        assert_eq!(reached(&lines), [[("a", 1000), ("b", b), ("c", 2000)]]);
    }
}

#[test]
fn an_ncn_song_keeps_its_times() {
    // Two letters on the same time, and a long wait after them.
    let times = cur(&[0, 24, 24, 96]);
    let mut song = ncn::read(music(&[(0, 9000)]), b"T\nA\nC\n\nabc", &times, None, "1").unwrap();
    let before = song.lyrics.clone();
    follow_melody(&mut song.lyrics, &song.music, Channel::from_number(1));
    assert_eq!(song.lyrics, before);
}
