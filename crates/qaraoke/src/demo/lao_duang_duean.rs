//! "ลาวดวงเดือน" in our own arrangement. The words and the tune are by พระเจ้าบรมวงศ์เธอ กรมหมื่นพิไชยมหินทโรดม, who died
//! in 1909. `THIRD_PARTY.md` has the details.
//!
//! The strong beat of a Thai tune is at the end of its bar, where the words end too. So each line starts half a bar
//! before ours, and its last word is on the first beat of its last bar.

use super::{
    band::{
        A, Bass, Beat, Chord, Chords, D, E7, Phrase, REST, SIXTEENTH, Section, Song, Style, Tune,
    },
    midi::BEAT,
};

const E: Chord = Chord(40, [56, 59, 64]);
const F_SHARP_MINOR: Chord = Chord(42, [57, 61, 66]);
const C_SHARP_MINOR: Chord = Chord(37, [56, 61, 64]);

/// "Oh, my moon".
const MOON: Tune = &[
    (73, 6),
    (69, 2),
    (71, 8),
    (71, 4),
    (73, 1),
    (71, 1),
    (69, 2),
    (69, 8),
];
const GREETING: Tune = &[
    (REST, 16),
    (61, 6),
    (64, 2),
    (69, 20),
    (66, 4),
    (66, 2),
    (64, 2),
    (61, 4),
    (64, 8),
];
const LOVE: Tune = &[
    (REST, 16),
    (64, 2),
    (61, 4),
    (69, 2),
    (66, 8),
    (64, 4),
    (64, 2),
    (57, 2),
    (61, 4),
    (64, 4),
    (61, 2),
    (59, 2),
    (57, 4),
    (59, 8),
];
const LATE_NIGHT: Tune = &[
    (REST, 12),
    (66, 2),
    (64, 2),
    (69, 4),
    (71, 4),
    (73, 4),
    (76, 8),
    (69, 4),
    (71, 4),
    (73, 1),
    (71, 1),
    (76, 2),
    (71, 2),
    (73, 1),
    (71, 1),
    (69, 4),
    (69, 4),
    (66, 4),
];
const WORRY: Tune = &[(REST, 4), (69, 4), (69, 4), (61, 8), (64, 4), (66, 8)];
const GOODBYE: Tune = &[
    (REST, 16),
    (71, 6),
    (69, 2),
    (66, 14),
    (64, 2),
    (66, 4),
    (57, 4),
    (59, 4),
    (61, 4),
    (64, 8),
];
const DEAREST: Tune = &[
    (REST, 4),
    (61, 2),
    (64, 2),
    (57, 12),
    (59, 4),
    (61, 2),
    (64, 2),
    (59, 2),
    (61, 2),
    (64, 12),
    (61, 2),
    (64, 2),
    (61, 2),
    (59, 2),
    (57, 4),
    (59, 8),
];
const NO_OTHER: Tune = &[
    (REST, 4),
    (59, 2),
    (61, 2),
    (64, 4),
    (66, 4),
    (64, 4),
    (61, 4),
    (59, 8),
];
const FLOWERS: Tune = &[
    (REST, 12),
    (69, 4),
    (61, 4),
    (66, 4),
    (69, 20),
    (66, 4),
    (69, 4),
    (66, 4),
    (61, 8),
];
const LIKE_YOU: Tune = &[
    (61, 4),
    (66, 2),
    (64, 2),
    (69, 8),
    (69, 4),
    (66, 4),
    (61, 8),
    (61, 2),
    (64, 2),
    (66, 2),
    (64, 2),
    (61, 2),
    (64, 2),
    (61, 2),
    (59, 2),
    (61, 2),
    (64, 2),
    (66, 2),
    (69, 2),
    (64, 8),
];
const STILL_THERE: Tune = &[
    (REST, 12),
    (69, 4),
    (61, 4),
    (66, 4),
    (64, 12),
    (69, 4),
    (66, 4),
    (64, 4),
    (61, 4),
    (59, 4),
    (57, 8),
];
const LAST_WORDS: Tune = &[
    (REST, 4),
    (61, 2),
    (59, 2),
    (64, 8),
    (61, 2),
    (64, 2),
    (61, 2),
    (59, 2),
    (57, 8),
    (71, 2),
    (69, 2),
    (66, 2),
    (69, 2),
    (64, 2),
    (66, 2),
    (64, 2),
    (61, 2),
    (64, 4),
    (66, 4),
    (69, 8),
];
const LAST_WORDS_AGAIN: Tune = &[
    (REST, 4),
    (59, 2),
    (61, 2),
    (64, 8),
    (61, 2),
    (64, 2),
    (61, 2),
    (59, 2),
    (57, 8),
    (71, 2),
    (69, 2),
    (66, 2),
    (69, 2),
    (64, 2),
    (66, 2),
    (64, 2),
    (61, 2),
    (64, 4),
    (66, 4),
    (69, 8),
];

