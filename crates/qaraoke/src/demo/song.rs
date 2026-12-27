//! "Auld Lang Syne" in our own arrangement. This is the source of the song: the app makes its file
//! from here.
//!
//! The words are by Robert Burns, as in the Scots Musical Museum of 1796. The tune is the traditional one
//! that was printed with them in 1799. Everything else was written for Qaraoke. `THIRD_PARTY.md` has the
//! details.

use std::io;

use super::midi::{self, BEAT, Part};

const EIGHTH: u32 = BEAT / 2;
const BAR: u32 = 4 * BEAT;

/// Keys with their length in eighths. Each tune starts on the last beat of the bar before.
type Tune = &'static [(u8, u32)];

const OPENING: Tune = &[
    (60, 2),
    (65, 3),
    (65, 1),
    (65, 2),
    (69, 2),
    (67, 3),
    (65, 1),
    (67, 2),
];
const RISE: Tune = &[(69, 2), (65, 3), (65, 1), (69, 2), (72, 2), (74, 6)];
const FALL: Tune = &[
    (74, 2),
    (72, 3),
    (69, 1),
    (69, 2),
    (65, 2),
    (67, 3),
    (65, 1),
    (67, 2),
];
/// [`FALL`] with one more syllable before the bar.
const FALL_WITH_TWO: Tune = &[
    (74, 1),
    (74, 1),
    (72, 3),
    (69, 1),
    (69, 2),
    (65, 2),
    (67, 3),
    (65, 1),
    (67, 2),
];
const CHORUS_RISE: Tune = &[(74, 2), (72, 3), (69, 1), (69, 2), (72, 2), (74, 6)];
const CLOSE: Tune = &[(69, 2), (65, 3), (62, 1), (62, 2), (60, 2), (65, 6)];

/// Two bars of the song. The words have `|` between the notes, and `_` for a note that holds the
/// syllable before it. `/` starts a line and `\` a page, as in every `.kar` file.
type Phrase = (&'static str, Tune);

const VERSE_1: &[Phrase] = &[
    (r"\Should |auld |ac|quaint|ance |be |for|got,", OPENING),
    ("/And |nev|er |brought |to |mind?", RISE),
    ("/Should |auld |ac|quaint|ance |be |for|got,", FALL),
    ("/And |auld |_|lang |_|syne!", CLOSE),
];
const VERSE_2: &[Phrase] = &[
    (r"\We |twa |hae |run |a|bout |the |braes,", OPENING),
    ("/And |pou'd |the |gow|ans |fine;", RISE),
    (
        "/But |we've |wan|der'd |mon|y a |wea|ry |fit,",
        FALL_WITH_TWO,
    ),
    ("/Sin' |auld |_|lang |_|syne.", CLOSE),
];
const VERSE_3: &[Phrase] = &[
    (r"\And |there's |a |hand, |my |trus|ty |fiere!", OPENING),
    ("/And |gie's |a |hand |o' |thine!", RISE),
    (
        "/And |we'll |tak' |a |right |gude|-wil|lie |waught,",
        FALL_WITH_TWO,
    ),
    ("/For |auld |_|lang |_|syne.", CLOSE),
];
const CHORUS: &[Phrase] = &[
    (r"\For |auld |_|lang |_|syne, |my |jo,", FALL),
    ("/For |auld |_|lang |_|syne,", CHORUS_RISE),
    ("/We'll |tak' |a |cup |o' |kind|ness |yet,", FALL),
    ("/For |auld |_|lang |_|syne.", CLOSE),
];

/// The key of the bass, and the three above it.
#[derive(Clone, Copy)]
struct Chord(u8, [u8; 3]);

const F: Chord = Chord(41, [57, 60, 65]);
const F7: Chord = Chord(41, [57, 60, 63]);
const C: Chord = Chord(36, [55, 60, 64]);
const C7: Chord = Chord(36, [58, 60, 64]);
const B_FLAT: Chord = Chord(34, [58, 62, 65]);
const D_MINOR: Chord = Chord(38, [57, 62, 65]);
const G_MINOR: Chord = Chord(43, [58, 62, 67]);

/// Two chords in each bar.
type Chords = &'static [[Chord; 2]];

const INTRO_CHORDS: Chords = &[[B_FLAT, C7], [F, F]];
const VERSE_CHORDS: Chords = &[
    [F, F],
    [C, C7],
    [F, F7],
    [B_FLAT, B_FLAT],
    [F, D_MINOR],
    [C, C7],
    [B_FLAT, C7],
    [F, F],
];
const CHORUS_CHORDS: Chords = &[
    [F, D_MINOR],
    [C, C7],
    [F, F7],
    [B_FLAT, B_FLAT],
    [F, D_MINOR],
    [G_MINOR, C7],
    [B_FLAT, C7],
    [F, F],
];

/// The hits of one bar, in sixteenths: `x` is a loud one and `-` a soft one.
type Beat = &'static [(u8, &'static [u8; 16])];

