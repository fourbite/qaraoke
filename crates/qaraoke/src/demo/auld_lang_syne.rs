//! "Auld Lang Syne" in our own arrangement. This is the source of the song: the app makes its file
//! from here.
//!
//! The words are by Robert Burns, as in the Scots Musical Museum of 1796. The tune is the traditional one
//! that was printed with them in 1799. Everything else was written for Qaraoke. `THIRD_PARTY.md` has the
//! details.

use super::{
    band::{
        Bass, Beat, C, CRASH, Chord, Chords, EIGHTH, HAT, HIGH_TOM, KICK, LOW_TOM, Phrase, SNARE,
        STICK, Section, Song, Style, Tune,
    },
    midi::BEAT,
};

// Each tune starts on the last beat of the bar before, and is two bars long.
pub const OPENING: Tune = &[
    (60, 2),
    (65, 3),
    (65, 1),
    (65, 2),
    (69, 2),
    (67, 3),
    (65, 1),
    (67, 2),
];
pub const RISE: Tune = &[(69, 2), (65, 3), (65, 1), (69, 2), (72, 2), (74, 6)];
pub const FALL: Tune = &[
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
pub const CHORUS_RISE: Tune = &[(74, 2), (72, 3), (69, 1), (69, 2), (72, 2), (74, 6)];
pub const CLOSE: Tune = &[(69, 2), (65, 3), (62, 1), (62, 2), (60, 2), (65, 6)];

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

const F: Chord = Chord(41, [57, 60, 65]);
const F7: Chord = Chord(41, [57, 60, 63]);
const C7: Chord = Chord(36, [58, 60, 64]);
const B_FLAT: Chord = Chord(34, [58, 62, 65]);
const D_MINOR: Chord = Chord(38, [57, 62, 65]);
const G_MINOR: Chord = Chord(43, [58, 62, 67]);

pub const VERSE_CHORDS: Chords = &[
    &[F, F],
    &[C, C7],
    &[F, F7],
    &[B_FLAT, B_FLAT],
    &[F, D_MINOR],
    &[C, C7],
    &[B_FLAT, C7],
    &[F, F],
];
pub const CHORUS_CHORDS: Chords = &[
    &[F, D_MINOR],
    &[C, C7],
    &[F, F7],
    &[B_FLAT, B_FLAT],
    &[F, D_MINOR],
    &[G_MINOR, C7],
    &[B_FLAT, C7],
    &[F, F],
];

const FILL: Beat = &[
    (KICK, b"x.......x......."),
    (SNARE, b"....x.......x-.."),
    (HIGH_TOM, b"..............x."),
    (LOW_TOM, b"...............x"),
    (HAT, b"x.-.x.-.x.-....."),
];

pub const SOFT: Style = Style {
    guitar: &[&[0], &[1], &[2], &[1], &[0], &[1], &[2], &[1]],
    bass: &[
        Bass {
            at: 0,
            length: 4,
            above: 0,
            velocity: 80,
        },
        Bass {
            at: 4,
            length: 4,
            above: 0,
            velocity: 80,
        },
    ],
    has_strings: false,
    starts_with_crash: false,
    beat: &[
        (KICK, b"x.......x......."),
        (STICK, b"....x.......x..."),
        (HAT, b"x.-.x.-.x.-.x.-."),
    ],
    fill: FILL,
};
/// With strings and the whole drum kit.
pub const FULL: Style = Style {
    // The fifth leads to the next root.
    bass: &[
        Bass {
            at: 0,
            length: 3,
            above: 0,
            velocity: 90,
        },
        Bass {
            at: 3,
            length: 1,
            above: 7,
            velocity: 72,
        },
        Bass {
            at: 4,
            length: 3,
            above: 0,
            velocity: 90,
        },
        Bass {
            at: 7,
            length: 1,
            above: 7,
            velocity: 72,
        },
    ],
    has_strings: true,
    starts_with_crash: true,
    beat: &[
        (KICK, b"x.......x.x....."),
        (SNARE, b"....x.......x..."),
        (HAT, b"x.-.x.-.x.-.x.-."),
    ],
    ..SOFT
};

pub const INTRO: Section = Section::played(&SOFT, VERSE_CHORDS.split_at(6).1, &[("", CLOSE)]);
/// Between two verses.
pub const WITHOUT_WORDS: Section = Section::played(
    &SOFT,
    VERSE_CHORDS.split_at(4).1,
    &[("", FALL), ("", CLOSE)],
);

pub const AULD_LANG_SYNE: Song = Song {
    file_name: "Auld Lang Syne.kar",
    names: ["@TAuld Lang Syne", "@TRobert Burns"],
    about: "@IWords by Robert Burns, traditional tune, arranged for Qaraoke",
    beats_in_bar: 4,
    step: EIGHTH,
    pickup: BEAT,
    tempo: 96,
    slower: [88, 80, 72],
    guitar: 26,
    bells: 10,
    sections: &[
        INTRO,
        Section::sung(&SOFT, VERSE_CHORDS, VERSE_1),
        Section::sung(&FULL, CHORUS_CHORDS, CHORUS),
        Section::sung(&SOFT, VERSE_CHORDS, VERSE_2),
        Section::sung(&FULL, CHORUS_CHORDS, CHORUS),
        WITHOUT_WORDS,
        Section::sung(&SOFT, VERSE_CHORDS, VERSE_3),
        Section::sung(&FULL, CHORUS_CHORDS, CHORUS),
    ],
    last_chord: F,
    last_hits: &[(KICK, 84), (CRASH, 80)],
};
