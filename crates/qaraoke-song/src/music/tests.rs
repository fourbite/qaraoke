use super::*;
use crate::test_files::file;

const QUARTER: u16 = 480;

fn read(tracks: &[&[(u32, &[u8])]]) -> Music {
    Music::from_midi(&file(1, QUARTER, tracks)).unwrap()
}

fn messages(music: &Music) -> Vec<Message> {
    music.events().iter().map(|event| event.message).collect()
}

const NOTE: (u32, &[u8]) = (0, &[0x90, 60, 100]);
const NOTE_END: (u32, &[u8]) = (480, &[0x80, 60, 0]);
const END: (u32, &[u8]) = (0, &[0xFF, 0x2F, 0]);

fn controller(controller: u8, value: u8) -> Message {
    Message::Controller { controller, value }
}

#[test]
fn reads_every_message_with_its_channel() {
    let music = read(&[&[
        (0, &[0xC3, 25]),
        (0, &[0xB3, 7, 90]),
        (0, &[0xE3, 0x05, 0x41]),
        (0, &[0x93, 60, 100]),
        (0, &[0xA3, 60, 1]),
        (0, &[0xD3, 1]),
        // A note with no strength ends it.
        (0, &[0x93, 60, 0]),
        (0, &[0x83, 61, 0]),
    ]]);
    assert_eq!(
        messages(&music),
        [
            Message::Program(25),
            controller(7, 90),
            Message::PitchBend {
                fine: 5,
                coarse: 0x41
            },
            Message::NoteOn {
                note: 60,
                velocity: 100
            },
            Message::NoteOff { note: 60 },
            Message::NoteOff { note: 61 },
        ]
    );
    assert!(music.events().iter().all(|e| e.channel.number() == 4));
}

#[test]
fn channels_have_numbers_from_1_to_16() {
    assert_eq!(Channel::from_number(0), None);
    assert_eq!(Channel::from_number(17), None);
    assert_eq!(Channel::from_number(10), Some(Channel::DRUMS));
    let numbers: Vec<_> = Channel::all().map(Channel::number).collect();
    assert_eq!(numbers, (1..=16).collect::<Vec<_>>());
    let indexes: Vec<_> = Channel::all().map(Channel::index).collect();
    assert_eq!(indexes, (0..Channel::COUNT).collect::<Vec<_>>());
}

