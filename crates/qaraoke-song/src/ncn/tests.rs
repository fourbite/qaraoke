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
fn the_end_mark_can_be_one_or_two_bytes() {
    let lyr = windows_874(&format!("{HEADER}abc"));
    let read = |cur: &[u8]| read(music(QUARTER), &lyr, cur, None, "");
    let too_few = [0, 0, 24, 0, 48, 0];
    assert_eq!(read(&too_few), Err(Problem::CutOff(Part::Times)));
    assert!(read(&[&too_few[..], b"\xFF"].concat()).is_ok());
    let marked = read(&[&too_few[..], b"\xFF\xFF\x99\x99"].concat()).unwrap();
    assert_eq!(lines(&marked), [[("a", 500), ("b", 1000), ("c", 1000)]]);
    // Without the mark, but with a number for every letter.
    assert!(read(&[0, 0, 24, 0, 48, 0, 72, 0]).is_ok());
}

#[test]
fn times_that_are_cut_off_are_refused() {
    let lyr = windows_874(&format!("{HEADER}abcd"));
    let whole = cur(&[0, 24, 48, 72, 96]);
    for end in 0..whole.len() - 1 {
        let error = read(music(QUARTER), &lyr, &whole[..end], None, "").unwrap_err();
        assert_eq!(error, Problem::CutOff(Part::Times), "{end} bytes");
    }
    // No number at all to use again.
    assert_eq!(
        read(music(QUARTER), &lyr, b"\xFF", None, ""),
        Err(Problem::CutOff(Part::Times))
    );
}

#[test]
fn times_that_are_far_too_few_are_refused_with_their_end_mark() {
    let cut_off = Err(Problem::CutOff(Part::Times));
    assert_eq!(read_words(&"la\r\n".repeat(100), &[0, 24]), cut_off);
    // Twelve are needed, so a quarter is three.
    let numbers: Vec<u16> = (0..12).collect();
    let missing = |missing: usize| read_words(&"a".repeat(11), &numbers[missing..]);
    assert!(missing(3).is_ok());
    assert_eq!(missing(4), cut_off);
}

#[test]
fn words_that_are_cut_off_are_refused() {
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
