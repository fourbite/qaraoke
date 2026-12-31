//! What the app says about plugins. What a plugin says about itself stands between it, on one line.

use qaraoke_plugins::{Line, Refusal as NotAReader, Token, Unfit, Use};

use super::{PLUGINS_KEY, REPORT_KEY, Text, songs, text};
use crate::{
    background,
    plugins::{Added, Refusal, What},
};

pub const PLUGINS: Text = text("ปลั๊กอิน", "Plugins");
pub const DAMAGED_PLUGIN: Text = text("ปลั๊กอินที่ไฟล์เสียหาย", "A plugin with a damaged file");
pub const ADD_PLUGIN: Text = text("เพิ่มปลั๊กอิน", "Add a plugin");
/// Below that row, as long as there is none.
pub const WHAT_FOR: Text = text(
    "ปลั๊กอินเพิ่มหน้าตาใหม่ หรือเปิดเพลงจากไฟล์แบบอื่น",
    "A plugin adds a new look, or opens songs in other kinds of files",
);
pub const DROP_PLUGIN: Text = text(
    "เลือกไฟล์ หรือลากไฟล์มาวางบนหน้าต่าง",
    "Choose a file, or drop one on the window",
);
pub const ADD_QUESTION: Text = text("เพิ่มปลั๊กอินนี้ไหม", "Add this plugin?");
pub const ADD: Text = text("เพิ่ม", "Add");
pub const DO_NOT_ADD: Text = text("ไม่เพิ่ม", "Do not add");
pub const READ_ON: Text = text("อ่านต่อ", "Read on");
pub const NOT_CHECKED: Text = text(
    "Qaraoke ไม่ได้ทำและไม่ได้ตรวจปลั๊กอินนี้ เพิ่มเฉพาะเมื่อเชื่อใจคนที่ให้มา",
    "Qaraoke neither made nor checked this plugin. Add it only when you trust where it is from",
);
pub const USES_NOTHING: Text = text(
    "ไม่ใช้เน็ต ไมค์ มือถือของแขก หรือไฟล์อื่นในเครื่อง",
    "It uses no network, no microphone, no phones of guests and no other file of this computer",
);
pub const ALREADY_THERE: Text = text(
    "มีไฟล์นี้อยู่แล้ว ถ้าเพิ่มก็แค่เปิดใช้",
    "This very file is there already. Adding it only turns it on",
);
pub const USE_PLUGIN: Text = text("เปิดใช้ปลั๊กอินนี้", "Use this plugin");
pub const REMOVE_PLUGIN: Text = text("เอาปลั๊กอินนี้ออก", "Remove this plugin");
pub const SONGS_STAY: Text = text(
    "ไฟล์เพลงยังอยู่ แต่ร้องไม่ได้จนกว่าจะเพิ่มปลั๊กอินใหม่",
    "The songs stay as files, and wait until the plugin is added again",
);
pub const ANSWERS_GO: Text = text(
    "สิ่งที่ตั้งไว้ในปลั๊กอินนี้จะหายไปด้วย",
    "What was set for this plugin goes too",
);
pub const REMOVE_PLUGIN_QUESTION: Text = text("เอาปลั๊กอินนี้ออกไหม", "Remove this plugin?");
pub const YES: Text = text("ให้ใช้", "Yes");
pub const NO: Text = text("ไม่ให้ใช้", "No");
pub const PRESS_TO_WRITE: Text = text("Enter แก้", "Enter to write");
pub const SAVE: Text = text("เก็บ", "Save");
pub const NO_ANSWER: Text = text("ว่างไว้", "Empty");
pub const NO_PLUGINS: Text = text("ยังไม่มีปลั๊กอิน", "There are no plugins yet");
pub const GIVEN_UP: Text = text(
    "หยุดอ่านแล้ว เพราะช้าเกินไปหลายไฟล์ติดกัน ปิดแล้วเปิดเพื่อลองใหม่",
    "It stopped, because it was too slow for many files in a row. Turn it off and on to try again",
);
pub const COPY_LOST: Text = text(
    "ไฟล์ของปลั๊กอินนี้หายหรือเสียหาย เอาออกแล้วเพิ่มใหม่",
    "The file of this plugin is lost or damaged. Remove it and add it again",
);
/// At the end of the row of one that is on, while all are off.
pub const PAUSED: Text = text("พักไว้", "Waits");