#[test]
fn tracks_become_one_list_in_time_order() {
    let music = read(&[
        &[(480, &[0x90, 1, 1]), (480, &[0x90, 3, 1])],
        &[(0, &[0x91, 0, 1]), (480, &[0x91, 2, 1])],
    ]);
    let events: Vec<_> = music
        .events()
        .iter()
        .map(|event| match event.message {
            Message::NoteOn { note, .. } => (event.time.as_millis(), note),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(events, [(0, 0), (500, 1), (500, 2), (1000, 3)]);
}

#[test]
fn time_follows_every_tempo_change() {
    let music = read(&[
        &[
            // 60 beats a minute after the first beat, then 240 after the third.
            (480, &[0xFF, 0x51, 3, 0x0F, 0x42, 0x40]),
            (960, &[0xFF, 0x51, 3, 0x03, 0xD0, 0x90]),
        ],
        &[NOTE, (1920, &[0x80, 60, 0])],
    ]);
    let at = |tick| music.time_at(tick).as_millis();
    assert_eq!(
        [at(0), at(480), at(720), at(1440), at(1920)],
        [0, 500, 1000, 2500, 2750]
    );
    assert_eq!(music.duration().as_millis(), 2750);
    assert_eq!(music.ticks_per_quarter(), QUARTER);
}

#[test]
fn a_track_goes_on_after_a_start_time_that_cannot_be_read() {
    let slow: (u32, &[u8]) = (0, b"\xFF\x51\x03\x0F\x42\x40");
    let starts: [&[u8]; 6] = [
        // Frame 29 is there at 29.97 frames in a second.
        b"\xFF\x54\x05\x40\0\0\x1D\0",
        b"\xFF\x54\x05\x18\0\0\0\0",
        b"\xFF\x54\x05\0\x3C\0\0\0",
        b"\xFF\x54\x05\0\0\x3C\0\0",
        b"\xFF\x54\x05\0\0\0\0\x64",
        b"\xFF\x54\x07\xFF\xFF\xFF\xFF\xFF\xFF\xFF",
    ];
    for start in starts {
        // The distances to both of them count.
        let music = read(&[&[(240, start), (240, start), slow, NOTE, NOTE_END, END]]);
        let times: Vec<_> = music.events().iter().map(|e| e.time.as_millis()).collect();
        assert_eq!(times, [500, 1500], "{start:?}");
    }
}

#[test]
fn a_track_still_ends_at_other_events_that_cannot_be_read() {
    let key = (0, &b"\xFF\x59\x01\0"[..]);
    let late = (480, &[0x90, 64, 100][..]);
    let music = read(&[&[NOTE, NOTE_END, key, late]]);
    assert_eq!(music.events().len(), 2);
}

#[test]
fn a_time_from_a_tick_gives_the_same_time_again() {
    // A quarter note of a microsecond has several ticks in most nanoseconds.
    for tempo in [[0x07, 0xA1, 0x23], [0, 0, 1], [0xFF; 3]] {
        let tempo = [&[0xFF, 0x51, 3][..], &tempo].concat();
        let music = read(&[&[NOTE, NOTE_END, (20, &tempo)]]);
        for tick in 0..2_000 {
            let time = music.time_at(tick);
            assert_eq!(
                music.time_at(music.tempo.tick_at(time)),
                time,
                "tick {tick}"
            );
        }
        // Later than any song, and still a number.
        assert!(music.tempo.tick_at(Duration::MAX) > 500);
    }
}

#[test]
fn time_that_stands_still_has_no_later_tick() {
    let music = read(&[&[NOTE, NOTE_END, (20, &[0xFF, 0x51, 3, 0, 0, 0])]]);
    let end = music.time_at(500);
    assert_eq!(music.time_at(9_000), end);
    assert_eq!(music.tempo.tick_at(end + Duration::from_secs(1)), 500);
}

#[test]
fn the_song_ends_with_its_last_note() {
    let music = read(&[&[
        NOTE,
        NOTE_END,
        (48_000, &[0xB0, 7, 0]),
        (48_000, &[0xFF, 0x2F, 0]),
    ]]);
    assert_eq!(music.duration().as_millis(), 500);
    assert_eq!(music.events().len(), 2);
}

#[test]
fn refuses_what_it_cannot_play() {
    let error = |bytes: &[u8]| Music::from_midi(bytes).unwrap_err();
    let track: &[(u32, &[u8])] = &[NOTE, NOTE_END];

    assert!(matches!(error(b""), MidiError::NotMidi(_)));
    assert!(matches!(error(b"not a song at all"), MidiError::NotMidi(_)));
    assert_eq!(error(&file(2, QUARTER, &[track])), MidiError::ManySongs);
    // 25 frames a second with 40 parts, a rate that does not exist, then no ticks at all.
    assert_eq!(error(&file(1, 0xE728, &[track])), MidiError::FrameTiming);
    assert_eq!(error(&file(1, 0x8000, &[track])), MidiError::FrameTiming);
    assert_eq!(error(&file(1, 0, &[track])), MidiError::FrameTiming);
    assert_eq!(error(&file(1, QUARTER, &[])), MidiError::NoNotes);
    assert_eq!(
        error(&file(1, QUARTER, &[&[(0, &[0xC0, 1])]])),
        MidiError::NoNotes
    );
}

#[test]
fn finds_frame_timing_in_every_header() {
    let song = file(1, QUARTER, &[&[NOTE, NOTE_END]]);
    let frames = file(1, 0x8000, &[]);
    let after_the_song = [&song[..], &frames].concat();
    assert_eq!(
        Music::from_midi(&after_the_song),
        Err(MidiError::FrameTiming)
    );

    // A MIDI file inside a RIFF file, after a chunk that only looks like one.
    let riff = |data: &[u8]| {
        let chunk =
            |name: &[u8], body: &[u8]| [name, &(body.len() as u32).to_le_bytes(), body].concat();
        let decoy = chunk(b"note", &file(1, QUARTER, &[]));
        let body = [&b"RMID"[..], &decoy, &chunk(b"data", data)].concat();
        Music::from_midi(&chunk(b"RIFF", &body))
    };
    assert_eq!(riff(&song), Music::from_midi(&song));
    assert_eq!(riff(&frames), Err(MidiError::FrameTiming));
}

#[test]
fn refuses_what_is_too_big() {
    let mut bytes = file(1, QUARTER, &[&[NOTE, NOTE_END]]);
    bytes.resize(MAX_BYTES, 0);
    assert!(Music::from_midi(&bytes).is_ok());
    bytes.push(0);
    assert_eq!(Music::from_midi(&bytes), Err(MidiError::TooLarge));

    let events = |count| {
        let track = vec![(0, &[0x90, 60, 1][..]); count];
        Music::from_midi(&file(1, QUARTER, &[&track]))
    };
    assert_eq!(events(MAX_EVENTS).unwrap().events().len(), MAX_EVENTS);
    assert_eq!(events(MAX_EVENTS + 1), Err(MidiError::TooLarge));

    // One tick a beat, half a second each: a day is 172,800 of them.
    let long = |ticks| Music::from_midi(&file(1, 1, &[&[NOTE, (ticks, &[0x80, 60, 0])]]));
    assert_eq!(long(172_800).unwrap().duration(), MAX_LENGTH);
    assert_eq!(long(172_801), Err(MidiError::TooLong));

    // The slowest tempo and the longest waits do not overflow.
    let wait: (u32, &[u8]) = (0x0FFF_FFFF, &[0x80, 60, 0]);
    let mut track = vec![(0, &[0xFF, 0x51, 3, 0xFF, 0xFF, 0xFF][..]), NOTE];
    track.extend([wait; 1000]);
    assert_eq!(
        Music::from_midi(&file(1, 1, &[&track])),
        Err(MidiError::TooLong)
    );
}

#[test]
fn broken_files_never_panic() {
    let whole = file(
        1,
        QUARTER,
        &[
            &[(0, &[0xFF, 0x51, 3, 7, 0xA1, 0x20]), NOTE, NOTE_END],
            &[(0, &[0xC1, 5]), (10, &[0xF0, 2, 1, 0xF7]), NOTE],
        ],
    );
    for end in 0..whole.len() {
        let _ = Music::from_midi(&whole[..end]);
    }
    for at in 0..whole.len() {
        for value in [0, 1, 0x7F, 0x80, 0xFF] {
            let mut bytes = whole.clone();
            bytes[at] = value;
            let _ = Music::from_midi(&bytes);
        }
    }
}

#[test]
fn a_file_without_its_end_is_refused() {
    let track: &[(u32, &[u8])] = &[NOTE, NOTE_END];
    let whole = file(1, QUARTER, &[track, track]);
    // The header takes 14 bytes.
    let first_track_end = 14 + (whole.len() - 14) / 2;
    for end in 0..whole.len() {
        let result = Music::from_midi(&whole[..end]);
        let is_expected = match end {
            0..14 => matches!(result, Err(MidiError::NotMidi(_))),
            14 => result == Err(MidiError::NoNotes),
            _ if end == first_track_end => result == Ok(read(&[track])),
            _ => result == Err(MidiError::CutOff),
        };
        assert!(is_expected, "{end} bytes: {result:?}");
    }

    // Other chunks do not count as tracks, and what follows the last track does not matter.
    let more = |bytes: &[u8]| {
        let (header, tracks) = whole.split_at(14);
        [header, b"XFIH\0\0\0\x02ab", tracks, bytes].concat()
    };
    assert_eq!(Music::from_midi(&more(b"\0\0")), Music::from_midi(&whole));
    let cut = &more(b"")[..whole.len()];
    assert_eq!(Music::from_midi(cut), Err(MidiError::CutOff));
}

#[test]
fn a_file_can_have_fewer_tracks_than_it_says() {
    let track: &[(u32, &[u8])] = &[NOTE, NOTE_END, END];
    let mut bytes = file(1, QUARTER, &[track, track]);
    // The number of tracks.
    bytes[11] = 3;
    assert_eq!(Music::from_midi(&bytes), Ok(read(&[track, track])));
}

#[test]
fn the_last_track_can_be_shorter_than_it_says_when_its_end_mark_is_there() {
    // Makes the length of a track one byte too long.
    let stretch = |mut bytes: Vec<u8>, track_start: usize| {
        bytes[track_start + 7] += 1;
        Music::from_midi(&bytes)
    };
    let track: &[(u32, &[u8])] = &[NOTE, NOTE_END, END];
    let whole = file(1, QUARTER, &[track, track]);
    let second = 14 + (whole.len() - 14) / 2;
    assert_eq!(stretch(whole.clone(), second), Music::from_midi(&whole));

    let open = file(1, QUARTER, &[track, &[NOTE, NOTE_END]]);
    assert_eq!(stretch(open, second), Err(MidiError::CutOff));

    // Only a track has an end mark.
    let mut other = whole.clone();
    other[second..second + 4].copy_from_slice(b"XFIH");
    assert_eq!(stretch(other, second), Err(MidiError::CutOff));

    // A track that runs over the ones after it has lost them.
    let mut swallowed = whole;
    swallowed[14 + 4] = 1;
    assert_eq!(Music::from_midi(&swallowed), Err(MidiError::CutOff));
}

#[test]
fn errors_say_what_is_wrong() {
    let errors = [
        (MidiError::TooLarge, "the file is too large for a song"),
        (MidiError::TooLong, "the song is longer than a day"),
        (MidiError::CutOff, "the end of the file is missing"),
        (
            MidiError::NotMidi("no header"),
            "not a readable MIDI file: no header",
        ),
        (
            MidiError::FrameTiming,
            "the file is timed in frames per second, not in beats",
        ),
        (
            MidiError::ManySongs,
            "the file holds several separate songs",
        ),
        (MidiError::NoNotes, "the file has no notes"),
    ];
    for (error, text) in errors {
        assert_eq!(error.to_string(), text);
    }
}

#[test]
fn notes_have_a_start_and_an_end() {
    let events: &[(u32, &[u8])] = &[
        (0, &[0x80, 60, 0]),
        (10, &[0x90, 60, 100]),
        (10, &[0x91, 61, 100]),
        (10, &[0x90, 64, 100]),
        (10, &[0x80, 60, 0]),
        // Ended already, and one that starts again before its end.
        (10, &[0x80, 60, 0]),
        (10, &[0x90, 64, 100]),
        (10, &[0x80, 64, 0]),
    ];
    // One tick is a millisecond.
    let music = Music::from_midi(&file(0, 500, &[events])).unwrap();
    let notes = |number| {
        let notes = music.notes(Channel::from_number(number).unwrap());
        let ms = |note: &Note| (note.pitch, note.start.as_millis(), note.end.as_millis());
        notes.iter().map(ms).collect::<Vec<_>>()
    };
    assert_eq!(notes(1), [(60, 10, 40), (64, 30, 30), (64, 60, 70)]);
    assert_eq!(notes(2), [(61, 20, 20)]);
    assert_eq!(notes(3), []);
}

/// The bar, the beat in it, and when it starts and ends in milliseconds.
fn beat_at(music: &Music, at: u64) -> (u32, u32, u128, u128) {
    let beat = music.beat_at(Duration::from_millis(at));
    let [start, end] = [beat.start, beat.end].map(|time| time.as_millis());
    (beat.bar, beat.beat, start, end)
}

#[test]
fn without_a_time_signature_a_bar_has_four_quarters() {
    let music = read(&[&[NOTE, NOTE_END, END]]);
    assert_eq!(beat_at(&music, 0), (0, 0, 0, 500));
    assert_eq!(beat_at(&music, 498), (0, 0, 0, 500));
    assert_eq!(beat_at(&music, 500), (0, 1, 500, 1000));
    assert_eq!(beat_at(&music, 1999), (0, 3, 1500, 2000));
    // They go on after the last note.
    assert_eq!(beat_at(&music, 60_000), (30, 0, 60_000, 60_500));
}

#[test]
fn beats_follow_the_time_signature_and_the_tempo() {
    let music = read(&[&[
        (0, &[0xFF, 0x58, 4, 3, 2, 24, 8]),
        NOTE,
        // In the middle of the second bar: six eighths, and twice as fast.
        (4 * 480, &[0xFF, 0x58, 4, 6, 3, 24, 8]),
        (0, &[0xFF, 0x51, 3, 0x03, 0xD0, 0x90]),
        NOTE_END,
        END,
    ]]);
    assert_eq!(beat_at(&music, 1000), (0, 2, 1000, 1500));
    assert_eq!(beat_at(&music, 1500), (1, 0, 1500, 2000));
    assert_eq!(beat_at(&music, 2000), (2, 0, 2000, 2125));
    assert_eq!(beat_at(&music, 2625), (2, 5, 2625, 2750));
    assert_eq!(beat_at(&music, 2750), (3, 0, 2750, 2875));
}

#[test]
fn a_beat_ends_where_the_next_time_signature_begins() {
    let music = read(&[&[
        NOTE,
        // In the middle of the third beat.
        (2 * 480 + 240, &[0xFF, 0x58, 4, 3, 2, 24, 8]),
        NOTE_END,
        END,
    ]]);
    assert_eq!(beat_at(&music, 600), (0, 1, 500, 1000));
    assert_eq!(beat_at(&music, 1100), (0, 2, 1000, 1250));
    assert_eq!(beat_at(&music, 1250), (1, 0, 1250, 1750));
}

#[test]
fn a_time_signature_that_makes_no_sense_still_has_beats() {
    for (beats, part) in [(0, 2), (0, 255), (255, 255), (4, 64)] {
        let signature = [0xFF, 0x58, 4, beats, part, 24, 8];
        let music = read(&[&[(0, &signature), (100, &signature), NOTE, NOTE_END, END]]);
        for at in [0, 104, 777, 86_400_000] {
            let beat = music.beat_at(Duration::from_millis(at));
            assert!(beat.start < beat.end, "{beats}/{part} at {at}: {beat:?}");
        }
    }
}