const KICK: u8 = 36;
const STICK: u8 = 37;
const SNARE: u8 = 38;
const HAT: u8 = 42;
const LOW_TOM: u8 = 45;
const HIGH_TOM: u8 = 48;
const CRASH: u8 = 49;

const SOFT_BEAT: Beat = &[
    (KICK, b"x.......x......."),
    (STICK, b"....x.......x..."),
    (HAT, b"x.-.x.-.x.-.x.-."),
];
const FULL_BEAT: Beat = &[
    (KICK, b"x.......x.x....."),
    (SNARE, b"....x.......x..."),
    (HAT, b"x.-.x.-.x.-.x.-."),
];
/// Leads from one part of the song to the next.
const FILL: Beat = &[
    (KICK, b"x.......x......."),
    (SNARE, b"....x.......x-.."),
    (HIGH_TOM, b"..............x."),
    (LOW_TOM, b"...............x"),
    (HAT, b"x.-.x.-.x.-....."),
];

struct Section {
    chords: Chords,
    phrases: &'static [Phrase],
    /// Bells play the tune of a part that nobody sings.
    is_sung: bool,
    /// With strings and the whole drum kit.
    is_full: bool,
}

const fn verse(phrases: &'static [Phrase]) -> Section {
    Section {
        chords: VERSE_CHORDS,
        phrases,
        is_sung: true,
        is_full: false,
    }
}

const SUNG_CHORUS: Section = Section {
    chords: CHORUS_CHORDS,
    phrases: CHORUS,
    is_sung: true,
    is_full: true,
};

const SECTIONS: &[Section] = &[
    Section {
        chords: INTRO_CHORDS,
        phrases: &[("", CLOSE)],
        is_sung: false,
        is_full: false,
    },
    verse(VERSE_1),
    SUNG_CHORUS,
    verse(VERSE_2),
    SUNG_CHORUS,
    Section {
        chords: VERSE_CHORDS.split_at(4).1,
        phrases: &[("", FALL), ("", CLOSE)],
        is_sung: false,
        is_full: false,
    },
    verse(VERSE_3),
    SUNG_CHORUS,
];

struct Band {
    words: Part,
    guide: Part,
    bells: Part,
    guitar: Part,
    strings: Part,
    bass: Part,
    drums: Part,
}

/// The bytes of the `.kar` file, the same ones each time.
pub fn file() -> io::Result<Vec<u8>> {
    let mut about = Part::default();
    about.text(0, "@KMIDI KARAOKE FILE");
    about.text(
        0,
        "@IWords by Robert Burns, traditional tune, arranged for Qaraoke",
    );

    let mut band = Band {
        words: Part::default(),
        guide: Part::new(4, 74, 100),
        bells: Part::new(5, 10, 115),
        guitar: Part::new(1, 26, 127),
        strings: Part::new(3, 49, 95),
        bass: Part::new(2, 34, 100),
        drums: Part::new(10, 1, 110),
    };
    band.words.name("Words");
    band.words.text(0, "@TAuld Lang Syne");
    band.words.text(0, "@TRobert Burns");

    // The first tune starts a beat before its bar.
    let mut at = BEAT;
    for section in SECTIONS {
        band.play(section, at);
        at += section.chords.len() as u32 * BAR;
    }
    band.end(at);

    about.tempo(0, 96);
    // The last line takes its time.
    about.tempo(at - 2 * BAR, 88);
    about.tempo(at - BAR, 80);
    about.tempo(at, 72);

    let Band {
        words,
        guide,
        bells,
        guitar,
        strings,
        bass,
        drums,
    } = band;
    midi::file([about, words, guide, bells, guitar, strings, bass, drums])
}

