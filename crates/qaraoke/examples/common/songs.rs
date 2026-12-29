//! Made-up songs in Thai and English for the examples.

use std::{fs, io, path::Path};

use fastrand::Rng;

const QUARTER: u32 = 480;
const EIGHTH: u32 = QUARTER / 2;
const BAR: u32 = 4 * QUARTER;

/// A line of words, in syllables. The Thai ones have marks above and below.
const THAI: [&str; 8] = ["ร้อง", "เพลง", "ด้วย", "กัน", "ที่", "บ้าน", "น้ำ", "ใส"];
const ENGLISH: [&str; 8] = [
    "sing ", "a ", "song ", "with ", "me ", "to", "night ", "again ",
];

/// Chords by their lowest note.
const CHORDS: [u8; 4] = [48, 45, 41, 43];

/// Makes this many songs, half of them in Thai. The same number always gives the same song.
pub fn write_songs(folder: &Path, count: usize) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    (0..count).try_for_each(|number| {
        let file = folder.join(format!("{}.kar", title(number)));
        // A scan that comes by must never read half a song.
        let unfinished = file.with_extension("part");
        fs::write(&unfinished, made_up_song(number))?;
        fs::rename(unfinished, file)
    })
}

fn is_thai(number: usize) -> bool {
    number.is_multiple_of(2)
}

fn title(number: usize) -> String {
    if is_thai(number) {
        format!("เพลง {number}")
    } else {
        format!("Song {number}")
    }
}

/// A `.kar` file of one to two and a half minutes with a melody that follows its words, bass, chords with
/// the pedal, strings that bend and drums: about as many notes as in a real one.
fn made_up_song(number: usize) -> Vec<u8> {
    let mut rng = Rng::with_seed(number as u64);
    let beats_a_minute = rng.u32(90..=140);
    let bars = beats_a_minute * rng.u32(60..=150) / 60 / 4;

    let mut words = Track::default();
    words.meta(0, 3, b"Words");
    let singer = if is_thai(number) {
        "นักร้อง"
    } else {
        "Singer"
    };
    words.meta(0, 1, format!("@T{}", title(number)).as_bytes());
    words.meta(0, 1, format!("@T{singer} {}", number % 100).as_bytes());
    let tempo = (60_000_000 / beats_a_minute).to_be_bytes();
    words.meta(0, 0x51, &tempo[1..]);

    let [mut melody, mut bass, mut chords, mut strings, mut drums] =
        [(0, 73), (1, 33), (2, 0), (3, 48), (9, 0)].map(|(channel, program)| {
            let mut track = Track::default();
            track.add(0, &[0xC0 | channel, program]);
            track.add(0, &[0xB0 | channel, 7, 100]);
            track
        });
    let syllables = if is_thai(number) { THAI } else { ENGLISH };
    for bar in 0..bars {
        let start = bar * BAR;
        let root = CHORDS[bar as usize % CHORDS.len()];
        // The first bar has no words, so that the stage counts in.
        if bar > 0 {
            words.meta(start, 1, b"/");
            for (at, syllable) in (start..).step_by(EIGHTH as usize).zip(syllables) {
                words.meta(at, 1, syllable.as_bytes());
                melody.note(at, EIGHTH - 20, 0, root + 24 + rng.u8(0..12));
            }
        }
        chords.add(start, &[0xB2, 64, 127]);
        strings.add(start, &[0xE3, 0, rng.u8(56..=72)]);
        for eighth in 0..8 {
            let at = start + eighth * EIGHTH;
            bass.note(at, EIGHTH - 20, 1, root - 12);
            for third in [0, 4, 7] {
                chords.note(at, EIGHTH - 20, 2, root + third);
            }
            drums.note(at, 60, 9, 42);
            drums.note(at + 60, 60, 9, [36, 38][eighth as usize / 2 % 2]);
        }
        strings.note(start, BAR - 20, 3, root + 12);
        strings.note(start + 10, BAR - 30, 3, root + 19);
        chords.add(start + BAR - 10, &[0xB2, 64, 0]);
    }

    let tracks = [words, melody, bass, chords, strings, drums];
    let mut file = b"MThd\0\0\0\x06\0\x01".to_vec();
    file.extend((tracks.len() as u16).to_be_bytes());
    file.extend((QUARTER as u16).to_be_bytes());
    tracks.into_iter().for_each(|track| track.write(&mut file));
    file
}

/// Events with their ticks, in any order.
#[derive(Default)]
struct Track(Vec<(u32, Vec<u8>)>);

impl Track {
    fn add(&mut self, tick: u32, event: &[u8]) {
        self.0.push((tick, event.to_vec()));
    }

    fn meta(&mut self, tick: u32, kind: u8, text: &[u8]) {
        self.add(tick, &[&[0xFF, kind, text.len() as u8], text].concat());
    }

    fn note(&mut self, tick: u32, length: u32, channel: u8, note: u8) {
        self.add(tick, &[0x90 | channel, note, 90]);
        self.add(tick + length, &[0x80 | channel, note, 0]);
    }

    fn write(mut self, file: &mut Vec<u8>) {
        self.0.sort_by_key(|(tick, _)| *tick);
        let mut body = Vec::new();
        let mut last = 0;
        for (tick, event) in self.0 {
            let wait = tick - last;
            last = tick;
            for shift in [14, 7] {
                body.push((wait >> shift) as u8 | 0x80);
            }
            body.push(wait as u8 & 0x7F);
            body.extend(event);
        }
        body.extend([0, 0xFF, 0x2F, 0]);
        file.extend(b"MTrk");
        file.extend((body.len() as u32).to_be_bytes());
        file.extend(body);
    }
}
