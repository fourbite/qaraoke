use std::time::Duration;

use fastrand::Rng;

use super::*;
use crate::{
    LyricLine, kar,
    test_files::{QUARTER, TEXT, TRACK_NAME, song},
};

/// The lines of a text with `|` between the pieces.
fn split(text: &str) -> Vec<String> {
    shown(&SplitLyrics::new(text))
}

fn shown(lyrics: &SplitLyrics) -> Vec<String> {
    let line = |line: &SplitLine| line.pieces().collect::<Vec<_>>().join("|");
    lyrics.lines().iter().map(line).collect()
}

#[test]
fn thai_falls_into_syllables_and_english_into_words() {
    for (text, expected) in [
        ("ขนมในตลาด", "ข|นม|ใน|ต|ลาด"),
        ("ฉันรักเธอมากกว่าใคร", "ฉัน|รัก|เธอ|มาก|กว่า|ใคร"),
        ("Should auld acquaintance", "Should |auld |acquaintance"),
        ("ฉันlove เธอ 2027", "ฉัน|love |เธอ |2027"),
        ("don't stop", "don't |stop"),
        ("เรื่อยๆ ต่าง ๆ", "เรื่อย|ๆ |ต่าง |ๆ"),
        ("กรุงเทพฯ นี้", "กรุง|เทพฯ |นี้"),
    ] {
        assert_eq!(split(text), [expected]);
    }
}

#[test]
fn signs_go_with_a_word() {
    for (text, expected) in [
        ("Oh, (my) love!", "Oh, |(my) |love!"),
        ("(รัก) เธอ...", "(รัก) |เธอ..."),
        ("(ขนม)", "(ข|นม)"),
        ("- la - la -", "- la |- la -"),
        ("“ ( la", "“ ( la"),
        ("la - -", "la - -"),
        ("la 🎵", "la 🎵"),
    ] {
        assert_eq!(split(text), [expected]);
    }
}

#[test]
fn each_line_of_the_text_is_a_line() {
    assert_eq!(split(" รัก \r\n\r\n \tเธอ\u{7}\rla"), ["รัก", "เธอ", "la"]);
    assert_eq!(split("la\tla"), ["la |la"]);
    assert_eq!(split(" \n\u{200B}\n"), [""; 0]);
}

#[test]
fn a_text_with_only_signs_is_one_piece() {
    assert_eq!(split("..."), ["..."]);
    assert_eq!(split("- -"), ["- -"]);
}

#[test]
fn thai_that_only_looks_right_is_written_right() {
    for text in ["น้ำ", "น\u{0E4D}\u{0E49}า", "น\u{0E49}\u{0E4D}า"] {
        assert_eq!(split(text), ["น้ำ"]);
    }
    assert_eq!(split("เเม\u{200B}่"), ["แม่"]);
}

#[test]
fn a_mark_between_letters_splits_there() {
    for (text, expected) in [
        ("ka-ra/o-ke", "ka|ra|o|ke"),
        ("ตา-กลม", "ตา|กลม"),
        ("ตาก/ลม", "ตาก|ลม"),
        ("ขนม-ตลาด", "ข|นม|ต|ลาด"),
        // No split inside a character.
        ("ที-่นี่", "ที่|นี่"),
    ] {
        assert_eq!(split(text), [expected]);
    }
}

#[test]
fn other_marks_are_text() {
    for (text, expected) in [
        ("rock - roll", "rock |- roll"),
        ("la- la /la", "la- |la /|la"),
        ("24/7 1-2", "24/|7 |1-|2"),
        ("la-2", "la|2"),
        ("-la-", "-la-"),
        ("uh--huh", "uh-|huh"),
        ("AC//DC", "AC/|DC"),
        ("a---b", "a--|b"),
    ] {
        assert_eq!(split(text), [expected]);
    }
}