/// A text of a package.
pub fn line(line: &Line) -> Text<String> {
    Text {
        thai: line.thai.clone(),
        english: line.english.clone(),
    }
}

/// How many are on, in the row that leads to them.
pub fn plugins(on: usize, all: usize) -> Text<String> {
    if all == 0 {
        return text("ยังไม่มี", "None").into();
    }
    Text {
        thai: format!("เปิด {on} จาก {all}"),
        english: format!("{on} of {all} on"),
    }
}

/// On every screen, when one key turned all of them off, or on again.
pub fn all_plugins(are_off: bool) -> Text<String> {
    if !are_off {
        return text("เปิดปลั๊กอินกลับแล้ว", "The plugins are on again").into();
    }
    Text {
        thai: format!("ปิดปลั๊กอินทั้งหมดแล้ว {PLUGINS_KEY} เปิดกลับ"),
        english: format!("All plugins are off. {PLUGINS_KEY} turns them on again"),
    }
}

/// At the start, when the last run did not end normally. `offers_report` is for a problem that nobody heard about yet.
pub fn without_plugins(offers_report: bool) -> Text<String> {
    let mut said = Text {
        thai: format!("ครั้งก่อน Qaraoke ไม่ได้ปิดตามปกติ รอบนี้เลยปิดปลั๊กอินไว้ {PLUGINS_KEY} เปิดกลับ"),
        english: format!(
            "Last time, Qaraoke did not close as usual, so plugins are off. {PLUGINS_KEY} turns them on"
        ),
    };
    if offers_report {
        said.thai += &format!(" {REPORT_KEY} แจ้งปัญหา");
        said.english += &format!(", {REPORT_KEY} reports it");
    }
    said
}

fn endings_of(endings: &[String]) -> String {
    let endings: Vec<_> = endings.iter().map(|one| format!(".{one}")).collect();
    endings.join(" ")
}

/// What a plugin is, in a few words. `read` is how many songs it reads.
pub fn kind_of_plugin(added: &Added, read: Option<usize>) -> Text<String> {
    let about = match &added.what {
        What::Package {
            has_script: true, ..
        } => return text("หน้าตาและสคริปต์", "A look and a script").into(),
        What::Package { .. } => return text("หน้าตา", "A look").into(),
        What::Damaged(_) => return COPY_LOST.into(),
        What::Reader(about) => about,
    };
    let endings = endings_of(&about.opens);
    let mut kind = Text {
        thai: format!("อ่านไฟล์ {endings}"),
        english: format!("Reads {endings}"),
    };
    if let Some(read) = read.map(songs) {
        kind.thai += &format!(" {}", read.thai);
        kind.english += &format!(", {}", read.english);
    }
    kind
}

/// Below the name of a plugin: its version, who made it, and what it is.
pub fn about_plugin(added: &Added, read: Option<usize>) -> Text<String> {
    let kind = kind_of_plugin(added, read);
    if added.is_damaged() {
        return kind;
    }
    let [version, by] = added.facts();
    Text {
        thai: format!("{version}  โดย {by}  {}", kind.thai),
        english: format!("{version}  by {by}  {}", kind.english),
    }
}

/// When another plugin that was turned on later reads some of its files.
pub fn read_by_another(endings: &[String], other: &Text<String>) -> Text<String> {
    let endings = endings_of(endings);
    Text {
        thai: format!("{} อ่านไฟล์ {endings} แทน เพราะเปิดทีหลัง", other.thai),
        english: format!(
            "{} reads {endings} instead. It was turned on later",
            other.english
        ),
    }
}

pub fn takes_place_of(old: &Added) -> Text<String> {
    let (name, [version, by]) = (old.name(), old.facts());
    Text {
        thai: format!("แทนที่ {} รุ่น {version} โดย {by} ที่มีอยู่", name.thai),
        english: format!("Takes the place of {} {version} by {by}", name.english),
    }
}

