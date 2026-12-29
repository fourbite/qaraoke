//! The band that plays the songs of the app. A song is a table of notes, words, chords and beats, and the
//! band makes its file from that.

use std::io;

use super::midi::{self, BEAT, Part};

pub const EIGHTH: u32 = BEAT / 2;
pub const SIXTEENTH: u32 = BEAT / 4;

/// Keys with their length in steps of the song.
pub type Tune = &'static [(u8, u32)];

/// In the place of a key, where a tune is silent. It has no syllable.
pub const REST: u8 = 0;

/// A part of a tune with its words. They have `|` between the notes, and `_` for a note that holds the
/// syllable before it. `/` starts a line and `\` a page, as in every `.kar` file.
pub type Phrase = (&'static str, Tune);

/// The key of the bass, and the three above it.
#[derive(Clone, Copy)]
pub struct Chord(pub u8, pub [u8; 3]);

pub const A: Chord = Chord(45, [57, 61, 64]);
pub const A7: Chord = Chord(45, [55, 61, 64]);
pub const B_MINOR: Chord = Chord(35, [59, 62, 66]);
pub const C: Chord = Chord(36, [55, 60, 64]);
pub const D: Chord = Chord(38, [57, 62, 66]);
pub const D7: Chord = Chord(38, [57, 60, 66]);
pub const E7: Chord = Chord(40, [56, 62, 64]);
pub const G: Chord = Chord(43, [55, 59, 62]);

/// The chords of each bar. Those of one bar are equally long.
pub type Chords = &'static [&'static [Chord]];

/// The hits of one bar, in sixteenths: `x` is a loud one and `-` a soft one.
pub type Beat = &'static [(u8, &'static [u8])];

pub const KICK: u8 = 36;
pub const STICK: u8 = 37;
pub const SNARE: u8 = 38;
pub const HAT: u8 = 42;
pub const LOW_TOM: u8 = 45;
pub const HIGH_TOM: u8 = 48;
pub const CRASH: u8 = 49;

/// A note of the bass in each bar, in eighths.
pub struct Bass {
    pub at: u32,
    pub length: u32,
    /// Above the root of the chord.
    pub above: u8,
    pub velocity: u8,
}

/// How the band plays behind the tune.
pub struct Style {
    /// Which keys of the chord the guitar plays, in each eighth of a bar.
    pub guitar: &'static [&'static [usize]],
    pub bass: &'static [Bass],
    pub has_strings: bool,
    pub starts_with_crash: bool,
    pub beat: Beat,
    /// The last bar, which leads to the next part of the song.
    pub fill: Beat,
}

pub struct Section {
    style: &'static Style,
    chords: Chords,
    phrases: &'static [Phrase],
    is_sung: bool,
}

impl Section {
    pub const fn sung(style: &'static Style, chords: Chords, phrases: &'static [Phrase]) -> Self {
        Self {
            style,
            chords,
            phrases,
            is_sung: true,
        }
    }

    /// Bells play the tune, and nobody sings.
    pub const fn played(style: &'static Style, chords: Chords, phrases: &'static [Phrase]) -> Self {
        Self {
            is_sung: false,
            ..Self::sung(style, chords, phrases)
        }
    }
}

pub struct Song {
    pub file_name: &'static str,
    /// Title and artist, as a `.kar` file has them.
    pub names: [&'static str; 2],
    pub about: &'static str,
    pub beats_in_bar: u32,
    /// The unit of its tunes, in ticks.
    pub step: u32,
    /// How long each part of the tune starts before its bar.
    pub pickup: u32,
    /// In beats per minute.
    pub tempo: u32,
    /// For the last two bars, the last one and the chord after it, because the end takes its time.
    pub slower: [u32; 3],
    /// The programs of General MIDI, from 1 on.
    pub guitar: u8,
    pub bells: u8,
    pub sections: &'static [Section],
    /// Everybody plays it at the end, for one bar.
    pub last_chord: Chord,
    /// With their velocity.
    pub last_hits: &'static [(u8, u8)],
}

impl Song {
    fn bar(&self) -> u32 {
        self.beats_in_bar * BEAT
    }

