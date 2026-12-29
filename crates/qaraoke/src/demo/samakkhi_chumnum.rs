//! "สามัคคีชุมนุม", which people in Thailand sing to the tune of "Auld Lang Syne" when they part. The words are by
//! M.R. Pia Malakul, เจ้าพระยาพระเสด็จสุเรนทราธิบดี, who died in 1917: the first verse and the chorus. `THIRD_PARTY.md` has
//! the details.

use super::{
    auld_lang_syne::{
        AULD_LANG_SYNE, CHORUS_CHORDS, CHORUS_RISE, CLOSE, FALL, FULL, INTRO, OPENING, RISE, SOFT,
        VERSE_CHORDS, WITHOUT_WORDS,
    },
    band::{Phrase, Section, Song},
};

// The lines are not as long as the ones of Burns, so some begin inside a part of the tune.
const VERSE: &[Phrase] = &[
    (r"\พวก|เรา|เหล่า|มา|ชุม|นุม|/ต่าง|กุม", OPENING),
    ("ใจ|รัก|ส|มัคร|ส|มาน", RISE),
    ("/ล้วน|มิตร|จิต|ชื่น|_|บาน|/ส|ราญ", FALL),
    ("เริง|อยู่|ทุก|ผู้|ทุก|นาม", CLOSE),
];
const CHORUS: &[Phrase] = &[
    (r"\อัน|ความ|_|กลม|_|เกลียว|/กัน|เป็น", FALL),
    ("ใจ|เดียว|ประ|เสริฐ|_|ศรี", CHORUS_RISE),
    ("/ทุก|สิ่ง|ประ|สงค์|จง|ใจ|/จัก|เสร็จ", FALL),
    ("สม|ได้|ด้วย|สา|มัค|คี", CLOSE),
];

pub const SAMAKKHI_CHUMNUM: Song = Song {
    file_name: "สามัคคีชุมนุม.kar",
    names: ["@Tสามัคคีชุมนุม", "@Tเจ้าพระยาพระเสด็จสุเรนทราธิบดี"],
    about: "@IWords by M.R. Pia Malakul, traditional tune, arranged for Qaraoke",
    sections: &[
        INTRO,
        Section::sung(&SOFT, VERSE_CHORDS, VERSE),
        Section::sung(&FULL, CHORUS_CHORDS, CHORUS),
        WITHOUT_WORDS,
        Section::sung(&SOFT, VERSE_CHORDS, VERSE),
        Section::sung(&FULL, CHORUS_CHORDS, CHORUS),
    ],
    ..AULD_LANG_SYNE
};