/// Each line has four bars.
const FIRST: &[Phrase] = &[
    (r"\โอ้|ละ|หนอ |ดวง|เดือน|_|_|เอย", GREETING),
    ("/พี่|_|มา|เว้า|รัก|เจ้า|_|สาว|_|คำ|_|_|ดวง", LOVE),
    (r"\โอ้|_|ดึก|แล้ว|หนอ |_|พี่|ขอ|_|_|_|ลา|_|_|_|ล่วง|_", LATE_NIGHT),
    ("/อก|พี่|_|เป็น|ห่วง ", WORRY),
    ("รัก|เจ้า|ดวง|เดือน|_|_|_|เอย", MOON),
    (r"\ขอ|ลา|แล้ว |เจ้า|แก้ว|โก|_|_|สุม", GOODBYE),
];
const SECOND: &[Phrase] = &[
    ("/พี่|นี้|รัก|เจ้า|หนอ |_|_|_|_|ขวัญ|_|ตา|_|_|เรียม", DEAREST),
    (r"\จะ|หา|ไหน|_|_|มา|เทียม ", NO_OTHER),
    ("โอ้|เจ้า|ดวง|เดือน|_|_|_|เอย", MOON),
    ("/จะ|หา|ไหน|_|_|มา|เทียม ", NO_OTHER),
    ("โอ้|เจ้า|ดวง|เดือน|_|_|_|เอย", MOON),
];
const THIRD: &[Phrase] = &[
    (r"\หอม|กลิ่น|เก|สร |เก|สร|ดอก|ไม้", FLOWERS),
    (
        "/หอม|กลิ่น|_|คล้าย |คล้าย|เจ้า|สู|ของ|_|_|_|เรียม|_|_|_|_|_|_|_|เอย",
        LIKE_YOU,
    ),
    (r"\หอม|กลิ่น|เก|สร |เก|สร|ดอก|ไม้", FLOWERS),
    (
        "/หอม|กลิ่น|_|คล้าย |คล้าย|เจ้า|สู|ของ|_|_|_|เรียม|_|_|_|_|_|_|_|เอย",
        LIKE_YOU,
    ),
    (r"\หอม|กลิ่น|กรุ่น|ครัน |หอม|นั้น|ยัง|บ่|_|เลย", STILL_THERE),
    (
        "/เนื้อ|_|หอม|ทราม|_|_|_|เชย |เอย |_|_|_|เรา|_|_|_|_|ละ|เหนอ",
        LAST_WORDS,
    ),
    (
        r"\เนื้อ|_|หอม|ทราม|_|_|_|เชย |เอย |_|_|_|เรา|_|_|_|_|ละ|เหนอ",
        LAST_WORDS_AGAIN,
    ),
];