/// After that has happened. The first version is the old one.
pub fn took_place_of([old, new]: &[String; 2]) -> Text<String> {
    let thai = ["รุ่น ", new, " มาแทนรุ่น ", old, " แล้ว"].concat();
    let english = ["Version ", new, " took the place of ", old].concat();
    Text { thai, english }
}

/// In front of the license of a plugin.
pub const LICENSE: Text = text("สัญญาอนุญาต", "License:");
/// In front of the page of a plugin.
pub const READ_MORE: Text = text("อ่านเพิ่มที่", "More at");
/// In front of a use that the version before did not have.
pub const NEW_USE: Text = text("ใหม่ในรุ่นนี้:", "New in this version:");
/// In front of one that somebody took back from the version before.
pub const STILL_NO: Text = text("ยังไม่ให้ใช้เหมือนเดิม:", "Stays off, as you chose before:");

/// These words, and then this.
pub fn before(words: Text, rest: &Text<String>) -> Text<String> {
    let [thai, english] =
        [(words.thai, &rest.thai), (words.english, &rest.english)].map(|(a, b)| [a, b].join(" "));
    Text { thai, english }
}

/// The name of what a plugin may use, in its row.
pub fn use_name(wanted: &Use) -> Text<String> {
    match wanted {
        Use::Network(place) => Text {
            thai: format!("เน็ต {place}"),
            english: format!("Network: {place}"),
        },
        Use::Home => text("อุปกรณ์ในบ้าน", "Devices at home").into(),
        Use::Phones => text("มือถือของแขก", "Phones of guests").into(),
        Use::Microphone => text("ไมค์", "Microphone").into(),
    }
}

/// What a yes to it means.
pub fn may_use(wanted: &Use) -> Text<String> {
    let text = match wanted {
        Use::Network(place) => {
            return Text {
                thai: format!("โหลดข้อมูลจาก {place} และส่งไปที่นั่นได้ ทั้งเพลงที่ร้อง ใครร้อง และสิ่งที่แขกเขียน"),
                english: format!(
                    "It can load from {place} and send there: which songs are sung, who sings, and what guests write"
                ),
            };
        }
        Use::Home => text(
            "คุยกับอุปกรณ์ในวงเน็ตของบ้านได้ เช่น ไฟ",
            "It can talk to devices on the home network, such as lamps",
        ),
        Use::Phones => text(
            "เพิ่มปุ่มกับช่องเขียนข้อความบนมือถือของแขก และอ่านสิ่งที่แขกส่งมาได้",
            "It can put buttons and a line to write in on the phones of guests, and read what they send",
        ),
        Use::Microphone => text(
            "รู้ว่าคนร้องเสียงดังแค่ไหนและสูงแค่ไหน แต่ไม่ได้ยินเสียง",
            "It hears how loud and how high somebody sings, and never the sound",
        ),
    };
    text.into()
}

/// The same below its name, which says the place already.
pub fn below_use(wanted: &Use) -> Text<String> {
    match wanted {
        Use::Network(_) => text(
            "โหลดข้อมูลจากที่นั่น และส่งไปได้ ทั้งเพลงที่ร้อง ใครร้อง และสิ่งที่แขกเขียน",
            "It loads from there, and can send which songs are sung, who sings, and what guests write",
        )
        .into(),
        _ => may_use(wanted),
    }
}

const TOO_LARGE: Text = text(
    "ไฟล์ใหญ่เกิน 16 MB หรือแตกออกมาแล้วเกิน 32 MB",
    "It has more than 16 MB, or more than 32 MB unpacked",
);
const NOT_A_PLUGIN: Text = text(
    "ไฟล์นี้ไม่ใช่ปลั๊กอิน หรือเสียหาย ปลั๊กอินลงท้ายด้วย .qaraoke หรือ .wasm",
    "The file is no plugin, or is damaged. Plugins end in .qaraoke or .wasm",
);
const NEEDS_NEWER: Text = text(
    "ต้องใช้ Qaraoke รุ่นใหม่กว่านี้",
    "It needs a newer version of Qaraoke",
);
/// What helps when only the person who made it can do something. The part that is wrong comes after it.
const ASK_MAKER: Text = text(
    "ปลั๊กอินทำมาไม่ครบหรือผิด ลองถามคนที่ทำ",
    "It was not made right. Ask who made it",
);

