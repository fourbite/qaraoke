//! What the app says to somebody who makes a package, on the screen and in the terminal. The words of a script and of its
//! engine stay in English, because they stand like that in the file and on every page about it.

use std::time::Duration;

use qaraoke_plugins::{
    Unfit,
    script::{Limit, Miss, WORDS, What, words::Unknown},
};

use super::{Text, refused_plugin, text, time, why_stopped};
use crate::plugins::Refusal;

/// What is wrong.
pub fn what_is_wrong(refusal: &Refusal) -> Text<String> {
    let part = match refusal {
        Refusal::Package(Unfit::BadManifest(part) | Unfit::BadLook(part)) => part,
        Refusal::Package(Unfit::BadId) => "id",
        _ => return refused_plugin(refusal),
    };
    if part.is_empty() {
        return text(
            "ไฟล์นี้ไม่ใช่ JSON ที่อ่านได้",
            "This file is no JSON that can be read",
        )
        .into();
    }
    Text {
        thai: format!("{part} ไม่มี หรือใช้ค่านี้ไม่ได้"),
        english: format!("{part} is missing, or cannot be what it is"),
    }
}

/// The same for a script.
pub fn what_went_wrong(miss: &Miss) -> Text<String> {
    match miss {
        Miss::Threw(error) | Miss::Wrong(error) => error.clone().into(),
        Miss::Late | Miss::Stuck | Miss::TooMuchMemory | Miss::Broken => {
            let why = why_stopped(miss);
            Text {
                thai: format!("สคริปต์{}", why.thai),
                english: format!("The script does not fit: {}", why.english),
            }
        }
    }
}

