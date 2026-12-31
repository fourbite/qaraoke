use fastrand::Rng;
use midly::{MetaMessage, Smf};

use super::*;
use crate::test_files::{QUARTER, file};

/// One of each kind, with a running status, a long text and a long distance. The last tracks go on after their end mark,
/// with an offset that `midly` does not take: a frame and an hour too many. Takes how many of the 5 tracks are wanted.
fn every_kind(tracks: usize) -> Vec<u8> {
    let long = [b"\xFF\x01\x81\x48".as_slice(), &[b'a'; 200]].concat();
    let track: &[(u32, &[u8])] = &[
        (0, b"\xFF\x03\x05Piano"),
        (0, b"\xFF\x51\x03\x07\xA1\x23"),
        (0, b"\xFF\x59\x02\xFE\x01"),
        (0, b"\xFF\x54\x05\x57\x3B\x3B\x1C\x63"),
        (0, b"\xFF\x54\x04\xFF\xFF\xFF\xFF"),
        (0, &long),
        (0, &[0xC3, 12]),
        (127, &[0x93, 60, 100]),
        (128, &[64, 100]),
        (16_383, &[0xD3, 4]),
        (16_384, &[0xE3, 1, 65]),
        (2_097_152, &[0x83, 60, 0]),
        (0, b"\xF0\x03\x7E\x7F\xF7"),
        (0, &[0x83, 64, 0]),
        (0, b"\xF7\x01\xF8"),
        (3, b"\xFF\x2F\0"),
    ];
    let end: (u32, &[u8]) = (5, b"\xFF\x2F\0");
    let more: (u32, &[u8]) = (0, b"\xFF\x51\x03\x07\xA1\x23");
    let frame = [end, (0, b"\xFF\x54\x05\x40\0\0\x1D\0"), more];
    let hour = [end, (0, b"\xFF\x54\x05\x18\0\0\0\0"), more];
    let all = [track, &track[4..], &[end], &frame, &hour];
    file(1, QUARTER, &all[..tracks])
}

/// The events of each track that are played.
fn played(midi: &[u8]) -> Vec<Vec<(u64, TrackEventKind<'_>)>> {
    let tracks = midly::parse(midi).unwrap().1;
    tracks
        .map(|track| {
            let events = PlayedEvents::new(track.unwrap());
            events.collect::<Result<_, _>>().unwrap()
        })
        .collect()
}

/// The file with all of its events, by this code.
fn copy(midi: &[u8]) -> Result<Vec<u8>, Problem> {
    let (ticks, tracks) = open(midi).map_err(Problem::Midi)?;
    let tracks = tracks.map(|track| {
        let mut new = NewTrack::default();
        RawEvents::new(track).try_for_each(|event| new.push(event))?;
        Ok(new)
    });
    write(ticks, tracks.collect::<Result<_, _>>()?)
}

#[test]
fn a_file_is_written_as_midly_does() {
    // By itself, `midly` leaves out what comes after the offsets of the last two tracks.
    let midi = every_kind(3);
    let mut expected = Vec::new();
    let smf = Smf::parse(&midi).unwrap();
    smf.write_std(&mut expected).unwrap();
    assert_eq!(copy(&midi).unwrap(), expected);
}

#[test]
fn a_damaged_file_has_the_events_that_are_played() {
    let midi = every_kind(5);
    let mut compared = 0;
    for case in 0..5_000 {
        let mut random = Rng::with_seed(case);
        let mut midi = midi.clone();
        for _ in 0..random.usize(1..4) {
            // The header stays, so that every case says something about the tracks.
            let at = random.usize(14..=midi.len());
            match random.u8(..4) {
                0 => midi.truncate(at),
                1 if at < midi.len() => drop(midi.remove(at)),
                _ => midi
                    .iter_mut()
                    .skip(at)
                    .take(1)
                    .for_each(|byte| *byte = random.u8(..)),
            }
        }
        // A second header can come out of a change, and midly takes that for more of a problem.
        if midly::parse(&midi).is_err() {
            continue;
        }
        let mut expected = played(&midi);
        let Ok(copied) = copy(&midi) else {
            // Without its first events, a track can have a silence that is too long.
            continue;
        };
        for track in &mut expected {
            let end = TrackEventKind::Meta(MetaMessage::EndOfTrack);
            if !track.iter().any(|(_, kind)| *kind == end) {
                let last = track.last().map_or(0, |(tick, _)| *tick);
                track.push((last, end));
            }
        }
        assert_eq!(played(&copied), expected, "case {case}");
        compared += 1;
    }
    assert!(compared > 4_500, "only {compared}");
}

#[test]
fn a_track_goes_on_after_every_offset() {
    for hour in 0..=u8::MAX {
        for place in 1..5 {
            for number in 0..=u8::MAX {
                let mut offset = [hour, 0, 0, 0, 0];
                offset[place] = number;
                let event = [&b"\xFF\x54\x05"[..], &offset].concat();
                let midi = file(1, QUARTER, &[&[(7, &event), (3, b"\xFF\x2F\0")]]);
                let end = (10, TrackEventKind::Meta(MetaMessage::EndOfTrack));
                assert_eq!(played(&midi)[0].last(), Some(&end), "{offset:?}");
                let track = open(&midi).unwrap().1.next().unwrap();
                let ticks: Vec<_> = RawEvents::new(track).map(|event| event.tick).collect();
                assert_eq!(ticks, [7, 10], "{offset:?}");
            }
        }
    }
}

#[test]
fn a_header_that_cannot_be_used_is_a_problem() {
    let header = |format, division| open(&file(format, division, &[])).map(|(ticks, _)| ticks);
    assert_eq!(header(0, 1), Ok(1));
    assert_eq!(header(1, 0x7FFF), Ok(0x7FFF));
    assert_eq!(header(2, QUARTER), Err(MidiError::ManySongs));
    assert_eq!(header(1, 0), Err(MidiError::FrameTiming));
    assert_eq!(header(1, 0xE728), Err(MidiError::FrameTiming));
    for bytes in [
        &b""[..],
        b"la la la",
        b"MThd",
        b"MThd\0\0\0\x05\0\x01\0\x01\0",
    ] {
        assert_eq!(open(bytes).map(|(ticks, _)| ticks), Err(NO_HEADER));
    }
}

#[test]
fn a_file_in_a_wrapper_and_parts_that_are_no_tracks_are_read_past() {
    let midi = every_kind(5);
    let (header, tracks) = midi.split_at(14);
    let wrapped = [
        b"RIFF\0\0\0\0RMIDdata\0\0\0\0",
        header,
        b"XFIH\0\0\0\x02MT",
        tracks,
    ]
    .concat();
    assert_eq!(copy(&wrapped), copy(&midi));
}

#[test]
fn a_silence_that_does_not_fit_is_too_long() {
    let mut track = NewTrack::default();
    let longest = (1 << 28) - 1;
    assert_eq!(track.push(RawEvent::meta(longest, TEXT, b"")), Ok(()));
    let next = track.push(RawEvent::meta(2 * longest + 1, TEXT, b""));
    assert_eq!(next, Err(Problem::Midi(MidiError::TooLong)));
}

#[test]
fn a_file_has_up_to_65535_tracks() {
    let tracks = |count| (0..count).map(|_| NewTrack::default()).collect();
    assert_eq!(write(1, tracks(65_536)), Err(Problem::TooLarge));
    let bytes = write(1, tracks(65_535)).unwrap();
    assert_eq!(bytes[10..14], [0xFF, 0xFF, 0, 1]);
}