/// Two chords in each bar.
const FIRST_CHORDS: Chords = &[
    &[A, A],
    &[A, E],
    &[A, F_SHARP_MINOR],
    &[A, D],
    &[A, A],
    &[F_SHARP_MINOR, A],
    &[A, F_SHARP_MINOR],
    &[E, A],
    &[E, A],
    &[A, A],
    &[E, E],
    &[F_SHARP_MINOR, F_SHARP_MINOR],
    &[A, A],
    &[D, A],
    &[E, E7],
    &[A, E],
    &[A, E],
    &[F_SHARP_MINOR, D],
    &[F_SHARP_MINOR, E],
    &[A, F_SHARP_MINOR],
];
const BREAK_CHORDS: Chords = &[&[A, A], &[D, A], &[E, E7], &[A, A]];
const SECOND_CHORDS: Chords = &[
    &[A, F_SHARP_MINOR],
    &[A, A],
    &[A, F_SHARP_MINOR],
    &[E, E],
    &[A, A],
    &[E, A],
    &[E, E7],
    &[A, E],
    &[A, A],
    &[E, A],
    &[E, E7],
    &[A, A],
];
const THIRD_CHORDS: Chords = &[
    &[A, C_SHARP_MINOR],
    &[A, D],
    &[A, F_SHARP_MINOR],
    &[C_SHARP_MINOR, F_SHARP_MINOR],
    &[A, F_SHARP_MINOR],
    &[C_SHARP_MINOR, F_SHARP_MINOR],
    &[A, C_SHARP_MINOR],
    &[E, A],
    &[A, C_SHARP_MINOR],
    &[A, D],
    &[A, F_SHARP_MINOR],
    &[C_SHARP_MINOR, F_SHARP_MINOR],
    &[A, F_SHARP_MINOR],
    &[C_SHARP_MINOR, F_SHARP_MINOR],
    &[A, C_SHARP_MINOR],
    &[E, E],
    &[A, C_SHARP_MINOR],
    &[A, A],
    &[D, A],
    &[A, A],
    &[A, C_SHARP_MINOR],
    &[F_SHARP_MINOR, E],
    &[A, E],
    &[A, A],
    &[A, C_SHARP_MINOR],
    &[F_SHARP_MINOR, E],
    &[A, E],
    &[A, A],
];

/// The small cymbals of a Thai band, closed on the strong beat and open between.
const CLOSED: u8 = 80;
const OPEN: u8 = 81;
const HIGH_HAND_DRUM: u8 = 63;
const LOW_HAND_DRUM: u8 = 64;

const QUIET_BEAT: Beat = &[(CLOSED, b"x..............."), (OPEN, b"........x.......")];
const QUIET: Style = Style {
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
    beat: QUIET_BEAT,
    fill: QUIET_BEAT,
};
const FULL_BEAT: Beat = &[
    (CLOSED, b"x..............."),
    (OPEN, b"........x......."),
    (LOW_HAND_DRUM, b"-...........-..."),
    (HIGH_HAND_DRUM, b"......-........."),
];
const FULL: Style = Style {
    has_strings: true,
    beat: FULL_BEAT,
    fill: FULL_BEAT,
    ..QUIET
};

pub const LAO_DUANG_DUEAN: Song = Song {
    file_name: "ลาวดวงเดือน.kar",
    names: ["@Tลาวดวงเดือน", "@Tกรมหมื่นพิไชยมหินทโรดม"],
    about: "@IWords and tune by Prince Phenphatthanaphong, arranged for Qaraoke",
    beats_in_bar: 4,
    step: SIXTEENTH,
    pickup: 2 * BEAT,
    tempo: 88,
    slower: [84, 78, 70],
    // Both are a dulcimer, the nearest that General MIDI has to a khim.
    guitar: 16,
    bells: 16,
    sections: &[
        Section::played(&QUIET, BREAK_CHORDS.split_at(2).1, &[("", MOON)]),
        Section::sung(&QUIET, FIRST_CHORDS, FIRST),
        Section::played(&FULL, BREAK_CHORDS, &[("", WORRY), ("", MOON)]),
        Section::sung(&FULL, SECOND_CHORDS, SECOND),
        Section::sung(&FULL, THIRD_CHORDS, THIRD),
    ],
    last_chord: A,
    last_hits: &[(OPEN, 84)],
};