/// Why a plugin is not on, or could not go.
pub fn refused_plugin(refusal: &Refusal) -> Text<String> {
    if let Some(trouble) = trouble_of_app(refusal) {
        return trouble.into();
    }
    let (why, part) = match refusal {
        Refusal::Package(unfit) => refused_package(unfit),
        Refusal::Reader(why) => refused_reader(why),
        Refusal::TooClose(colors) => return too_close(*colors),
        _ => refused_look(refusal),
    };
    let after = |text: &str| match &part {
        Some(part) => format!("{text}: {part}"),
        None => text.to_owned(),
    };
    Text {
        thai: format!("ใช้ปลั๊กอินนี้ไม่ได้ {}", after(why.thai)),
        english: format!("This plugin does not fit. {}", after(why.english)),
    }
}

/// What is not the fault of the file.
fn trouble_of_app(refusal: &Refusal) -> Option<Text> {
    match refusal {
        Refusal::Damaged => Some(COPY_LOST),
        Refusal::NotSaved => Some(NOT_SAVED),
        Refusal::NotRemoved => Some(NOT_REMOVED),
        Refusal::NoLibrary => Some(NEEDS_LIBRARY),
        _ => None,
    }
}

const NOT_SAVED: Text = text(
    "เก็บปลั๊กอินไม่ได้ ดูว่าดิสก์ยังมีที่ว่าง",
    "Cannot keep the plugin. See if the disk still has room",
);
const NOT_REMOVED: Text = text(
    "ลบไฟล์ของปลั๊กอินไม่ได้ ปิดไว้ให้แล้ว ลองเอาออกอีกครั้ง",
    "Cannot delete the file of the plugin. It is off. Try to remove it again",
);
const NEEDS_LIBRARY: Text = text(
    "ปลั๊กอินต้องใช้คลังเพลง ซึ่งยังไม่เปิด",
    "Plugins need the library, which is not open",
);

/// A sentence, and the part that it is about.
type Why = (Text, Option<String>);

fn refused_look(refusal: &Refusal) -> Why {
    match refusal {
        Refusal::Typeface => (
            text(
                "ตัวอักษรของปลั๊กอินเสียหาย หรือขาดตัวที่ต้องมี",
                "Its typeface is damaged, or misses letters that it needs",
            ),
            None,
        ),
        Refusal::Background(background::Refusal::TooLarge) => (
            text("ภาพพื้นหลังใหญ่เกินไป", "Its background picture is too big"),
            None,
        ),
        Refusal::Background(_) => (
            text("เปิดภาพพื้นหลังไม่ได้", "Its background picture does not open"),
            None,
        ),
        Refusal::Sound(name) => (
            text(
                "เสียงนี้เปิดไม่ได้ หรือยาวเกิน 10 วินาที",
                "This sound does not open, or is longer than 10 seconds",
            ),
            Some((*name).to_owned()),
        ),
        Refusal::Words(name) => (
            text(
                "เปลี่ยนข้อความที่ไม่มีในแอป",
                "It changes a sentence that the app does not have",
            ),
            Some(name.clone()),
        ),
        // The others have a sentence of their own.
        _ => (
            text(
                "มีแต่สคริปต์ ซึ่ง Qaraoke รุ่นนี้ยังใช้ไม่ได้",
                "It has only a script, which this version of Qaraoke cannot use yet",
            ),
            None,
        ),
    }
}

