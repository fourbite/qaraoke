use super::*;
use crate::test_files::{LYRIC, QUARTER, TEXT, TRACK_NAME, Text, lines, song, windows_874};

fn read_tracks(tracks: &[&[Text]]) -> Result<Song, Problem> {
    read(&song(QUARTER, tracks), None, "file name")
}

const WORDS: Text = (0, TRACK_NAME, b"Words");

/// The text of each line.
fn text(tracks: &[&[Text]]) -> Vec<String> {
    let song = read_tracks(tracks).unwrap();
    song.lyrics.iter().map(|l| l.text().to_owned()).collect()
}

#[test]
fn reads_names_and_timed_lines() {
    let hello = windows_874("สวัส");
    let song = read_tracks(&[&[
        WORDS,
        (0, TEXT, b"@KMIDI KARAOKE FILE"),
        (0, TEXT, b"@V0100"),
        (0, TEXT, &windows_874("@Tเพลง")),
        (0, TEXT, b"@T "),
        (0, TEXT, &windows_874("@Tนักร้อง")),
        (0, TEXT, b"@Tsomeone else"),
        (100, TEXT, &[b"\\", &hello[..]].concat()),
        (300, TEXT, &windows_874("ดี")),
        (600, TEXT, b"/la "),
        (700, TEXT, b"la"),
        (800, TEXT, b"@Ithe end"),
    ]])
    .unwrap();
    assert_eq!(song.title, "เพลง");
    assert_eq!(song.artist.as_deref(), Some("นักร้อง"));
    assert_eq!(song.code, None);
    assert_eq!(song.encoding, Encoding::Windows874);
    assert_eq!(
        lines(&song),
        [
            vec![("ส", 100), ("วั", 100), ("ส", 100), ("ดี", 300)],
            vec![("l", 600), ("a", 600), (" ", 600), ("l", 700), ("a", 700)],
        ]
    );
    assert_eq!(song.music.duration().as_millis(), 10_000);
}

#[test]
fn a_song_without_a_title_has_the_name_of_its_file() {
    let song = read_tracks(&[&[WORDS, (0, TEXT, b"@T"), (1, TEXT, b"la")]]).unwrap();
    assert_eq!((song.title.as_str(), song.artist), ("file name", None));
}

#[test]
fn the_words_track_goes_first() {
    let lyrics: &[Text] = &[(1, LYRIC, b"lyric"), (2, LYRIC, b"s")];
    let more: &[Text] = &[(1, TEXT, b"a"), (2, TEXT, b"b"), (3, TEXT, b"c")];
    let words: &[Text] = &[(0, TRACK_NAME, b"WORDS "), (1, TEXT, b"words")];
    assert_eq!(text(&[lyrics, more, words]), ["words"]);
}

#[test]
fn without_words_the_lyric_events_win_a_tie() {
    let text_events: &[Text] = &[(0, TEXT, b"by me"), (1, TEXT, b"a"), (2, TEXT, b"b")];
    let lyrics: &[Text] = &[(1, LYRIC, b"lyric"), (2, LYRIC, b"s")];
    assert_eq!(text(&[text_events, lyrics]), ["lyrics"]);

    // A track with the right name and nothing to sing in it does not count.
    for empty in [&b"@Knothing"[..], b" \r\n"] {
        let words: &[Text] = &[WORDS, (0, TEXT, b"\\"), (5, TEXT, empty)];
        assert_eq!(text(&[words, text_events, lyrics]), ["lyrics"]);
    }
}

#[test]
fn without_words_the_kind_with_more_timed_text_counts() {
    let words: &[Text] = &[(0, TEXT, b"by me"), (1, TEXT, b"la"), (2, TEXT, b"la")];
    let stray: &[Text] = &[(1, LYRIC, b"x")];
    assert_eq!(text(&[stray, words]), ["lala"]);
    // Also when both are in one track.
    assert_eq!(text(&[&[words, &[(3, LYRIC, b"x")]].concat()]), ["lala"]);
}

#[test]
fn one_track_gives_the_words() {
    let short: &[Text] = &[(1, LYRIC, b"short")];
    let first: &[Text] = &[(1, LYRIC, b"fir"), (2, LYRIC, b"st")];
    let copy: &[Text] = &[(1, LYRIC, b"co"), (2, LYRIC, b"py")];
    assert_eq!(text(&[short, first, copy]), ["first"]);
}

#[test]
fn the_last_choice_is_the_track_with_the_most_timed_text() {
    let comments: &[Text] = &[(0, TEXT, b"a"), (0, TEXT, b"b"), (0, TEXT, b"c")];
    let words: &[Text] = &[(0, TEXT, b"made by me"), (1, TEXT, b"la"), (2, TEXT, b"la")];
    assert_eq!(text(&[comments, words]), ["lala"]);
}

