//! Reads broken files made at random. A song or an error is fine, a panic or a hang is not.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use fastrand::Rng;

use crate::{
    Channel, Encoding, MidiError, Music, NewKar, Problem, Song, TappedLyrics, follow_melody, kar,
    ncn,
    test_files::{LYRIC, QUARTER, TEXT, TRACK_NAME, cur, lines, song, windows_874},
};

const TIME: Duration = Duration::from_secs(2);

#[test]
fn random_files_never_panic() {
    let start = Instant::now();
    let mut songs = 0;
    // Each case depends on its number only, so that a failure can be repeated.
    let mut case = 0;
    while start.elapsed() < TIME {
        let result = std::panic::catch_unwind(|| read_case(case));
        songs += result.unwrap_or_else(|_| panic!("case {case} failed"));
        case += 1;
    }
    // Most of the changes are small, so that the readers get past the first check.
    assert!(songs > case / 10, "only {songs} songs in {case} cases");
}

/// Gives how many songs could be read.
fn read_case(case: u64) -> u64 {
    let mut random = Rng::with_seed(case);
    let words = windows_874("ที่นี่\r\nน้ำ la la\r\n\r\nก๋วยเตี๋ยว");
    let kind = if random.bool() { TEXT } else { LYRIC };
    let texts: Vec<_> = words
        .chunks(3)
        .zip((10..).step_by(70))
        .map(|(text, tick)| (tick, kind, text))
        .collect();
    let title = [(0, TRACK_NAME, &b"Words"[..]), (0, TEXT, b"@Ta title")];
    let midi = song(QUARTER, &[&[&title[..], &texts].concat()]);
    let lyr = [b"Title\r\nArtist\r\nC\r\n\r\n", &words[..]].concat();
    let numbers: Vec<u16> = (0..words.len() as u16).map(|n| n * 9).collect();

    let encodings = [None, Some(Encoding::Utf8), Some(Encoding::Windows874)];
    let encoding = random.choice(encodings).flatten();
    let midi = damage(midi, &mut random);
    let kar = kar::read(&midi, encoding, "name").ok();
    let ncn = Music::from_midi(&midi).ok().and_then(|music| {
        let lyr = damage(lyr, &mut random);
        let cur = damage(cur(&numbers), &mut random);
        ncn::read(music, &lyr, &cur, encoding, "1001").ok()
    });
    [kar, ncn]
        .iter()
        .flatten()
        .inspect(|song| {
            check(song);
            check_saved(song, &midi);
            check_corrected(song);
        })
        .count() as u64
}

fn damage(mut bytes: Vec<u8>, random: &mut Rng) -> Vec<u8> {
    for _ in 0..random.usize(..4) {
        let at = random.usize(..=bytes.len());
        let length = random.usize(..20).min(bytes.len() - at);
        match random.u8(..8) {
            0 => bytes.truncate(at),
            1 => drop(bytes.drain(at..at + length)),
            2 => bytes.extend_from_within(at..at + length),
            3 => random.fill(&mut bytes[at..at + length]),
            _ => {
                if let Some(byte) = bytes.get_mut(at) {
                    *byte = random.u8(..);
                }
            }
        }
    }
    bytes
}

/// What the stage counts on.
fn check(song: &Song) {
    assert!(!song.lyrics.is_empty());
    for line in &song.lyrics {
        let mut end = 0;
        for character in line.characters() {
            assert_eq!(character.bytes.start, end);
            end = character.bytes.end;
        }
        assert_eq!(end, line.text().len());
        assert!(line.characters().is_sorted_by_key(|c| c.start));
        assert!((1..=120).contains(&line.characters().len()));
    }
    assert!(song.lyrics.is_sorted_by_key(|line| line.first_start()));

    for melody in [None, Channel::from_number(1)] {
        let mut lyrics = song.lyrics.clone();
        follow_melody(&mut lyrics, &song.music, melody);
        for line in &lyrics {
            let characters = line.characters();
            assert!(characters.is_sorted_by_key(|c| c.reached));
            for c in characters {
                assert!(c.reached >= c.start && c.reached <= c.start + Duration::from_secs(1));
            }
            for pair in characters.windows(2) {
                assert!(pair[0].reached <= pair[1].start || pair[0].start == pair[1].start);
            }
        }
    }
}

/// A song that is saved as a `.kar` file reads back the same.
fn check_saved(song: &Song, midi: &[u8]) {
    let new = NewKar {
        music: Path::new(""),
        title: &song.title,
        artist: song.artist.as_deref(),
        language: None,
        lyrics: &song.lyrics,
    };
    let latest = song.lyrics[song.lyrics.len() - 1].last_start();
    let saved = match new.bytes(midi, &song.music, &song.title) {
        Ok(bytes) => kar::read(&bytes, None, "").unwrap(),
        // Such words are comments in a `.kar` file.
        Err(Problem::NoLyrics) if latest.is_zero() => return,
        // A distance was broken, and no single one is long enough for all that silence.
        Err(Problem::Midi(MidiError::TooLong)) if has_long_track(midi) => return,
        Err(problem) => panic!("not saved: {problem}"),
    };
    assert_eq!((&saved.title, &saved.artist), (&song.title, &song.artist));
    assert_eq!(saved.music, song.music);
    assert_eq!(lines(&saved), lines(song));
}

/// Every song can be opened to correct it, and that work can be kept.
fn check_corrected(song: &Song) {
    let words = TappedLyrics::from_lines(&song.lyrics);
    assert!(words.words().lines().is_empty() || words.is_done());
    let again = TappedLyrics::from_saved(&words.to_saved());
    assert_eq!(again.words().lines(), words.words().lines());
    for line in 0..words.words().lines().len() {
        assert_eq!(again.times(line), words.times(line));
    }
}

/// Whether a track has more ticks than fit between two events.
fn has_long_track(midi: &[u8]) -> bool {
    let tracks = midly::Smf::parse(midi).unwrap().tracks;
    tracks.iter().any(|track| {
        let ticks = track.iter().map(|event| u64::from(event.delta.as_int()));
        ticks.sum::<u64>() >= 1 << 28
    })
}