fn refused_package(unfit: &Unfit) -> Why {
    let (why, part) = match unfit {
        Unfit::BadId => (ASK_MAKER, "plugin.json, id".to_owned()),
        Unfit::BadManifest(part) => (ASK_MAKER, part_of("plugin.json", part)),
        Unfit::BadLook(part) => (ASK_MAKER, part_of("look", part)),
        Unfit::Missing(name) => (text("ขาดไฟล์นี้", "This file is missing in it"), name.clone()),
        Unfit::BadName(name) | Unfit::NoFile(name) | Unfit::SameName(name) => (
            text("ไฟล์ข้างในนี้ใช้ไม่ได้", "A file in it cannot be used"),
            name.clone(),
        ),
        _ => return (refused_as_a_whole(unfit), None),
    };
    (why, Some(part))
}

/// The ones that are not about a part.
fn refused_as_a_whole(unfit: &Unfit) -> Text {
    match unfit {
        Unfit::TooLarge => TOO_LARGE,
        Unfit::TooManyFiles => text("มีไฟล์ข้างในเกิน 200 ไฟล์", "It has more than 200 files"),
        Unfit::Unreadable => text(
            "อ่านไฟล์ไม่ได้ ดูว่าไดรฟ์ยังต่ออยู่",
            "The file cannot be read. See if its drive is still connected",
        ),
        Unfit::NoManifest => text("ข้างในไม่มีไฟล์ plugin.json", "There is no plugin.json in it"),
        Unfit::OtherApi(_) => NEEDS_NEWER,
        Unfit::Empty => text("ไม่มีทั้งหน้าตาและสคริปต์", "It has neither a look nor a script"),
        _ => NOT_A_PLUGIN,
    }
}

fn part_of(file: &str, part: &str) -> String {
    if part.is_empty() {
        file.to_owned()
    } else {
        format!("{file}, {part}")
    }
}

fn refused_reader(why: &NotAReader) -> Why {
    let (why, part) = match why {
        NotAReader::OpensOurs(ending) => (
            text(
                "Qaraoke อ่านไฟล์แบบนี้เองอยู่แล้ว",
                "Qaraoke reads this kind of file itself",
            ),
            format!(".{ending}"),
        ),
        NotAReader::Missing(part) => (ASK_MAKER, (*part).to_owned()),
        NotAReader::BadSection => (ASK_MAKER, "qaraoke".to_owned()),
        NotAReader::TooLarge => return (TOO_LARGE, None),
        NotAReader::OtherApi(_) => return (NEEDS_NEWER, None),
        NotAReader::NotWebAssembly => return (NOT_A_PLUGIN, None),
        _ => return (refused_code(why), None),
    };
    (why, Some(part))
}

/// The ones about what the code needs.
fn refused_code(why: &NotAReader) -> Text {
    match why {
        NotAReader::TooMuchCode => text("มีโค้ดเกิน 1 MB", "It has more than 1 MB of code"),
        NotAReader::NoSection => text(
            "ไฟล์นี้ไม่ได้ทำมาสำหรับ Qaraoke",
            "The file was not made for Qaraoke",
        ),
        NotAReader::Imports => text(
            "ต้องการสิ่งที่ปลั๊กอินใช้ไม่ได้ เช่น ไฟล์หรือเน็ต",
            "It wants something that it cannot get, such as files or the network",
        ),
        NotAReader::CannotStart => text("เริ่มทำงานไม่ได้", "It does not start"),
        _ => text(
            "ใช้ความสามารถที่ Qaraoke ไม่มี หรือเสียหายข้างใน",
            "It needs something that Qaraoke does not have, or is damaged inside",
        ),
    }
}

