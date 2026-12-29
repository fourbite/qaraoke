use super::*;
use crate::sounds::midi;

/// Start, length and note.
type Played = (u32, u32, u8);

/// Reads the notes of each channel as a song.
fn song(channels: &[(u8, &[Played])]) -> Music {
    // Neither a setting nor an end without a start is a note.
    let mut bytes = vec![(0, [0xB3, 7, 100]), (0, [0x83, 1, 0])];
    for (number, notes) in channels {
        for (start, length, note) in *notes {
            bytes.push((*start, [0x90 + number - 1, *note, 100]));
            bytes.push((start + length, [0x80 + number - 1, *note, 0]));
        }
    }
    let events: Vec<_> = bytes.iter().map(|(tick, b)| (*tick, &b[..])).collect();
    Music::from_midi(&midi(&events)).unwrap()
}

fn times(times: &[u64]) -> Vec<Duration> {
    times.iter().copied().map(Duration::from_millis).collect()
}

fn guess(song: &Music, syllables: &[u64]) -> Option<u8> {
    guess_melody(song, &times(syllables)).map(Channel::number)
}

const SYLLABLES: [u64; 8] = [1000, 1400, 1900, 2300, 3000, 3300, 3700, 4500];

/// Close to the syllables, with small slurs.
const MELODY: [Played; 8] = [
    (1010, 420, 67),
    (1390, 400, 69),
    (1930, 350, 71),
    (2280, 600, 72),
    (3000, 300, 71),
    (3320, 400, 69),
    (3700, 500, 67),
    (4470, 900, 64),
];

/// A steady bass, chords on the beat, and drums that hit every syllable.
fn band() -> Vec<(u8, Vec<Played>)> {
    let bass = (0..20).map(|i| (i * 250, 200, 36)).collect();
    let chords = (0..5)
        .flat_map(|i| [60, 64, 67].map(|note| (i * 1000, 900, note)))
        .collect();
    let drums = SYLLABLES.map(|at| (at as u32, 50, 38)).to_vec();
    vec![(2, bass), (3, chords), (10, drums)]
}

fn with_band(melody: &[(u8, &[Played])]) -> Music {
    let band = band();
    let mut channels: Vec<_> = band.iter().map(|(n, notes)| (*n, &notes[..])).collect();
    channels.extend(melody);
    song(&channels)
}

#[test]
fn finds_the_channel_that_follows_the_words() {
    for channel in [1, 4, 16] {
        let song = with_band(&[(channel, &MELODY)]);
        assert_eq!(guess(&song, &SYLLABLES), Some(channel));
    }
}

#[test]
fn the_order_of_the_syllables_does_not_matter() {
    let mut syllables = SYLLABLES;
    syllables.reverse();
    let song = with_band(&[(5, &MELODY)]);
    assert_eq!(guess(&song, &syllables), Some(5));
}

#[test]
fn one_voice_is_better_than_two() {
    let two =
        MELODY.map(|(start, length, note)| [(start, length, note), (start, length, note - 4)]);
    let song = with_band(&[(4, two.as_flattened()), (5, &MELODY)]);
    assert_eq!(guess(&song, &SYLLABLES), Some(5));
}

#[test]
fn the_first_of_two_equal_channels_wins() {
    let song = with_band(&[(4, &MELODY), (5, &MELODY)]);
    assert_eq!(guess(&song, &SYLLABLES), Some(4));
}

#[test]
fn says_so_when_there_is_no_melody() {
    assert_eq!(guess(&with_band(&[]), &SYLLABLES), None);
    assert_eq!(guess(&with_band(&[(4, &MELODY)]), &[]), None);
}

#[test]
fn a_note_is_near_up_to_a_limit() {
    let syllables = times(&[1000, 2000]);
    let near = |ms| is_near(&syllables, Duration::from_millis(ms));
    assert_eq!(
        [near(919), near(920), near(1080), near(1081)],
        [false, true, true, false]
    );
    assert_eq!([near(1920), near(2080), near(2081)], [true, true, false]);
}

#[test]
fn notes_may_slur_but_not_sound_together() {
    let note = |start, end| Note {
        pitch: 60,
        start: Duration::from_millis(start),
        end: Duration::from_millis(end),
    };
    assert!(!overlap(note(0, 160), note(100, 200)));
    assert!(overlap(note(0, 161), note(100, 200)));
    assert!(overlap(note(0, 10), note(59, 200)));
    assert!(!overlap(note(0, 10), note(60, 200)));
}

#[test]
fn a_score_is_the_share_that_fits() {
    let note = |start: u64| Note {
        pitch: 60,
        start: Duration::from_millis(start),
        end: Duration::from_millis(start + 100),
    };
    let syllables = times(&[0, 1000, 2000, 3000]);
    let rounded = |notes: &[Note]| (score(notes, &syllables) * 100.0).round();
    assert_eq!(
        rounded(&[note(0), note(1000), note(2000), note(3000)]),
        100.0
    );
    // Half of the syllables and all of the notes.
    assert_eq!(rounded(&[note(0), note(1000)]), 67.0);
    // The same, with one of two notes on top of the other.
    assert_eq!(rounded(&[note(0), note(0)]), 20.0);
    assert_eq!(rounded(&[note(500)]), 0.0);
    assert_eq!(rounded(&[]), 0.0);
}
