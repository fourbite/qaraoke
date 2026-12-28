//! Song files made for the tests.

use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

/// Ticks in a quarter note: with the usual tempo, one tick is a millisecond.
pub const QUARTER: u16 = 500;

/// Bytes of a file with these tracks. Each event has its distance in ticks and its raw bytes.
pub fn file(format: u16, division: u16, tracks: &[&[(u32, &[u8])]]) -> Vec<u8> {
    let mut bytes = b"MThd\0\0\0\x06".to_vec();
    for number in [format, tracks.len() as u16, division] {
        bytes.extend(number.to_be_bytes());
    }
    for track in tracks {
        let mut body = Vec::new();
        for (distance, event) in *track {
            for shift in [21, 14, 7] {
                body.push((distance >> shift) as u8 | 0x80);
            }
            body.push(*distance as u8 & 0x7F);
            body.extend(*event);
        }
        bytes.extend(b"MTrk");
        bytes.extend((body.len() as u32).to_be_bytes());
        bytes.extend(body);
    }
    bytes
}

pub const TRACK_NAME: u8 = 3;
pub const TEXT: u8 = 1;
pub const LYRIC: u8 = 5;

/// A text of a track: its tick, its kind and its bytes.
pub type Text<'a> = (u32, u8, &'a [u8]);

/// A MIDI file with one track of notes, and one for each list of texts.
pub fn song(division: u16, tracks: &[&[Text]]) -> Vec<u8> {
    let texts: Vec<Vec<(u32, Vec<u8>)>> = tracks
        .iter()
        .map(|track| {
            let mut last = 0;
            let mut events = Vec::new();
            for (tick, kind, text) in *track {
                let length = [(text.len() >> 7) as u8 | 0x80, text.len() as u8 & 0x7F];
                events.push((tick - last, [&[0xFF, *kind], &length[..], text].concat()));
                last = *tick;
            }
            events.push((0, vec![0xFF, 0x2F, 0]));
            events
        })
        .collect();
    let texts: Vec<Vec<(u32, &[u8])>> = texts
        .iter()
        .map(|track| track.iter().map(|(at, event)| (*at, &event[..])).collect())
        .collect();
    let notes: &[(u32, &[u8])] = &[
        (0, &[0x90, 60, 100]),
        (10_000, &[0x80, 60, 0]),
        (0, &[0xFF, 0x2F, 0]),
    ];
    let tracks: Vec<_> = std::iter::once(notes)
        .chain(texts.iter().map(Vec::as_slice))
        .collect();
    file(1, division, &tracks)
}

/// Bytes of a `.cur` file.
pub fn cur(numbers: &[u16]) -> Vec<u8> {
    let bytes = numbers.iter().flat_map(|number| number.to_le_bytes());
    bytes.chain([0xFF]).collect()
}

/// Thai text in the encoding of old files.
pub fn windows_874(text: &str) -> Vec<u8> {
    let (bytes, _, has_unknown) = encoding_rs::WINDOWS_874.encode(text);
    assert!(!has_unknown);
    bytes.into_owned()
}

/// Each line as its characters, with their starts in milliseconds.
pub fn lines(song: &crate::Song) -> Vec<Vec<(&str, u128)>> {
    song.lyrics
        .iter()
        .map(|line| {
            line.characters()
                .iter()
                .map(|c| (&line.text()[c.bytes.clone()], c.start.as_millis()))
                .collect()
        })
        .collect()
}

/// A folder that is gone after the test.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-song-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub fn add(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