    /// The bytes of the `.kar` file, the same ones each time.
    pub fn file(&self) -> io::Result<Vec<u8>> {
        let mut about = Part::default();
        about.text(0, "@KMIDI KARAOKE FILE");
        about.text(0, self.about);

        let mut band = Band {
            words: Part::default(),
            guide: Part::new(4, 74, 100),
            bells: Part::new(5, self.bells, 115),
            guitar: Part::new(1, self.guitar, 127),
            strings: Part::new(3, 49, 95),
            bass: Part::new(2, 34, 100),
            drums: Part::new(10, 1, 110),
        };
        band.words.name("Words");
        for name in self.names {
            band.words.text(0, name);
        }

        let mut at = self.pickup;
        for section in self.sections {
            band.play(self, section, at);
            at += section.chords.len() as u32 * self.bar();
        }
        band.end(self, at);

        about.tempo(0, self.tempo);
        let [two_bars, one_bar, end] = self.slower;
        about.tempo(at - 2 * self.bar(), two_bars);
        about.tempo(at - self.bar(), one_bar);
        about.tempo(at, end);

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
}

struct Band {
    words: Part,
    guide: Part,
    bells: Part,
    guitar: Part,
    strings: Part,
    bass: Part,
    drums: Part,
}

impl Band {
    fn play(&mut self, song: &Song, section: &Section, start: u32) {
        let mut at = start - song.pickup;
        for (words, tune) in section.phrases {
            if section.is_sung {
                sing(&mut self.words, words, tune, song.step, at);
                play_tune(&mut self.guide, tune, song.step, at);
            } else {
                play_tune(&mut self.bells, tune, song.step, at);
            }
            at += tune.iter().map(|(_, steps)| steps * song.step).sum::<u32>();
        }

        let style = section.style;
        let last = section.chords.len() - 1;
        let bars = (start..).step_by(song.bar() as usize);
        for ((number, chords), at) in section.chords.iter().enumerate().zip(bars) {
            self.play_chords(style, chords, at, song.bar());
            let is_last = number == last;
            self.drum(if is_last { style.fill } else { style.beat }, at);
        }
        if style.starts_with_crash {
            self.drums.note(start, BEAT, CRASH, 80);
        }
    }

    fn play_chords(&mut self, style: &Style, chords: &[Chord], start: u32, bar: u32) {
        let length = bar / chords.len() as u32;
        let chord_at = |eighth: u32| chords[(eighth * EIGHTH / length) as usize];
        for (eighth, played) in (0..).zip(style.guitar) {
            let Chord(_, keys) = chord_at(eighth);
            for key in *played {
                let at = start + eighth * EIGHTH;
                self.guitar.note(at, EIGHTH, keys[*key], 96);
            }
        }
        for note in style.bass {
            let Chord(root, _) = chord_at(note.at);
            let (at, length) = (start + note.at * EIGHTH, note.length * EIGHTH);
            self.bass.note(at, length, root + note.above, note.velocity);
        }
        if style.has_strings {
            for (Chord(_, keys), at) in chords.iter().zip((start..).step_by(length as usize)) {
                for key in keys {
                    self.strings.note(at, length, *key, 76);
                }
            }
        }
    }

    fn drum(&mut self, beat: Beat, at: u32) {
        for (key, hits) in beat {
            for (hit, at) in hits.iter().zip((at..).step_by(SIXTEENTH as usize)) {
                match hit {
                    b'x' => self.drums.note(at, SIXTEENTH, *key, 84),
                    b'-' => self.drums.note(at, SIXTEENTH, *key, 52),
                    _ => {}
                }
            }
        }
    }

    fn end(&mut self, song: &Song, at: u32) {
        let Chord(root, keys) = song.last_chord;
        for key in keys {
            self.guitar.note(at, song.bar(), key, 96);
            self.strings.note(at, song.bar(), key, 76);
        }
        self.bass.note(at, song.bar(), root, 90);
        for (key, velocity) in song.last_hits {
            self.drums.note(at, BEAT, *key, *velocity);
        }
    }
}

fn play_tune(part: &mut Part, tune: Tune, step: u32, mut at: u32) {
    for (key, steps) in tune {
        let length = steps * step;
        if *key != REST {
            part.note(at, length, *key, 92);
        }
        at += length;
    }
}

fn sing(part: &mut Part, words: &'static str, tune: Tune, step: u32, mut at: u32) {
    let mut syllables = words.split('|');
    for (key, steps) in tune {
        if *key != REST {
            match syllables.next() {
                None | Some("_") => {}
                Some(syllable) => part.text(at, syllable),
            }
        }
        at += steps * step;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{FIRST, OTHERS},
        *,
    };

    /// A syllable too many would be lost without a word, and a bar too few would part the tune from its chords.
    #[test]
    fn every_note_has_its_syllable_and_every_part_its_bars() {
        for song in OTHERS.iter().chain([&FIRST]) {
            for section in song.sections {
                let mut length = 0;
                for (words, tune) in section.phrases {
                    length += tune.iter().map(|(_, steps)| steps * song.step).sum::<u32>();
                    if section.is_sung {
                        let notes = tune.iter().filter(|(key, _)| *key != REST).count();
                        assert_eq!(words.split('|').count(), notes, "{words}");
                    }
                }
                let bars = section.chords.len() as u32;
                assert_eq!(length, bars * song.bar(), "{}", song.file_name);
            }
        }
    }

    /// A pattern that is too short would leave a hole, and one that is too long would run into the next bar.
    #[test]
    fn every_pattern_fills_its_bar() {
        for song in OTHERS.iter().chain([&FIRST]) {
            for Section { style, .. } in song.sections {
                assert_eq!(style.guitar.len() as u32 * EIGHTH, song.bar());
                for (_, hits) in style.beat.iter().chain(style.fill) {
                    assert_eq!(hits.len() as u32 * SIXTEENTH, song.bar());
                }
                let last = style.bass.last().unwrap();
                assert_eq!((last.at + last.length) * EIGHTH, song.bar());
            }
        }
    }
}