#[test]
fn words_that_no_dictionary_has_are_split_too() {
    for (text, expected) in [
        ("น้องพิมพ์ชนก", "น้อง|พิมพ์|ช|นก"),
        ("ปังปุริเย่", "ปัง|ปุ|ริ|เย่"),
        ("จุ๊บุจุ๊บุ", "จุ๊|บุ|จุ๊|บุ"),
        ("ลั้ลลาลั้ลลา", "ลั้ล|ลา|ลั้ล|ลา"),
        ("รักนะะะ", "รัก|นะะะ"),
        ("มากกกก", "มากกกก"),
        ("เธออออ", "เธออออ"),
    ] {
        assert_eq!(split(text), [expected]);
    }
}

#[test]
fn no_piece_starts_with_a_sign_that_a_kar_file_uses() {
    for sign in ['/', '\\', '@'] {
        let mut lyrics = SplitLyrics::new(&format!("la {sign} la {sign}la"));
        assert_eq!(shown(&lyrics), [format!("la {sign} |la {sign}|la")]);
        assert!(!lyrics.split(0, 3));
        assert!(!lyrics.move_split(0, 5, 3));
    }
}

#[test]
fn splits_are_moved_joined_and_added() {
    let mut lyrics = SplitLyrics::new("la\nขนม");
    let [first, second] = ["ข".len(), "ขน".len()];
    assert_eq!(lyrics.lines()[1].splits(), [first]);
    assert!(lyrics.move_split(1, first, second));
    assert_eq!(shown(&lyrics), ["la", "ขน|ม"]);
    assert!(lyrics.split(1, first));
    assert_eq!(shown(&lyrics), ["la", "ข|น|ม"]);
    assert!(lyrics.join(1, second));
    assert_eq!(shown(&lyrics), ["la", "ข|นม"]);
}

#[test]
fn every_step_can_be_undone() {
    let mut lyrics = SplitLyrics::new("ขนม\nla");
    let [first, second] = ["ข".len(), "ขน".len()];
    let new = lyrics.clone();
    lyrics.move_split(0, first, second);
    lyrics.split(1, 1);
    lyrics.join(0, second);
    assert_eq!(shown(&lyrics), ["ขนม", "l|a"]);
    let undone: Vec<_> = std::iter::from_fn(|| lyrics.undo().then(|| shown(&lyrics))).collect();
    assert_eq!(undone, [["ขน|ม", "l|a"], ["ขน|ม", "la"], ["ข|นม", "la"]]);
    assert_eq!(lyrics, new);
}

#[test]
fn what_cannot_be_done_changes_nothing() {
    let mut lyrics = SplitLyrics::new("ที่ นี่ a b");
    let new = lyrics.clone();
    let [a, b] = ["ที่ ".len(), "ที่ นี่ ".len()];
    assert_eq!(lyrics.lines()[0].splits(), [a, b, b + 2]);
    // A line, or a split, that is not there.
    assert!(!lyrics.split(1, 1));
    assert!(!lyrics.join(0, 1));
    assert!(!lyrics.move_split(0, 1, 2));
    // At an edge, inside a letter, before a mark, before a space, where one is already.
    for at in [
        0,
        1,
        "ท".len(),
        "ที่".len(),
        a,
        lyrics.lines()[0].text().len(),
        99,
    ] {
        assert!(!lyrics.split(0, at), "at {at}");
        assert!(!lyrics.move_split(0, b, at), "to {at}");
    }
    // Past another split.
    assert!(!lyrics.move_split(0, a, b));
    assert!(!lyrics.move_split(0, a, b + 2));
    assert!(!lyrics.undo());
    assert_eq!(lyrics, new);
}

#[test]
fn a_split_does_not_move_past_its_neighbours() {
    let mut lyrics = SplitLyrics::new("a-bc-def-g");
    assert_eq!(shown(&lyrics), ["a|bc|def|g"]);
    for (to, expected) in [
        (1, None),
        (2, Some("a|b|cdef|g")),
        (5, Some("a|bcde|f|g")),
        (6, None),
    ] {
        let moved = lyrics.move_split(0, 3, to);
        assert_eq!(moved.then(|| shown(&lyrics).concat()).as_deref(), expected);
        lyrics.undo();
    }
    // These places are free, but behind the next split or before the last one.
    assert!(!lyrics.move_split(0, 1, 4));
    assert!(!lyrics.move_split(0, 6, 2));
}