impl Band {
    fn play(&mut self, section: &Section, start: u32) {
        let mut at = start - BEAT;
        for (words, tune) in section.phrases {
            if section.is_sung {
                sing(&mut self.words, words, tune, at);
                play_tune(&mut self.guide, tune, at);
            } else {
                play_tune(&mut self.bells, tune, at);
            }
            at += 2 * BAR;
        }

        let last = section.chords.len() - 1;
        for ((number, chords), at) in section
            .chords
            .iter()
            .enumerate()
            .zip((start..).step_by(BAR as usize))
        {
            for (chord, at) in chords.iter().zip([at, at + BAR / 2]) {
                self.play_chord(*chord, at, section.is_full);
            }
            let beat = match number {
                _ if number == last => FILL,
                _ if section.is_full => FULL_BEAT,
                _ => SOFT_BEAT,
            };
            self.drum(beat, at);
        }
        if section.is_full {
            self.drums.note(start, BEAT, CRASH, 80);
        }
    }

    /// Half a bar.
    fn play_chord(&mut self, Chord(root, keys): Chord, at: u32, is_full: bool) {
        for (key, at) in [0, 1, 2, 1]
            .into_iter()
            .zip((at..).step_by(EIGHTH as usize))
        {
            self.guitar.note(at, EIGHTH, keys[key], 96);
        }
        if is_full {
            // The fifth leads to the next root.
            self.bass.note(at, 3 * EIGHTH, root, 90);
            self.bass.note(at + 3 * EIGHTH, EIGHTH, root + 7, 72);
            for key in keys {
                self.strings.note(at, BAR / 2, key, 76);
            }
        } else {
            self.bass.note(at, BAR / 2, root, 80);
        }
    }

    fn drum(&mut self, beat: Beat, at: u32) {
        const STEP: u32 = BEAT / 4;
        for (key, hits) in beat {
            for (hit, at) in hits.iter().zip((at..).step_by(STEP as usize)) {
                match hit {
                    b'x' => self.drums.note(at, STEP, *key, 84),
                    b'-' => self.drums.note(at, STEP, *key, 52),
                    _ => {}
                }
            }
        }
    }

    /// The last chord, for everybody.
    fn end(&mut self, at: u32) {
        let Chord(root, keys) = F;
        for key in keys {
            self.guitar.note(at, BAR, key, 96);
            self.strings.note(at, BAR, key, 76);
        }
        self.bass.note(at, BAR, root, 90);
        self.drums.note(at, BEAT, KICK, 84);
        self.drums.note(at, BEAT, CRASH, 80);
    }
}

fn play_tune(part: &mut Part, tune: Tune, mut at: u32) {
    for (key, length) in tune {
        part.note(at, length * EIGHTH, *key, 92);
        at += length * EIGHTH;
    }
}

fn sing(part: &mut Part, words: &'static str, tune: Tune, mut at: u32) {
    for (syllable, (_, length)) in words.split('|').zip(tune) {
        if syllable != "_" {
            part.text(at, syllable);
        }
        at += length * EIGHTH;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A syllable too many would be lost without a word.
    #[test]
    fn every_note_has_its_syllable_and_every_phrase_two_bars() {
        for section in SECTIONS {
            assert_eq!(section.phrases.len() * 2, section.chords.len());
            for (words, tune) in section.phrases {
                let length: u32 = tune.iter().map(|(_, length)| length * EIGHTH).sum();
                assert_eq!(length, 2 * BAR, "{words}");
                if section.is_sung {
                    assert_eq!(words.split('|').count(), tune.len(), "{words}");
                }
            }
        }
    }
}
