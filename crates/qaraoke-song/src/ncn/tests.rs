use super::*;
use crate::test_files::{QUARTER, cur, lines, song, windows_874};

const HEADER: &str = "เพลง\r\nนักร้อง\r\nC\r\n\r\n";

fn music(division: u16) -> Music {
    Music::from_midi(&song(division, &[])).unwrap()
}

/// Reads these lyrics, stored as Windows-874, with these numbers.
fn read_words(words: &str, numbers: &[u16]) -> Result<Song, Problem> {
    let lyr = windows_874(&format!("{HEADER}{words}"));
    read(music(QUARTER), &lyr, &cur(numbers), None, "1001")
}

#[test]
fn reads_names_and_timed_lines() {
    let song = read_words(
        "ที่นี่\r\nรัก\r\n",
        &[
            0, 24, 36, 48, 72, 84, 96, // The first line.
            96, 120, 132, 144,
        ],
    )
    .unwrap();
    assert_eq!(song.title, "เพลง");
    assert_eq!(song.artist.as_deref(), Some("นักร้อง"));
    assert_eq!(song.code.as_deref(), Some("1001"));
    assert_eq!(song.encoding, Encoding::Windows874);
    // A character starts with the last of its marks.
    assert_eq!(
        lines(&song),
        [[("ที่", 1000), ("นี่", 2000)], [("รั", 2750), ("ก", 3000)]]
    );
}

#[test]
fn reads_utf_8_with_and_without_its_mark() {
    for mark in ["", "\u{FEFF}"] {
        let lyr = format!("{mark}{HEADER}รัก");
        let numbers = cur(&[0, 24, 48, 72]);
        let song = read(music(QUARTER), lyr.as_bytes(), &numbers, None, "").unwrap();
        assert_eq!(song.title, "เพลง");
        assert_eq!(song.encoding, Encoding::Utf8);
        assert_eq!(lines(&song), [[("รั", 1000), ("ก", 1500)]]);
    }
}

#[test]
fn the_caller_can_force_an_encoding() {
    let lyr = format!("{HEADER}ก");
    let forced = Some(Encoding::Windows874);
    // The three bytes of the letter become three letters.
    let numbers = cur(&[0, 24, 48, 72]);
    let song = read(music(QUARTER), lyr.as_bytes(), &numbers, forced, "").unwrap();
    assert_eq!(song.encoding, Encoding::Windows874);
    assert_ne!(song.lyrics[0].text(), "ก");
}

#[test]
fn numbers_stay_exact_when_24_does_not_divide_a_quarter() {
    let song = read_words("abc", &[0, 0, 25, 2401]).unwrap();
    assert_eq!(lines(&song), [[("a", 0), ("b", 520), ("c", 50_020)]]);
}

#[test]
fn an_empty_line_has_a_number_too() {
    let song = read_words("a\r\n\r\nb", &[0, 24, 0, 0, 48]).unwrap();
    assert_eq!(lines(&song), [[("a", 500)], [("b", 1000)]]);
}

#[test]
fn the_number_of_a_line_is_not_a_time() {
    let song = read_words("a\r\nb", &[900, 24, 900, 48]).unwrap();
    assert_eq!(lines(&song), [[("a", 500)], [("b", 1000)]]);
}

#[test]
fn time_never_goes_back() {
    let song = read_words("ab\r\ncd", &[0, 48, 24, 0, 24, 72]).unwrap();
    assert_eq!(
        lines(&song),
        [[("a", 1000), ("b", 1000)], [("c", 1000), ("d", 1500)]]
    );
}

#[test]
fn the_last_number_is_used_again_when_there_are_too_few() {
    let song = read_words("abcde\r\nf", &[0, 24, 48, 72, 96, 120]).unwrap();
    assert_eq!(
        lines(&song),
        [
            vec![
                ("a", 500),
                ("b", 1000),
                ("c", 1500),
                ("d", 2000),
                ("e", 2500)
            ],
            vec![("f", 2500)]
        ]
    );
}