#[test]
fn the_pieces_are_kept_as_they_were_left() {
    let mut lyrics = SplitLyrics::new("ขนม - la--la\nรัก (เธอ)");
    lyrics.move_split(0, "ข".len(), "ขน".len());
    lyrics.join(1, "รัก ".len());
    let saved = SplitLyrics::from_saved(&lyrics.to_saved());
    assert_eq!(shown(&saved), ["ขน|ม |- la-|la", "รัก (เธอ)"]);
    assert_eq!(saved.lines(), lyrics.lines());
    assert_eq!(
        shown(&SplitLyrics::from_saved("\u{1F}ท\u{1F}ี่\u{1F} \u{1F}ก\n\n")),
        ["ที่ |ก"]
    );
}

#[test]
fn a_kar_file_has_the_pieces_as_its_syllables() {
    let mut lyrics = SplitLyrics::new("ขนม ตลาด\nauld lang");
    lyrics.move_split(0, "ข".len(), "ขน".len());
    let pieces = lyrics.lines().iter().flat_map(|line| {
        let mut pieces: Vec<_> = line.pieces().map(str::to_owned).collect();
        pieces[0].insert(0, '/');
        pieces
    });
    let pieces: Vec<_> = pieces.collect();
    let texts = (100..).step_by(100).zip(&pieces);
    let texts = texts.map(|(tick, piece)| (tick, TEXT, piece.as_bytes()));
    let track: Vec<_> = std::iter::once((0, TRACK_NAME, &b"Words"[..]))
        .chain(texts)
        .collect();
    let song = kar::read(&song(QUARTER, &[&track]), None, "name").unwrap();
    let read = song.lyrics.iter().map(|line| {
        let syllables = line.characters().chunk_by(|a, b| a.start == b.start);
        let texts = syllables.map(|s| &line.text()[s[0].bytes.start..s[s.len() - 1].bytes.end]);
        texts.collect::<Vec<_>>().join("|")
    });
    assert_eq!(read.collect::<Vec<_>>(), shown(&lyrics));
}

#[test]
fn odd_text_is_split_at_whole_characters() {
    let letters: Vec<char> =
        "กขนมวยรลสอหงตทฤเแโไัิีื็่้์ะาำๆฯ๑-/ -/ ab'1.(é\u{301}\u{200D}👩🎵\u{200B}\t\n愛の"
            .chars()
            .collect();
    for case in 0..3000 {
        let mut random = Rng::with_seed(case);
        let count = random.usize(..40);
        let text: String = (0..count)
            .map(|_| random.choice(&letters).unwrap())
            .collect();
        let lyrics = SplitLyrics::new(&text);
        for line in lyrics.lines() {
            assert_eq!(
                line.pieces().collect::<String>(),
                line.text(),
                "case {case}"
            );
            let whole = LyricLine::new([(Duration::ZERO, line.text())]).unwrap();
            assert_eq!(whole.text(), line.text(), "case {case}");
            for at in line.splits() {
                assert!(
                    whole.characters().iter().any(|c| c.bytes.start == *at),
                    "case {case}"
                );
            }
            assert!(
                line.pieces().all(|piece| !piece.trim().is_empty()),
                "case {case}"
            );
        }
        let saved = SplitLyrics::from_saved(&lyrics.to_saved());
        assert_eq!(saved.lines(), lyrics.lines(), "case {case}");
    }
}

#[test]
fn a_very_long_word_does_not_take_long() {
    for word in ["ก", "กา", "เ", "์", "a", "-", "ก-"] {
        let text = word.repeat(2_000);
        let lyrics = SplitLyrics::new(&text);
        assert_eq!(lyrics.lines().len(), 1, "{word}");
    }
}