type Help = [(&'static str, Text)];

/// How to put a field of `plugin.json` or of the look right, by the last part of its name.
const FIELDS: &Help = &[
    ("api", text("เขียนว่า \"api\": 1", "Write \"api\": 1")),
    (
        "id",
        text(
            "ใช้ a-z ตัวเล็ก ตัวเลข และ - รวม 3 ถึง 40 ตัว เช่น \"id\": \"my-stage\"",
            "Use 3 to 40 small letters a-z, digits and -, such as \"id\": \"my-stage\"",
        ),
    ),
    (
        "name",
        text(
            "เขียนชื่อบรรทัดเดียว ไม่เกิน 40 ตัว เช่น {\"th\": \"เวทีของฉัน\", \"en\": \"My stage\"}",
            "Write a name on one line, up to 40 characters, such as {\"th\": \"เวทีของฉัน\", \"en\": \"My stage\"}",
        ),
    ),
    (
        "about",
        text(
            "เขียนบรรทัดเดียวว่าทำอะไร ไม่เกิน 200 ตัว",
            "Say on one line what it does, in up to 200 characters",
        ),
    ),
    (
        "version",
        text(
            "เขียนในเครื่องหมายคำพูด ไม่เกิน 20 ตัว เช่น \"version\": \"1\"",
            "Write it in quotation marks, up to 20 characters, such as \"version\": \"1\"",
        ),
    ),
    (
        "by",
        text(
            "เขียนชื่อคนทำ ไม่เกิน 40 ตัว",
            "Write who makes it, in up to 40 characters",
        ),
    ),
    (
        "license",
        text(
            "เขียนว่าคนอื่นเอาไปใช้ได้แค่ไหน เช่น \"license\": \"CC0-1.0\"",
            "Write what others may do with it, such as \"license\": \"CC0-1.0\"",
        ),
    ),
    (
        "place",
        text(
            "ใช้ได้แค่ \"stage\", \"background\" หรือ \"top\"",
            "It is \"stage\", \"background\" or \"top\"",
        ),
    ),
    (
        "settings",
        text(
            "แต่ละข้อต้องมี id, name, kind และ start ที่ตรงกับ kind ถามได้ไม่เกิน 8 ข้อ",
            "Each question needs an id, a name, a kind, and a start that fits the kind. There are up to 8",
        ),
    ),
    (
        "uses",
        text(
            "ใช้ได้แค่ network, home, phones และ microphone ถ้าไม่ได้ใช้ ลบออกได้เลย",
            "It can have network, home, phones and microphone. Without any of them, take it out",
        ),
    ),
    (
        "fireworks",
        text(
            "ใส่ 4 สี แต่ละสีเขียนแบบ \"#FFB224\"",
            "It has four colours, each like \"#FFB224\"",
        ),
    ),
    (
        "",
        text(
            "ดูว่าบรรทัดนี้หรือบรรทัดก่อนหน้าขาด , \" หรือวงเล็บหรือเปล่า และหลังตัวสุดท้ายต้องไม่มี ,",
            "See whether a comma, a quotation mark or a bracket is missing in this line or the one before. After the last one there is no comma",
        ),
    ),
];

const IN_LOOK: Text = text(
    "สีเขียนแบบ \"#FFB224\" ส่วนไฟล์เขียนเป็นชื่อไฟล์ในเครื่องหมายคำพูด",
    "A colour is like \"#FFB224\", and a file is its name in quotation marks",
);

/// How to put what a script threw or answered right, by words that are in the error.
const ERRORS: &Help = &[
    (
        "no function called hear",
        text(
            "สคริปต์ต้องมี function hear(event) { … }",
            "A script needs function hear(event) { … }",
        ),
    ),
    (
        "without async",
        text(
            "เอา async ออกจาก hear แล้วตอบด้วย return เลย",
            "Take async away from hear, and give the answer back at once",
        ),
    ),
    (
        "SyntaxError",
        text(
            "ดูว่าบรรทัดนี้หรือบรรทัดก่อนหน้าขาดวงเล็บ เครื่องหมายคำพูด หรือ , หรือเปล่า",
            "See whether a bracket, a quotation mark or a comma is missing in this line or the one before",
        ),
    ),
    (
        "is not defined",
        text(
            "ดูว่าสะกดชื่อนี้ถูกไหม สคริปต์ไม่มี Date, setTimeout, console หรือ fetch",
            "See whether this name is spelled right. A script has no Date, setTimeout, console or fetch",
        ),
    ),
    (
        "call stack size exceeded",
        text(
            "มีฟังก์ชันที่เรียกตัวเองไม่จบ ดูว่าหยุดตอนไหน",
            "A function calls itself without an end. See when it stops",
        ),
    ),
    (
        "the answer is too",
        text(
            "ส่งกลับมาเฉพาะคำที่แอปรู้จัก และให้น้อยลง",
            "Give back only words that the app knows, and less of it",
        ),
    ),
    (
        "a color is not",
        text(
            "เขียนสีด้วย # กับเลขฐานสิบหก 6 ตัว เช่น \"#ffb224\" ถ้าจะให้โปร่งใส ใช้ alpha",
            "Write a colour as # and six digits, such as \"#ffb224\". For see-through there is alpha",
        ),
    ),
    (
        "a place has",
        text(
            "rect กับ image มี 4 ตัวเลข circle มี 3 ตัว จุดกับ at ของ text มี 2 ตัว และต้องไม่เป็น NaN",
            "A rect and an image have 4 numbers, a circle 3, a point and the at of a text 2, and none of them is NaN",
        ),
    ),
    (
        "is not a number",
        text(
            "ดูว่าค่านี้คำนวณมาจากอะไร อาจหารด้วย 0 หรือใช้ค่าที่ยังไม่มี",
            "See what it is made from. Something may be divided by 0, or not be there yet",
        ),
    ),
    (
        "cross each other",
        text(
            "เรียงมุมของ path ไปตามขอบรอบเดียว ไม่ให้เส้นตัดกัน",
            "Name the corners of the path in order, once around its edge",
        ),
    ),
    (
        "a path has",
        text(
            "ใส่ 3 ถึง 100 จุด แบบ [[x, y], [x, y], [x, y]]",
            "Give it 3 to 100 points, like [[x, y], [x, y], [x, y]]",
        ),
    ),
    (
        "from before",
        text(
            "part นี้ต้องมี shapes ในคำตอบของ start ก่อน ถึงจะเว้น shapes ไว้ได้",
            "Give this part its shapes in the answer to start. Only after that it can be without them",
        ),
    ),
    (
        "two parts are called",
        text("ตั้งชื่อ part ไม่ให้ซ้ำกัน", "Give each part a name of its own"),
    ),
    (
        "a shape is one of",
        text(
            "แต่ละรูปต้องมี rect, circle, path, text, image หรือ group อย่างใดอย่างหนึ่ง และมีแค่อย่างเดียว",
            "Each shape has one of rect, circle, path, text, image and group, and only one",
        ),
    ),
    (
        "things to do",
        text(
            "ใส่ใน do ได้ไม่เกิน 8 อย่างต่อหนึ่งคำตอบ",
            "One answer can have up to 8 things in do",
        ),
    ),
    (
        "a thing to do is one of",
        text(
            "แต่ละอย่างใน do มีชื่อเดียว เช่น { say: \"…\" } หรือ { key: 2 }",
            "Each thing in do has one of these names, such as { say: \"…\" } or { key: 2 }",
        ),
    ),
    (
        "has no sound",
        text(
            "เขียนชื่อไฟล์ให้ตรงทุกตัวอักษร ไฟล์ต้องอยู่ในโฟลเดอร์นี้ และลงท้ายด้วย .wav",
            "Write the name of the file letter by letter. It is in this folder, and ends in .wav",
        ),
    ),
    (
        "a move has no to",
        text(
            "บอกด้วยว่าย้ายไปที่ไหน เช่น { move: id, to: 0 } คือเพลงถัดไป",
            "Say where it goes: { move: id, to: 0 } makes it the next one",
        ),
    ),
    (
        "next is only true",
        text(
            "เขียน next: true หรือเอาออก",
            "Write next: true, or leave it out",
        ),
    ),
    (
        "is not true or false",
        text(
            "เขียน true หรือ false โดยไม่มีเครื่องหมายคำพูด",
            "Write true or false, without quotation marks",
        ),
    ),
    (
        "is not a whole number from 0",
        text(
            "ใช้เลขที่แอปบอกมา คือ song จาก found หรือ id จาก queue",
            "Use the number that the app gave: song from found, or id from queue",
        ),
    ),
    (
        "keys are some of",
        text(
            "เขียนแบบ keys: [\"F1\", \"F2\"] ใช้ได้ถึง F8 และไม่ซ้ำกัน",
            "Write keys: [\"F1\", \"F2\"], up to F8 and each once",
        ),
    ),
    (
        "KB to remember",
        text(
            "เก็บไว้เฉพาะที่ต้องใช้ในวันหลัง",
            "Keep only what is needed on another day",
        ),
    ),
    (
        "there are more than",
        text(
            "วาดให้น้อยลง ดูว่าลูปวาดเกินที่ต้องการหรือเปล่า",
            "Draw less. See whether a loop makes more than you want",
        ),
    ),
    (
        "has no picture",
        text(
            "เขียนชื่อไฟล์ให้ตรงทุกตัวอักษร ไฟล์ต้องอยู่ในโฟลเดอร์นี้ และลงท้ายด้วย .png, .jpg หรือ .webp",
            "Write the name of the file letter by letter. It is in this folder, and ends in .png, .jpg or .webp",
        ),
    ),
    (
        "has no place",
        text(
            "ใส่ at เช่น at: [x, y] สำหรับ text หรือ at: [x, y, width, height] สำหรับ image",
            "Give it an at: [x, y] for a text, and [x, y, width, height] for an image",
        ),
    ),
    (
        "is not one line",
        text(
            "เขียนเป็นข้อความบรรทัดเดียว ไม่เกิน 100 ตัว",
            "Make it a text on one line, up to 100 letters",
        ),
    ),
    (
        "groups are more",
        text(
            "ซ้อน group ได้ 4 ชั้น ลองรวมชั้นที่ไม่จำเป็น",
            "Groups go four deep. Put some of them together",
        ),
    ),
    (
        "again is",
        text(
            "เขียน again: true เพื่อวนไปเรื่อย ๆ หรือ again: \"back\" เพื่อไปกลับ",
            "Write again: true to go on and on, or again: \"back\" to go there and back",
        ),
    ),
    ("is not a list", text("ใส่ไว้ใน [ ]", "Put it in [ ]")),
    ("is not an object", text("ใส่ไว้ใน { }", "Put it in { }")),
    (
        "",
        text(
            "แก้บรรทัดนี้แล้วบันทึก ถ้าไม่เห็นว่าผิดตรงไหน ลองเอาสิ่งที่เพิ่งเพิ่มออกก่อน",
            "Put this line right and save. When you cannot see what it is, take away what you added last",
        ),
    ),
];

fn help_in(help: &Help, is_it: impl Fn(&str) -> bool) -> Option<Text> {
    let found = help.iter().find(|(key, _)| is_it(key));
    found.map(|(_, help)| *help)
}

/// How to put it right. `None` when what is wrong says it already.
pub fn help_with(refusal: &Refusal) -> Option<Text> {
    let help = match refusal {
        Refusal::Package(Unfit::NoManifest | Unfit::Empty) => text(
            "เริ่มจากโฟลเดอร์ plugins/start-here ของ Qaraoke ซึ่งมีครบทุกไฟล์",
            "Start from the folder plugins/start-here of Qaraoke, which has all files",
        ),
        Refusal::Package(Unfit::Missing(_)) => text(
            "เอาไฟล์มาใส่ในโฟลเดอร์ หรือแก้ชื่อให้ตรง",
            "Put the file into the folder, or write its name as it is",
        ),
        Refusal::TooClose(_) => text(
            "เปลี่ยนสีหนึ่งในสองสีนี้ให้สว่างขึ้นหรือเข้มขึ้น",
            "Make one of the two brighter or darker",
        ),
        Refusal::Package(unfit) => return help_with_field(unfit),
        _ => return None,
    };
    Some(help)
}

fn help_with_field(unfit: &Unfit) -> Option<Text> {
    let (part, usual) = match unfit {
        Unfit::BadManifest(part) => (*part, None),
        Unfit::BadLook(part) => (*part, Some(IN_LOOK)),
        Unfit::BadId => ("id", None),
        Unfit::OtherApi(_) => ("api", None),
        _ => return None,
    };
    let name = part.rsplit('.').next().unwrap_or(part);
    help_in(FIELDS, |key| key == name).or(usual)
}

pub fn help_with_script(miss: &Miss) -> Text {
    match miss {
        Miss::Threw(error) | Miss::Wrong(error) => {
            // The last one is for everything.
            help_in(ERRORS, |key| error.contains(key)).unwrap_or(DRAW_LESS)
        }
        Miss::Late | Miss::Stuck => DRAW_LESS,
        Miss::TooMuchMemory => text(
            "ดูว่ามีรายการที่ยาวขึ้นเรื่อย ๆ หรือเปล่า เก็บไว้แค่ตัวท้าย ๆ พอ",
            "See whether a list gets longer and longer. Keep only its last ones",
        ),
        Miss::Broken => text("ลองเอาสิ่งที่เพิ่งเพิ่มออกก่อน", "Take away what you added last"),
    }
}

/// For a script that takes too long.
pub const DRAW_LESS: Text = text(
    "วาดของใหญ่แค่ตอน start ส่วนตอน beat วาดใหม่เฉพาะ part เล็ก ๆ และดูว่าลูปจบ",
    "Draw what is large only with start, and with a beat only a small part. See that each loop ends",
);

/// Where something is: the file, the lines that it can be, and the shape of an answer.
pub fn place_of_mistake(
    file: &str,
    lines: &[u32],
    shape: Option<&(String, String)>,
) -> Text<String> {
    let all: Vec<_> = lines.iter().map(u32::to_string).collect();
    let mut place = Text::from(file.to_owned());
    if !all.is_empty() {
        place.thai += &format!(" บรรทัด {}", all.join(" หรือ "));
        place.english += &format!(", line {}", all.join(" or "));
    }
    if let Some((shape, part)) = shape {
        place.thai += &format!(", {shape} ของ part “{part}”");
        place.english += &format!(", {shape} of the part “{part}”");
    }
    place
}

/// When in the song a mistake was.
pub fn moment_of_mistake(at: Duration, what: &What) -> Text<String> {
    let what = what.name();
    let at = time(at);
    Text {
        thai: format!("เกิดขึ้นตอน {what} ที่ {at} ของเพลง"),
        english: format!("That was with {what} at {at} of the song"),
    }
}

/// In the terminal, each time the folder is taken.
pub fn shows_now(name: &Text<String>) -> Text<String> {
    Text {
        thai: format!("{} ขึ้นเวทีแล้ว แก้ไฟล์แล้วบันทึก จะเห็นทันที", name.thai),
        english: format!(
            "{} is on. Change a file and save, and it shows at once",
            name.english
        ),
    }
}

/// In front of the file.
pub const PACKED: Text = text(
    "ส่งไฟล์นี้ให้คนอื่นเพิ่มในหน้าตั้งค่าของ Qaraoke ได้เลย:",
    "Others can add this file in the settings of Qaraoke:",
);

pub const NOT_WRITTEN: Text = text(
    "เขียนไฟล์ไม่ได้ ดูว่าโฟลเดอร์ที่ครอบอยู่เขียนได้ และดิสก์ยังมีที่ว่าง",
    "Cannot write the file. See if the folder around it can be written to, and the disk still has room",
);
pub const TRY_IS_OPEN: Text = text(
    "เปิดคลังเพลงสำหรับลองไม่ได้ อาจมี Qaraoke ที่เปิดด้วย --try อยู่แล้ว",
    "The library for trying does not open. Another Qaraoke may be open with --try",
);
pub const ALL_FITS: Text = text("ผ่านทุกข้อ", "All of it fits");
pub const DOES_NOT_FIT: Text = text("ยังไม่ผ่าน", "Not all of it fits");

/// What has a limit, behind the numbers.
const LIMITS: &[(Limit, Text)] = &[
    (Limit::Files, text("ไฟล์ในแพ็กเกจ", "files in the package")),
    (
        Limit::Packed,
        text("MB ของไฟล์ .qaraoke", "MB of the .qaraoke file"),
    ),
    (Limit::Unpacked, text("MB เมื่อแตกไฟล์", "MB unpacked")),
    (Limit::Script, text("KB ของสคริปต์", "KB of the script")),
    (Limit::Images, text("รูปของสคริปต์", "images for the script")),
    (
        Limit::Pixels,
        text("ล้านพิกเซลของรูปทั้งหมด", "million pixels of all images"),
    ),
    (
        Limit::Start,
        text(
            "ms คำตอบของ start ที่ช้าที่สุด",
            "ms for the slowest answer to start",
        ),
    ),
    (
        Limit::Answer,
        text("ms คำตอบอื่นที่ช้าที่สุด", "ms for the slowest other answer"),
    ),
    (Limit::Parts, text("parts", "parts")),
    (Limit::Shapes, text("รูปร่างในภาพเดียว", "shapes in a picture")),
    (
        Limit::Points,
        text("จุดของ path ในภาพเดียว", "points of paths in a picture"),
    ),
    (
        Limit::Letters,
        text("ตัวอักษรในภาพเดียว", "letters in a picture"),
    ),
    (
        Limit::Covered,
        text(
            "เท่าของจอที่รูปร่างทับกัน เกินนี้จะไม่ถูกวาด",
            "times the screen is covered. What comes after that is not drawn",
        ),
    ),
    (
        Limit::AnswerSize,
        text("KB ของคำตอบที่ใหญ่ที่สุด", "KB for the largest answer"),
    ),
    (
        Limit::Memory,
        text(
            "MB ของหน่วยความจำ รวมตัวรันสคริปต์",
            "MB of memory, with the engine",
        ),
    ),
];

pub fn limit(limit: Limit) -> Text {
    let found = LIMITS.iter().find(|(one, _)| *one == limit);
    found.map_or(text("", ""), |(_, text)| *text)
}

/// Where the app would hold a picture back.
pub fn flashes(at: &[Duration]) -> Text<String> {
    const MOST: usize = 5;
    let mut times: Vec<_> = at.iter().take(MOST).map(|at| time(*at)).collect();
    if at.len() > MOST {
        times.push("…".to_owned());
    }
    let times = times.join(", ");
    Text {
        thai: format!(
            "วาบเกินไป แอปจะหยุดภาพไว้ที่ {times} ให้ของใหญ่เปลี่ยนสีช้า ๆ และให้ขยับตามจังหวะเฉพาะของเล็ก ๆ"
        ),
        english: format!(
            "It flashes. The app would hold the picture back at {times}. Let what is large change slowly, and only something small go with the beat"
        ),
    }
}

/// How dark the app makes the place behind the words, from 0 to 1.
pub fn darkened(shade: f32) -> Text<String> {
    let percent = (shade * 100.).round();
    let [up, down] = WORDS;
    Text {
        thai: format!(
            "ข้อสังเกต: หลังเนื้อเพลงสว่างเกินไป แอปเลยเอาสีดำ {percent}% มาวางไว้ ระหว่าง lyrics.y - {up} * size ถึง lyrics.y + {down} * size ใช้แค่สีที่ไม่สว่างกว่า #2c3050"
        ),
        english: format!(
            "Note: it is too bright behind the words, so the app puts {percent}% black there. From lyrics.y - {up} * size to lyrics.y + {down} * size, use nothing brighter than #2c3050"
        ),
    }
}

pub fn nobody_knows(unknown: &Unknown) -> Text<String> {
    let word = qaraoke_plugins::shown(&unknown.word);
    let mut said = Text {
        thai: format!("ข้อสังเกต: Qaraoke ไม่รู้จักคำว่า {word} เลยข้ามไป"),
        english: format!("Note: Qaraoke does not know {word}, and leaves it out"),
    };
    if let Some(near) = unknown.near {
        said.thai += &format!(" หมายถึง {near} หรือเปล่า");
        said.english += &format!(". Did you mean {near}?");
    }
    said
}
