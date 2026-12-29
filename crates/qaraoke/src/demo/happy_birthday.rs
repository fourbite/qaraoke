//! "Happy Birthday to You" in our own arrangement, three times. The tune is "Good Morning to All" by Mildred J. Hill
//! and Patty Smith Hill, printed in 1893, and these words were printed with it in 1912. `THIRD_PARTY.md` has the
//! details.

use super::{
    band::{
        Bass, Beat, C, CRASH, Chords, D7, G, HAT, KICK, Phrase, SIXTEENTH, SNARE, STICK, Section,
        Song, Style, Tune,
    },
    midi::BEAT,
};

const FIRST: Tune = &[(62, 3), (62, 1), (64, 4), (62, 4), (67, 4), (66, 8)];
const SECOND: Tune = &[(62, 3), (62, 1), (64, 4), (62, 4), (69, 4), (67, 8)];
const THIRD: Tune = &[
    (62, 3),
    (62, 1),
    (74, 4),
    (71, 4),
    (67, 4),
    (66, 4),
    (64, 4),
];
const FOURTH: Tune = &[(72, 3), (72, 1), (71, 4), (67, 4), (69, 4), (67, 8)];

const WORDS: &[Phrase] = &[
    (r"\Hap|py |birth|day |to |you,", FIRST),
    ("/Hap|py |birth|day |to |you,", SECOND),
    ("/Hap|py |birth|day, |dear |friend,|_", THIRD),
    ("/Hap|py |birth|day |to |you!", FOURTH),
];

const CHORDS: Chords = &[&[G], &[D7], &[D7], &[G], &[G], &[C], &[G, G, D7], &[G]];

const STRUM: &[&[usize]] = &[&[], &[], &[0, 1, 2], &[], &[0, 1, 2], &[]];
const FILL: Beat = &[
    (KICK, b"x..........."),
    (SNARE, b"....x...x-x-"),
    (HAT, b"x...-......."),
];

const QUIET: Style = Style {
    guitar: STRUM,
    bass: &[Bass {
        at: 0,
        length: 6,
        above: 0,
        velocity: 80,
    }],
    has_strings: false,
    starts_with_crash: false,
    beat: &[
        (KICK, b"x..........."),
        (STICK, b"....-...-..."),
        (HAT, b"x...-...-..."),
    ],
    fill: FILL,
};
const FULL: Style = Style {
    bass: &[
        Bass {
            at: 0,
            length: 4,
            above: 0,
            velocity: 90,
        },
        Bass {
            at: 4,
            length: 2,
            above: 0,
            velocity: 72,
        },
    ],
    has_strings: true,
    starts_with_crash: true,
    beat: &[
        (KICK, b"x..........."),
        (SNARE, b"....x...x..."),
        (HAT, b"x.-.x.-.x.-."),
    ],
    ..QUIET
};

pub const HAPPY_BIRTHDAY: Song = Song {
    file_name: "Happy Birthday to You.kar",
    names: [
        "@THappy Birthday to You",
        "@TMildred J. Hill, Patty Smith Hill",
    ],
    about: "@IWords and tune by Mildred J. Hill and Patty Smith Hill, arranged for Qaraoke",
    beats_in_bar: 3,
    step: SIXTEENTH,
    pickup: BEAT,
    tempo: 108,
    slower: [100, 88, 76],
    guitar: 26,
    bells: 10,
    sections: &[
        Section::played(&QUIET, CHORDS.split_at(4).1, &[("", THIRD), ("", FOURTH)]),
        Section::sung(&QUIET, CHORDS, WORDS),
        Section::sung(&FULL, CHORDS, WORDS),
        Section::sung(&FULL, CHORDS, WORDS),
    ],
    last_chord: G,
    last_hits: &[(KICK, 84), (CRASH, 80)],
};
