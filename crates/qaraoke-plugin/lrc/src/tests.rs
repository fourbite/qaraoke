use std::{fs, path::Path};

use super::*;

const LRC: &[u8] = include_bytes!("../song.lrc");
const MID: &[u8] = include_bytes!("../song.mid");

/// Each piece that is sung at one time, with its start in milliseconds.
fn pieces(text: &str) -> Vec<Vec<(u128, String)>> {
    let lines = Words::read(text).lines;
    let lines = lines.iter().map(|line| {
        let syllables = line.characters().chunk_by(|a, b| a.start == b.start);
        syllables
            .map(|syllable| {
                let end = syllable[syllable.len() - 1].bytes.end;
                let text = &line.text()[syllable[0].bytes.start..end];
                (syllable[0].start.as_millis(), text.to_owned())
            })
            .collect()
    });
    lines.collect()
}

fn piece(at: u128, text: &str) -> (u128, String) {
    (at, text.to_owned())
}

fn reason(files: &[(&str, &[u8])]) -> String {
    read(&Files::new(files)).unwrap_err().0
}

#[test]
fn a_line_has_one_time() {
    let lines = pieces("[00:02.50] สวัสดี ครับ \n\n[01:03]la la\r\n[00:70.5]no\n");
    let expected = [
        [piece(2_500, "สวัสดี ครับ")],
        [piece(63_000, "la la")],
        [piece(70_500, "no")],
    ];
    assert_eq!(lines, expected);
}

#[test]
fn each_word_can_have_its_own() {
    let lines = pieces("[00:01.00]<00:01.00>One <00:01.50>two <00:02.125>three<00:03.00>");
    let expected = [
        piece(1_000, "One "),
        piece(1_500, "two "),
        piece(2_125, "three"),
    ];
    assert_eq!(lines, std::slice::from_ref(&expected));
    let lines = pieces("[00:01.00]One [00:01.50]two <00:02.125>three[00:03.00]");
    assert_eq!(lines, [expected]);
    // What is no time is text.
    let lines = pieces("[00:01.00]I <3 [you] <00:02.00>so");
    assert_eq!(lines, [[piece(1_000, "I <3 [you] "), piece(2_000, "so")]]);
}

#[test]
fn a_line_with_several_times_is_sung_at_each() {
    let lines = pieces("[00:09.00][00:01.00]<00:09.00>la <00:09.50>la\n[00:05.00]lo");
    let expected = [
        [piece(1_000, "la la")],
        [piece(5_000, "lo")],
        [piece(9_000, "la la")],
    ];
    assert_eq!(lines, expected);
    let lines = pieces("[00:09.00] [00:01.00] la [00:09.50]la\n[00:05.00]lo");
    assert_eq!(lines, expected);
}

#[test]
fn an_offset_moves_everything() {
    for (offset, line, word) in [
        ("500", 500, 1_500),
        ("-500", 1_500, 2_500),
        ("+1500", 0, 500),
        ("soon", 1_000, 2_000),
    ] {
        let lines = pieces(&format!("[00:01.00]a <00:02.00>b\n[Offset: {offset}]"));
        assert_eq!(lines, [[piece(line, "a "), piece(word, "b")]], "{offset}");
    }
}

#[test]
fn what_is_no_time_makes_no_line() {
    for text in [
        "la",
        "[Chorus]",
        "[00:01.00]",
        "[00:01.00",
        "[1.5]la",
        "[-1:00]la",
        "[00:+1.00]la",
        "[00:01.0000]la",
        "[99999999999:00]la",
        "[:]la]",
        "[ti:la]",
    ] {
        let lines = pieces(text);
        // Of these, only the empty numbers and the marks could look like a time.
        assert_eq!(lines, [[]; 0] as [[(u128, String); 0]; 0], "{text}");
    }
    let latest = pieces("[4294967295:4294967295.999]la\n[offset:-9223372036854775808]");
    assert_eq!(latest.len(), 1);
}

#[test]
fn title_and_artist_are_found() {
    let words = Words::read("[TI: เพลง ]\n[ar:a:b]\n[00:01.00]la");
    assert_eq!((words.title, words.artist), ("เพลง", "a:b"));
    let words = Words::read("[00:01.00]la");
    assert_eq!((words.title, words.artist), ("", ""));
}

#[test]
fn what_is_missing_is_the_reason() {
    assert_eq!(reason(&[("lrc", LRC)]), "the .mid file is missing");
    let no_words = "there are no words with times in the .lrc file";
    assert_eq!(reason(&[("lrc", b"la"), ("mid", MID)]), no_words);
    let utf_16 = "the .lrc file is in UTF-16. Save it as UTF-8";
    for words in [b"\xFF\xFE[\0", b"\xFE\xFF\0["] {
        assert_eq!(reason(&[("lrc", words), ("mid", MID)]), utf_16);
    }
    let no_music = reason(&[("lrc", LRC), ("mid", b"la")]);
    assert!(
        no_music.starts_with("not a readable MIDI file"),
        "{no_music}"
    );
}

#[test]
fn old_files_are_in_windows_874() {
    let words = b"[ti:\xE0\xBE\xC5\xA7]\n[00:01.00]\xCA\xC7\xD1\xCA\xB4\xD5";
    let song = read(&Files::new(&[("lrc", words), ("mid", MID)])).unwrap();
    let Song::Kar(kar) = song else {
        panic!("not a .kar")
    };
    let has = |text: &str| {
        kar.windows(text.len())
            .any(|bytes| bytes == text.as_bytes())
    };
    assert!(has("@LTHAI") && has("@Tเพลง") && has("\\สวัสดี"));
}

/// The music of the test song: 120 beats a minute, a melody with a note for each beat from 2 to 22 seconds, and a bass.
/// Made up for this.
fn music() -> Vec<u8> {
    const BEAT: u16 = 480;
    let melody = [
        60, 64, 67, 64, 69, 67, 64, 62, 60, 64, 67, 72, 71, 67, 69, 67, 65, 69, 72, 69, 67, 64, 60,
        64, 62, 65, 69, 65, 67, 71, 74, 71, 72, 67, 64, 67, 72, 71, 74, 72,
    ];
    let bass = [48, 45, 41, 43, 41, 48, 38, 43, 48, 48];
    let track = |channel: u8, program: u8, beats: u16, notes: &[u8]| {
        let mut events = vec![0, 0xC0 | channel, program];
        // Both start after four beats.
        let mut wait = 4 * BEAT;
        for note in notes {
            for (wait, kind, velocity) in [(wait, 0x90, 90), (beats * BEAT - 60, 0x80, 0)] {
                events.extend([(wait >> 7) as u8 | 0x80, wait as u8 & 0x7F]);
                events.extend([kind | channel, *note, velocity]);
            }
            wait = 60;
        }
        events.extend([0, 0xFF, 0x2F, 0]);
        events
    };
    let mut file = b"MThd\0\0\0\x06\0\x01\0\x02".to_vec();
    file.extend(BEAT.to_be_bytes());
    for track in [track(0, 73, 1, &melody), track(1, 32, 4, &bass)] {
        file.extend(b"MTrk");
        file.extend((track.len() as u32).to_be_bytes());
        file.extend(track);
    }
    file
}

/// Nobody has to trust a file that no text shows. `cargo test -p qaraoke-lrc -- --ignored` writes it again.
#[test]
fn the_music_of_the_test_song_is_made_here() {
    assert!(MID == music());
}

#[test]
#[ignore = "writes song.mid"]
fn write_the_music_of_the_test_song() {
    fs::write(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("song.mid"),
        music(),
    )
    .unwrap();
}
