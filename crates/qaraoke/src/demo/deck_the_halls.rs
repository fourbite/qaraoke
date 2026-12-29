//! "Deck the Halls" in our own arrangement. The tune is "Nos Galan", an old Welsh one for the last evening of the year,
//! and the last verse is about the new one. The words are by Thomas Oliphant, printed in 1862, as they were printed
//! again in 1877. `THIRD_PARTY.md` has the details.

use super::band::{
    A, A7, B_MINOR, Bass, Beat, CRASH, Chords, D, E7, EIGHTH, G, HIGH_TOM, KICK, LOW_TOM, Phrase,
    SNARE, STICK, Section, Song, Style, Tune,
};

const TAMBOURINE: u8 = 54;

const LINE: Tune = &[
    (69, 3),
    (67, 1),
    (66, 2),
    (64, 2),
    (62, 2),
    (64, 2),
    (66, 2),
    (62, 2),
];
const LINE_LA: Tune = &[
    (64, 1),
    (66, 1),
    (67, 1),
    (64, 1),
    (66, 3),
    (64, 1),
    (62, 2),
    (61, 2),
    (62, 4),
];
const MIDDLE: Tune = &[
    (64, 3),
    (66, 1),
    (67, 2),
    (64, 2),
    (66, 3),
    (67, 1),
    (69, 2),
    (64, 2),
];
const MIDDLE_LA: Tune = &[
    (66, 1),
    (68, 1),
    (69, 2),
    (71, 1),
    (73, 1),
    (74, 2),
    (73, 2),
    (71, 2),
    (69, 4),
];
const LAST_LA: Tune = &[
    (71, 1),
    (71, 1),
    (71, 1),
    (71, 1),
    (69, 3),
    (67, 1),
    (66, 2),
    (64, 2),
    (62, 4),
];

const LA: Phrase = ("/Fa |la |la |la |la, |la |la |la |la,", LINE_LA);
const LA_IN_THREES: Phrase = ("/Fa |la |la, |la |la |la, |la |la |la,", MIDDLE_LA);
const LA_AT_THE_END: Phrase = ("/Fa |la |la |la |la, |la |la |la |la.", LAST_LA);

const VERSE_1: &[Phrase] = &[
    (r"\Deck |the |halls |with |boughs |of |hol|ly,", LINE),
    LA,
    ("/'Tis |the |sea|son |to |be |jol|ly,", LINE),
    LA,
    (r"\Don |we |now |our |gay |ap|par|el,", MIDDLE),
    LA_IN_THREES,
    ("/Troll |the |an|cient |Christ|mas |car|ol,", LINE),
    LA_AT_THE_END,
];
const VERSE_2: &[Phrase] = &[
    (r"\See |the |blaz|ing |Yule |be|fore |us,", LINE),
    LA,
    ("/Strike |the |harp |and |join |the |cho|rus,", LINE),
    LA,
    (r"\Fol|low |me |in |mer|ry |mea|sure,", MIDDLE),
    LA_IN_THREES,
    ("/While |I |tell |of |Christ|mas |trea|sure,", LINE),
    LA_AT_THE_END,
];
const VERSE_3: &[Phrase] = &[
    (r"\Fast |a|way |the |old |year |pass|es,", LINE),
    LA,
    ("/Hail |the |new, |ye |lads |and |lass|es,", LINE),
    LA,
    (r"\Sing |we |joy|ous |all |to|geth|er,", MIDDLE),
    LA_IN_THREES,
    ("/Heed|less |of |the |wind |and |wea|ther,", LINE),
    LA_AT_THE_END,
];

const CHORDS: Chords = &[
    &[D],
    &[D],
    &[A7, D],
    &[D, A7, D, D],
    &[D],
    &[D],
    &[A7, D],
    &[D, A7, D, D],
    &[A7],
    &[D, A],
    &[D, B_MINOR],
    &[A, E7, A, A],
    &[D],
    &[D],
    &[G, D],
    &[D, A7, D, D],
];

const FILL: Beat = &[
    (KICK, b"x.......x......."),
    (SNARE, b"....x.......x-.."),
    (HIGH_TOM, b"..............x."),
    (LOW_TOM, b"...............x"),
    (TAMBOURINE, b"x.-.x.-.x.-....."),
];

const QUIET: Style = Style {
    guitar: &[&[], &[], &[0, 1, 2], &[], &[], &[], &[0, 1, 2], &[]],
    bass: &[
        Bass {
            at: 0,
            length: 2,
            above: 0,
            velocity: 84,
        },
        Bass {
            at: 2,
            length: 2,
            above: 0,
            velocity: 72,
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
        (TAMBOURINE, b"x.-.x.-.x.-.x.-."),
    ],
    fill: FILL,
};
const FULL: Style = Style {
    has_strings: true,
    starts_with_crash: true,
    beat: &[
        (KICK, b"x.......x.x....."),
        (SNARE, b"....x.......x..."),
        (TAMBOURINE, b"x.-.x.-.x.-.x.-."),
    ],
    ..QUIET
};

pub const DECK_THE_HALLS: Song = Song {
    file_name: "Deck the Halls.kar",
    names: ["@TDeck the Halls", "@TThomas Oliphant"],
    about: "@IWords by Thomas Oliphant, old Welsh tune, arranged for Qaraoke",
    beats_in_bar: 4,
    step: EIGHTH,
    pickup: 0,
    tempo: 144,
    slower: [132, 116, 100],
    guitar: 26,
    bells: 10,
    sections: &[
        Section::played(&QUIET, CHORDS.split_at(12).1, &[("", LINE), ("", LAST_LA)]),
        Section::sung(&QUIET, CHORDS, VERSE_1),
        Section::sung(&FULL, CHORDS, VERSE_2),
        // A breath before the verse about the new year.
        Section::played(&QUIET, CHORDS.split_at(14).1, &[("", LAST_LA)]),
        Section::sung(&FULL, CHORDS, VERSE_3),
    ],
    last_chord: D,
    last_hits: &[(KICK, 84), (CRASH, 80)],
};