#[test]
fn a_song_without_words_is_refused() {
    for tracks in [
        &[][..],
        &[&[WORDS, (0, TEXT, b"only a comment")][..]],
        &[&[WORDS, (5, TEXT, b"@Tonly a title")]],
        // Something is there, but none of it shows.
        &[&[WORDS, (5, TEXT, b"\\\x01")]],
    ] {
        assert_eq!(read_tracks(tracks), Err(Problem::NoLyrics));
    }
}

#[test]
fn a_line_ends_at_every_kind_of_break() {
    let song = read_tracks(&[&[
        (1, LYRIC, b"a"),
        (2, LYRIC, b"\r"),
        (3, LYRIC, b"b\n"),
        (4, LYRIC, b"c\r\nd"),
        (5, LYRIC, b"/e"),
        (6, LYRIC, b"\\f"),
    ]])
    .unwrap();
    assert_eq!(
        lines(&song),
        [
            [("a", 1)],
            [("b", 3)],
            [("c", 4)],
            [("d", 4)],
            [("e", 5)],
            [("f", 6)]
        ]
    );
}

#[test]
fn a_letter_can_be_split_over_two_events() {
    let song = read_tracks(&[&[
        WORDS,
        (1, TEXT, b"\xE0"),
        (2, TEXT, b"\xB8\x81"),
        (3, TEXT, "ข".as_bytes()),
    ]])
    .unwrap();
    assert_eq!(song.encoding, Encoding::Utf8);
    assert_eq!(lines(&song), [[("ก", 2), ("ข", 3)]]);
}

#[test]
fn half_a_letter_does_not_join_two_lines() {
    let tracks: &[&[Text]] = &[&[WORDS, (1, TEXT, b"a\xE0\xB8"), (2, TEXT, b"/b")]];
    let song = read(&song(QUARTER, tracks), Some(Encoding::Utf8), "").unwrap();
    assert_eq!(lines(&song), [[("a", 1)], [("b", 2)]]);
}

#[test]
fn the_encoding_comes_from_the_words() {
    let thai = "รัก".as_bytes();
    let half_title: Text = (0, TEXT, b"@T\xE0\xB8");
    let song = read_tracks(&[&[WORDS, half_title, (0, TEXT, b"@Tab"), (1, TEXT, thai)]]).unwrap();
    assert_eq!(song.encoding, Encoding::Utf8);

    // Words in English say nothing about a title in Thai.
    let title = windows_874("@Tรัก");
    let song = read_tracks(&[&[WORDS, (0, TEXT, &title), (1, TEXT, b"love")]]).unwrap();
    assert_eq!(song.title, "รัก");
}

#[test]
fn the_caller_can_force_an_encoding() {
    let tracks: &[&[Text]] = &[&[WORDS, (1, TEXT, "ก".as_bytes())]];
    let read = |encoding| read(&song(QUARTER, tracks), encoding, "").unwrap();
    assert_eq!(read(None).lyrics[0].text(), "ก");
    let forced = read(Some(Encoding::Windows874));
    assert_eq!(forced.encoding, Encoding::Windows874);
    assert_ne!(forced.lyrics[0].text(), "ก");
}

#[test]
fn a_file_that_is_cut_off_is_refused() {
    let whole = song(QUARTER, &[&[WORDS, (1, TEXT, b"la"), (2, TEXT, b"la")]]);
    // The first track is the music, and it can be played without the rest.
    let words_start = whole.windows(4).rposition(|w| w == b"MTrk").unwrap();
    for end in 0..whole.len() {
        let error = read(&whole[..end], None, "").unwrap_err();
        let is_expected = if end == words_start {
            error == Problem::NoLyrics
        } else {
            matches!(error, Problem::Midi(_))
        };
        assert!(is_expected, "{end} bytes: {error}");
    }
}

#[test]
fn a_text_with_a_wrong_length_is_refused() {
    let mut bytes = song(QUARTER, &[&[WORDS, (1, TEXT, b"one"), (2, TEXT, b"two")]]);
    let at = bytes.windows(3).position(|w| w == b"one").unwrap();
    bytes[at - 1] = 0x7F;
    assert_eq!(read(&bytes, None, ""), Err(Problem::CutOff(Part::Words)));
}

#[test]
fn too_many_words_are_refused() {
    let read_size = |size: usize| {
        let long = vec![b'a'; 16_000];
        let mut texts: Vec<Text> = vec![(1, TEXT, &long); size / long.len()];
        texts.push((1, TEXT, &long[..size % long.len()]));
        read_tracks(&[&texts])
    };
    assert!(read_size(MAX_LYRIC_BYTES).is_ok());
    assert_eq!(read_size(MAX_LYRIC_BYTES + 1), Err(Problem::TooLarge));
}