#[test]
fn the_end_mark_can_be_missing_or_have_one_or_two_bytes() {
    let lyr = windows_874(&format!("{HEADER}abc"));
    let too_few = [0, 0, 24, 0, 48, 0];
    for end in [&b""[..], b"\xFF", b"\xFF\xFF\x99\x99"] {
        let cur = [&too_few[..], end].concat();
        let song = read(music(QUARTER), &lyr, &cur, None, "").unwrap();
        let expected = [[("a", 500), ("b", 1000), ("c", 1000)]];
        assert_eq!(lines(&song), expected, "{end:?}");
    }
}

#[test]
fn a_song_can_lack_the_end_mark_and_the_numbers_of_its_last_line() {
    // The music is ten seconds long. Two lines of nine letters, and who wrote the song.
    let words = "aaaaaaaaa\r\nbbbbbbbbb\r\nabc";
    let numbers = (0..20).map(|n| n * 24).flat_map(u16::to_le_bytes);
    let lyr = windows_874(&format!("{HEADER}{words}"));
    let cur: Vec<u8> = numbers.collect();
    let song = read(music(QUARTER), &lyr, &cur, None, "").unwrap();
    let lines = lines(&song);
    assert_eq!((lines[0][0], lines[1][8]), (("a", 500), ("b", 9500)));
    assert_eq!(lines[2], [("a", 9500), ("b", 9500), ("c", 9500)]);
}

#[test]
fn times_that_are_cut_off_are_refused() {
    // Twelve are needed, so three may be missing, with an end mark or without one.
    let lyr = windows_874(&format!("{HEADER}{}", "a".repeat(11)));
    let whole: Vec<u8> = (0..12).map(|n| n * 40).flat_map(u16::to_le_bytes).collect();
    for end in 0..=whole.len() {
        for mark in [&b""[..], b"\xFF"] {
            let cur = [&whole[..end], mark].concat();
            let result = read(music(QUARTER), &lyr, &cur, None, "");
            // The mark makes half a number whole.
            let numbers = cur.len() / 2;
            let expected = (numbers < 9).then_some(Problem::CutOff(Part::Times));
            assert_eq!(result.err(), expected, "{end} bytes and {mark:?}");
        }
    }
}

#[test]
fn times_that_stop_halfway_are_refused_wherever_the_last_one_is() {
    for last in [240, 480] {
        let numbers = [0, 24, 48, 72, 96, last];
        let song = read_words(&"a".repeat(11), &numbers);
        assert_eq!(song, Err(Problem::CutOff(Part::Times)), "{last}");
    }
}

#[test]
fn numbers_left_over_do_no_harm_when_the_words_go_on_to_the_end_of_the_music() {
    // Ten seconds of music, and as many numbers again behind it.
    let numbers: Vec<u16> = (0..20).map(|n| n * 48).collect();
    let song = read_words("aaaaaaaaa", &numbers).unwrap();
    assert_eq!(lines(&song)[0][8], ("a", 9000));
}

#[test]
fn words_that_stop_halfway_are_refused() {
    let numbers: Vec<u16> = (0..20).map(|n| n * 24).collect();
    let song = read_words("aaaaaaaaa", &numbers);
    assert_eq!(song, Err(Problem::CutOff(Part::Words)));
}

#[test]
fn spaces_near_the_end_do_not_make_words_whole_that_stop_halfway() {
    let letters = (0..10).map(|n| n * 24);
    let numbers: Vec<u16> = letters.chain([432; 4]).chain([900; 10]).collect();
    let song = read_words("aaaaaaaaa\r\n   ", &numbers);
    assert_eq!(song, Err(Problem::CutOff(Part::Words)));
}

#[test]
fn the_last_letter_is_sung_in_the_last_fifth_or_a_tenth_behind_the_music() {
    // Ten seconds of music, so from 8 to 11 seconds.
    for (last, is_whole) in [(383, false), (384, true), (528, true), (529, false)] {
        let song = read_words("a\r\n\r\n", &[0, last, 900, 900, 900]);
        assert_eq!(song.is_ok(), is_whole, "{last}");
    }
}

