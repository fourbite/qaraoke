//! Why a song does not open. The try-out of the kit for plugins takes this file too, so it needs nothing of the app.

/// The code that the reader, a plugin or the library gives, and what the app says in Thai and in English.
pub const REASONS: &[(&str, &str, &str)] = &[
    (
        "too-large",
        "ไฟล์ใหญ่หรือยาวเกินไป",
        "The file is too big or too long",
    ),
    (
        "music-cut-off",
        "ไฟล์ดนตรีไม่ครบ",
        "A part of the music is missing",
    ),
    ("not-midi", "ไฟล์ดนตรีเสียหาย", "The music file is damaged"),
    (
        "midi-kind",
        "ไฟล์ดนตรีเป็นแบบที่ยังไม่รองรับ",
        "Cannot play this kind of file yet",
    ),
    ("no-notes", "ไฟล์ไม่มีดนตรี", "There is no music in the file"),
    (
        "no-lyrics",
        "ไฟล์ไม่มีเนื้อเพลง",
        "There are no lyrics in the file",
    ),
    (
        "words-missing",
        "ไม่มีไฟล์เนื้อเพลง (.lyr)",
        "The lyrics file (.lyr) is missing",
    ),
    (
        "times-missing",
        "ไม่มีไฟล์จังหวะเนื้อเพลง (.cur)",
        "The timing file (.cur) is missing",
    ),
    (
        "words-cut-off",
        "ไฟล์เนื้อเพลงไม่ครบ",
        "A part of the lyrics is missing",
    ),
    (
        "times-cut-off",
        "ไฟล์จังหวะเนื้อเพลงไม่ครบ",
        "A part of the timing is missing",
    ),
    (
        "words-after-music",
        "เนื้อเพลงส่วนใหญ่มาหลังดนตรีจบ",
        "Most lyrics come after the music",
    ),
    (
        "other-music",
        "ดนตรีในไฟล์เป็นของเพลงอื่นแล้ว",
        "The file has other music now",
    ),
    ("not-a-song", "ไฟล์นี้ไม่ใช่เพลง", "This file is not a song"),
    (
        "name",
        "ชื่อไฟล์มีตัวอักษรที่อ่านไม่ได้",
        "The file name cannot be read",
    ),
    (
        "panic",
        "ไฟล์นี้ทำให้ตัวอ่านเพลงมีปัญหา",
        "The song reader stumbled over it",
    ),
    ("plugin-off", "ปลั๊กอินของเพลงนี้ปิดอยู่", "Its plugin is off"),
    (
        "plugin-steps",
        "ปลั๊กอินใช้เวลากับไฟล์นี้นานเกินไป",
        "The plugin took too long",
    ),
    (
        "plugin-memory",
        "ปลั๊กอินใช้หน่วยความจำมากเกินไป",
        "The plugin ran out of memory",
    ),
    (
        "no-free-memory",
        "เครื่องไม่มีหน่วยความจำเหลือ เดี๋ยวลองใหม่",
        "The computer has no free memory. Tried again later",
    ),
    (
        "plugin-stopped",
        "ปลั๊กอินหยุดทำงานที่ไฟล์นี้",
        "The plugin stopped at this file",
    ),
    (
        "plugin-answer",
        "ปลั๊กอินไม่ได้ส่งเพลงกลับมา",
        "The plugin gave back no song",
    ),
    (
        "plugin-song",
        "เพลงที่ปลั๊กอินส่งมาเสียหาย",
        "The plugin's song is damaged",
    ),
    (
        "plugin-refused",
        "ปลั๊กอินอ่านไฟล์นี้ไม่ได้",
        "The plugin cannot read this file",
    ),
];