fn too_close(colors: [Token; 2]) -> Text<String> {
    // These are the names in the file of the look.
    let [one, other] = colors.map(|token| format!("{token:?}").to_lowercase());
    Text {
        thai: format!("ใช้ปลั๊กอินนี้ไม่ได้ เพราะจะอ่านตัวอักษรไม่ออก สี {one} กับ {other} ใกล้กันเกินไป"),
        english: format!(
            "This plugin does not fit. Its texts would be hard to read: {one} is too close to {other}"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every reason to refuse a plugin, and why one did not go.
    fn refusals() -> Vec<Refusal> {
        let name = || "a.txt".to_owned();
        let packages = [
            Unfit::TooLarge,
            Unfit::TooManyFiles,
            Unfit::BrokenZip,
            Unfit::Unreadable,
            Unfit::BadName(name()),
            Unfit::NoManifest,
            Unfit::BadManifest("uses"),
            Unfit::BadManifest(""),
            Unfit::OtherApi(2),
            Unfit::BadId,
            Unfit::Empty,
            Unfit::BadLook("words"),
            Unfit::BadLook(""),
            Unfit::Missing(name()),
        ];
        let readers = [
            NotAReader::TooMuchCode,
            NotAReader::Unsupported,
            NotAReader::NoSection,
            NotAReader::BadSection,
            NotAReader::OpensOurs("kar".to_owned()),
            NotAReader::Imports,
            NotAReader::Missing("memory"),
            NotAReader::CannotStart,
        ];
        let others = [
            Refusal::NoLook,
            Refusal::TooClose([Token::Muted, Token::Surface]),
            Refusal::Typeface,
            Refusal::Background(background::Refusal::TooLarge),
            Refusal::Background(background::Refusal::Broken),
            Refusal::Sound("start"),
            Refusal::Words("hello".to_owned()),
            Refusal::Damaged,
            Refusal::NotSaved,
            Refusal::NotRemoved,
            Refusal::NoLibrary,
        ];
        let packages = packages.into_iter().map(Refusal::Package);
        let readers = readers.into_iter().map(Refusal::Reader);
        packages.chain(readers).chain(others).collect()
    }

    #[test]
    fn every_refusal_has_a_sentence_of_its_own_in_both_languages() {
        let all: Vec<_> = refusals().iter().map(refused_plugin).collect();
        for (place, one) in all.iter().enumerate() {
            let is_thai = |letter| ('\u{e00}'..='\u{e7f}').contains(&letter);
            assert!(one.thai.contains(is_thai) && !one.english.contains(is_thai));
            for other in &all[..place] {
                assert!(
                    one.thai != other.thai && one.english != other.english,
                    "{one:?}"
                );
            }
        }
    }

    #[test]
    fn a_refusal_names_the_part_that_is_wrong() {
        for (refusal, part) in [
            (
                Refusal::Package(Unfit::BadManifest("uses")),
                "plugin.json, uses",
            ),
            (Refusal::Package(Unfit::BadManifest("")), "plugin.json"),
            (Refusal::Package(Unfit::BadId), "plugin.json, id"),
            (Refusal::Package(Unfit::BadLook("words")), "look, words"),
            (Refusal::Package(Unfit::Missing("a.png".into())), "a.png"),
            (Refusal::Package(Unfit::NoFile("a.png".into())), "a.png"),
            (Refusal::Package(Unfit::SameName("a.png".into())), "a.png"),
            (Refusal::Reader(NotAReader::OpensOurs("kar".into())), ".kar"),
            (Refusal::Reader(NotAReader::Missing("memory")), "memory"),
            (Refusal::Sound("end"), "end"),
            (Refusal::Words("hello".into()), "hello"),
        ] {
            let Text { thai, english } = refused_plugin(&refusal);
            let part = format!(": {part}");
            assert!(
                thai.ends_with(&part) && english.ends_with(&part),
                "{english}"
            );
        }
        let colors = refused_plugin(&Refusal::TooClose([Token::Muted, Token::Surface]));
        assert!(colors.thai.contains("muted กับ surface"));
        assert!(colors.english.ends_with("muted is too close to surface"));
    }

    #[test]
    fn both_kinds_of_plugins_say_the_same_about_the_same() {
        for (package, reader) in [
            (Unfit::TooLarge, NotAReader::TooLarge),
            (Unfit::BrokenZip, NotAReader::NotWebAssembly),
            (Unfit::OtherApi(2), NotAReader::OtherApi(2)),
        ] {
            let [one, other] = [Refusal::Package(package), Refusal::Reader(reader)];
            assert_eq!(refused_plugin(&one), refused_plugin(&other));
        }
    }
}