/// Ten letters on two lines, of which the last ones have this number.
fn with_the_last_at(count: usize, number: u16) -> Result<Song, Problem> {
    let mut numbers: Vec<u16> = (0..12).map(|n| n * 24).collect();
    // Without the numbers of the two lines.
    let letters = [1, 2, 3, 4, 5, 7, 8, 9, 10, 11];
    for at in &letters[letters.len() - count..] {
        numbers[*at] = number;
    }
    read_words("abcde\r\nfghij", &numbers)
}

#[test]
fn a_song_with_most_of_its_letters_behind_the_music_is_refused() {
    // Ten seconds of music, and a tenth more is 11 seconds.
    for (count, number, is_read) in [
        (5, 529, true),
        (6, 529, false),
        (6, 528, true),
        (10, 528, true),
        (10, 65_534, false),
    ] {
        let expected = (!is_read).then_some(Problem::WordsAfterMusic);
        let song = with_the_last_at(count, number);
        assert_eq!(song.err(), expected, "{count} letters at {number}");
    }
}

#[test]
fn one_number_near_the_largest_takes_all_letters_after_it_along() {
    let mut numbers: Vec<u16> = (0..12).map(|n| n * 24).collect();
    numbers[3] = 65_000;
    let song = read_words("abcdefghijk", &numbers);
    assert_eq!(song, Err(Problem::WordsAfterMusic));
}

#[test]
fn only_letters_that_show_count_and_a_consonant_counts_once_with_its_marks() {
    // Four letters in time, and six spaces that nobody sees.
    let numbers = [[24; 5], [900; 5], [900; 5]].concat();
    assert!(read_words("aaaa\r\n      ", &numbers).is_ok());
    // Two letters in time, and one behind the music that has three numbers.
    let song = read_words("กข\r\nที่", &[0, 24, 48, 0, 900, 900, 900]);
    assert_eq!(song.err(), None);
}

#[test]
fn the_last_few_letters_can_be_behind_the_music() {
    let song = with_the_last_at(3, 4800).unwrap();
    let first = [
        ("a", 500),
        ("b", 1000),
        ("c", 1500),
        ("d", 2000),
        ("e", 2500),
    ];
    let second = [
        ("f", 3500),
        ("g", 4000),
        ("h", 100_000),
        ("i", 100_000),
        ("j", 100_000),
    ];
    assert_eq!(lines(&song), [first, second]);
}

#[test]
fn words_behind_the_music_are_not_called_cut_off_when_numbers_are_left_over() {
    let song = read_words("aaa", &[0, 900, 900, 900, 900, 900, 900, 900]);
    assert_eq!(song, Err(Problem::WordsAfterMusic));
}

#[test]
fn a_few_numbers_can_be_left_over() {
    let numbers: Vec<u16> = (0..12).collect();
    let unused = |unused: usize| read_words(&"a".repeat(11 - unused), &numbers);
    assert!(unused(3).is_ok());
    assert_eq!(unused(4), Err(Problem::CutOff(Part::Words)));
}

#[test]
fn a_song_without_words_is_refused() {
    let read = |lyr: &str| read(music(QUARTER), lyr.as_bytes(), &cur(&[0, 24]), None, "");
    for lyr in ["", "title", HEADER, "a\nb\nc\nd\n\n \n", "a\nb\nc\nd\n\x01"] {
        assert_eq!(read(lyr), Err(Problem::NoLyrics), "{lyr:?}");
    }
}

#[test]
fn a_song_without_a_title_has_its_code() {
    let read = |lyr: &[u8]| read(music(QUARTER), lyr, &cur(&[0, 24]), None, "1001").unwrap();
    let song = read(b" \r\n\r\n\r\n\r\na");
    assert_eq!((song.title.as_str(), song.artist), ("1001", None));
}
