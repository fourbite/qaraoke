//! What the app says about plugins. What a plugin says about itself stands between it, on one line.

use qaraoke_plugins::{DrawsOn, Line, Refusal as NotAReader, Token, Unfit, Use, script::Miss};

use super::{PLUGINS_KEY, REPORT_KEY, Text, songs, text, why_stopped};
use crate::{
    background,
    plugins::{Added, Refusal, State, What},
};

pub const PLUGINS: Text = text("ปลั๊กอิน", "Plugins");
pub const DAMAGED_PLUGIN: Text = text("ปลั๊กอินที่ไฟล์เสียหาย", "A plugin with a damaged file");
pub const ADD_PLUGIN: Text = text("เพิ่มปลั๊กอิน", "Add a plugin");
/// Below that row, as long as there is none.
pub const WHAT_FOR: Text = text(
    "ปลั๊กอินเพิ่มหน้าตาหรือเวทีใหม่ หรือเปิดเพลงจากไฟล์แบบอื่น",
    "A plugin adds a new look or a stage, or opens songs in other kinds of files",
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
/// In front of what a plugin says about itself.
pub const SAYS_ITSELF: Text = text("ปลั๊กอินบอกเกี่ยวกับตัวเองว่า", "It says about itself:");
const USES_NOTHING: Text = text(
    "ไม่ใช้เน็ต ไมค์ มือถือของแขก หรือไฟล์อื่นในเครื่อง",
    "It uses no network, no microphone, no phones of guests and no other file of this computer",
);
pub const ALREADY_THERE: Text = text(
    "มีปลั๊กอินนี้อยู่แล้ว ถ้ากดเพิ่มจะเป็นการเปิดใช้",
    "This very file is there already. Adding it only turns it on",
);
pub const USE_PLUGIN: Text = text("เปิดใช้ปลั๊กอินนี้", "Use this plugin");
pub const REMOVE_PLUGIN: Text = text("เอาปลั๊กอินนี้ออก", "Remove this plugin");
pub const SONGS_STAY: Text = text(
    "ไฟล์เพลงยังอยู่ แต่จะร้องได้อีกเมื่อเพิ่มปลั๊กอินนี้กลับมา",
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
    "หยุดอ่านแล้ว เพราะใช้เวลาหรือหน่วยความจำมากเกินไปหลายไฟล์ติดกัน ปิดแล้วเปิดเพื่อลองใหม่",
    "It stopped, because it took too much time or memory for many files in a row. Turn it off and on to try again",
);
pub const COPY_LOST: Text = text(
    "ไฟล์ของปลั๊กอินนี้หายหรือเสียหาย เอาออกแล้วเพิ่มใหม่",
    "The file of this plugin is lost or damaged. Remove it and add it again",
);
/// At the end of the row of one that is on, while all are off.
pub const PAUSED: Text = text("พักไว้", "Paused");
/// The same for a script that was stopped.
pub const STOPPED: Text = text("หยุดไว้", "Stopped");
/// Before a script is added.
pub const SCRIPT_HEARS: Text = text(
    "จะรู้ชื่อเพลง เนื้อเพลง ชื่อคนร้อง คะแนน และคิว ค้นเพลงทั้งหมดได้ และจำสิ่งที่รู้ไว้ได้",
    "It hears the title, the words, who sings, the score and the queue. It can search all songs, and remember what it hears",
);
/// The same about what it does.
pub const SCRIPT_DOES: Text = text(
    "จะเข้าคิวได้ครั้งละไม่เกิน 3 เพลง หยุดเพลง ข้ามเพลง ไปช่วงอื่นของเพลง เปลี่ยนคีย์ ความเร็ว และเสียงนำ ขึ้นข้อความ และเล่นเสียงได้ แต่ถ้ามีคนกดปุ่ม คนกดชนะเสมอ",
    "It can have up to 3 songs in the queue, pause, skip, go to another place in the song, change the key, the speed and the guide melody, say a line and play a sound. Whoever presses a key wins",
);
/// The same for a fifth on top.
pub const STAYS_OFF: Text = text(
    "มีปลั๊กอินวาดทับด้านบนครบ 4 ตัวแล้ว เพิ่มได้ แต่ตัวนี้จะปิดอยู่จนกว่าจะปิดตัวอื่น",
    "Four plugins draw on top already, so this one stays off until you turn one of them off",
);
/// In front of a use that no version has so far. The plugin runs without it.
pub const NOT_YET: Text = text("ยังไม่มีในรุ่นนี้:", "Not in this version yet:");
/// The same at the end of its row, and below it.
pub const NOT_YET_HERE: Text = text("ยังไม่มี", "Not yet");
pub const RUNS_WITHOUT: Text = text(
    "ยังไม่มีในรุ่นนี้ ปลั๊กอินทำงานได้โดยไม่ใช้ รุ่นที่มีจะถามก่อน",
    "Not in this version yet. The plugin runs without it, and a version that has it asks first",
);

/// What a script draws on, in the middle of a sentence. In English it has the name that `plugin.json` has for it.
fn place_name(place: DrawsOn) -> Text {
    let thai = match place {
        DrawsOn::Stage => "เวที",
        DrawsOn::Background => "พื้นหลัง",
        DrawsOn::Top => "ด้านบน",
    };
    text(thai, place.code())
}

/// Before a script is added that takes the place of another one.
pub fn goes_for(place: DrawsOn, other: &Text<String>) -> Text<String> {
    let place = place_name(place);
    Text {
        thai: format!("จะใช้{}แทน {}", place.thai, other.thai),
        english: format!("Takes the {} from {}", place.english, other.english),
    }
}

/// Below the name of a plugin, in the place of what it is, when something of it does not show.
pub fn state_of_plugin(state: &State) -> Text<String> {
    match state {
        State::Stopped(why) => stopped_with_error(why),
        State::GaveWay(place, other) => {
            let place = place_name(*place);
            Text {
                thai: format!("{}ปิดอยู่ เพราะตอนนี้ {} ใช้แทน", place.thai, other.thai),
                english: format!(
                    "Its {} is off. {} has that now",
                    place.english, other.english
                ),
            }
        }
        State::OnlyLook => text(
            "เปิดเฉพาะหน้าตา สิ่งที่วาดปิดอยู่",
            "Only its look is on. What it draws is off",
        )
        .into(),
        State::OnlyScript => text(
            "เปิดเฉพาะสิ่งที่วาด หน้าตาปิดอยู่",
            "Only what it draws is on. Its look is off",
        )
        .into(),
    }
}

/// With the error itself, which helps the person who made it.
fn stopped_with_error(why: &Miss) -> Text<String> {
    let Text { thai, english } = why_stopped(why);
    let error = match why {
        Miss::Threw(error) | Miss::Wrong(error) => format!(": {error}"),
        Miss::Late | Miss::Stuck | Miss::TooMuchMemory | Miss::Broken => String::new(),
    };
    Text {
        thai: format!("หยุดไว้จนกว่าจะถึงเพลงหน้า เพราะ{thai}{error}"),
        english: format!("Stopped until the next song: {english}{error}"),
    }
}

/// A text of a package.
pub fn line(line: &Line) -> Text<String> {
    Text {
        thai: line.thai.clone(),
        english: line.english.clone(),
    }
}

/// What a script says at the top of the stage.
pub fn script_says(name: &Line, text: &str) -> Text<String> {
    let [thai, english] = [&name.thai, &name.english].map(|name| [name, text].join(": "));
    Text { thai, english }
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
        thai: format!("ปิดปลั๊กอินทั้งหมดแล้ว กด {PLUGINS_KEY} เพื่อเปิดกลับ"),
        english: format!("All plugins are off. {PLUGINS_KEY} turns them on again"),
    }
}

/// At the start, when the last run did not end normally. `offers_report` is for a problem that nobody heard about yet.
pub fn without_plugins(offers_report: bool) -> Text<String> {
    let mut said = Text {
        thai: format!("ครั้งก่อน Qaraoke ไม่ได้ปิดตามปกติ รอบนี้เลยปิดปลั๊กอินไว้ กด {PLUGINS_KEY} เพื่อเปิดกลับ"),
        english: format!(
            "Last time, Qaraoke did not close as usual, so plugins are off. {PLUGINS_KEY} turns them on"
        ),
    };
    if offers_report {
        said.thai += &format!(" หรือกด {REPORT_KEY} เพื่อแจ้งปัญหา");
        said.english += &format!(", {REPORT_KEY} reports it");
    }
    said
}

/// In letters, for the endings in a row.
const ROOM_FOR_ENDINGS: usize = 20;

fn endings_of(endings: &[String]) -> String {
    let endings: Vec<_> = endings.iter().map(|one| format!(".{one}")).collect();
    endings.join(" ")
}

/// For a row, which has no room for eight long ones: the first of them, and how many more there are.
fn first_endings(endings: &[String]) -> String {
    let mut room = ROOM_FOR_ENDINGS;
    let fits = |one: &&String| {
        let is_first = room == ROOM_FOR_ENDINGS;
        let fits = is_first || one.len() <= room;
        room = room.saturating_sub(one.len());
        fits
    };
    let shown = endings.iter().take_while(fits).count();
    let text = endings_of(&endings[..shown]);
    match endings.len() - shown {
        0 => text,
        more => format!("{text} +{more}"),
    }
}

/// What a plugin is, in a few words for a row. `read` is how many songs it reads.
pub fn kind_of_plugin(added: &Added, read: Option<usize>) -> Text<String> {
    kind_with(added, first_endings, read)
}

fn kind_with(
    added: &Added,
    endings_of: fn(&[String]) -> String,
    read: Option<usize>,
) -> Text<String> {
    let about = match &added.what {
        What::Package {
            has_look, place, ..
        } => return kind_of_package(*has_look, *place),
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

/// A package has one of the two at least.
fn kind_of_package(has_look: bool, place: Option<DrawsOn>) -> Text<String> {
    let draws = match place {
        None => return text("หน้าตา", "A look").into(),
        Some(DrawsOn::Stage) => text("วาดเวที", "the stage"),
        Some(DrawsOn::Background) => text("วาดพื้นหลัง", "the background"),
        Some(DrawsOn::Top) => text("วาดทับด้านบน", "on top"),
    };
    let start = if has_look {
        text("หน้าตา และ", "A look, and draws ")
    } else {
        text("", "Draws ")
    };
    Text {
        thai: [start.thai, draws.thai].concat(),
        english: [start.english, draws.english].concat(),
    }
}

/// Below the name of a plugin: what it is, its version, and who made it. The words of the plugin come last, so that none of them
/// reads like ours.
pub fn about_plugin(added: &Added, read: Option<usize>) -> Text<String> {
    let kind = kind_of_plugin(added, read);
    if added.is_damaged() {
        return kind;
    }
    let by = made_by(added);
    Text {
        thai: [kind.thai, by.thai].join("  "),
        english: [kind.english, by.english].join("  "),
    }
}

/// What it is before it is added, with every ending that it reads.
pub fn kind_offered(added: &Added) -> Text<String> {
    kind_with(added, endings_of, None)
}

pub fn made_by(added: &Added) -> Text<String> {
    let [version, by] = added.facts();
    Text {
        thai: format!("รุ่น {version} โดย {by}"),
        english: format!("Version {version} by {by}"),
    }
}

/// Which of two plugins reads the files that both of them open. The other one `is_later`, or the one that is about to be
/// added is.
pub fn read_instead(endings: &[String], other: &Text<String>, is_later: bool) -> Text<String> {
    let endings = endings_of(endings);
    let Text { thai, english } = other;
    if is_later {
        Text {
            thai: format!("{thai} อ่านไฟล์ {endings} แทน เพราะเปิดทีหลัง"),
            english: format!("{english} reads {endings} instead. It was turned on later"),
        }
    } else {
        Text {
            thai: format!("จะอ่านไฟล์ {endings} แทน {thai}"),
            english: format!("Reads {endings} from now on, in the place of {english}"),
        }
    }
}

pub fn takes_place_of(old: &Added) -> Text<String> {
    let (name, [version, by]) = (old.name(), old.facts());
    Text {
        thai: format!("จะมาแทน {} รุ่น {version} โดย {by} ที่มีอยู่", name.thai),
        english: format!("Takes the place of {} {version} by {by}", name.english),
    }
}

/// When a package has the name for computers of one from somebody else.
pub fn other_maker(old: &Added, new: &Added) -> Text<String> {
    let [old, new] = [old, new].map(Added::maker);
    Text {
        thai: format!("ตัวนี้ทำโดย {new} ไม่ใช่ {old} สิ่งที่เคยตั้งและอนุญาตไว้จะไม่ตามมาด้วย"),
        english: format!(
            "This one is by {new}, not by {old}. What was set and allowed before does not go along"
        ),
    }
}

/// For a plugin that asks for nothing. A reader still gets the files `with` a song.
pub fn uses_nothing(with: &[String]) -> Text<String> {
    if with.is_empty() {
        return USES_NOTHING.into();
    }
    let endings = endings_of(with);
    Text {
        thai: format!(
            "ไม่ใช้เน็ต ไมค์ หรือมือถือของแขก แต่จะอ่านไฟล์ {endings} ที่ชื่อเดียวกับเพลงด้วย และไม่อ่านไฟล์อื่น"
        ),
        english: format!(
            "It uses no network, no microphone and no phones of guests. It also reads the {endings} with the name of a song, and no other file"
        ),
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
pub const STILL_NO: Text = text("ยังไม่ให้ใช้ ตามที่เคยเลือกไว้:", "Stays off, as you chose before:");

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
                thai: format!(
                    "โหลดข้อมูลจาก {place} และส่งสิ่งที่รู้ไปที่นั่นได้ ทั้งเพลงในเครื่อง เพลงที่ร้อง ชื่อคนร้อง คะแนน และข้อความที่แขกเขียน"
                ),
                english: format!(
                    "It can load from {place} and send there what it knows: your songs, which of them are sung, who sings, the scores, and what guests write"
                ),
            };
        }
        Use::Home => text(
            "สั่งงานอุปกรณ์ในเน็ตบ้านได้ เช่น หลอดไฟ และส่งสิ่งที่รู้ไปได้ ทั้งเพลงในเครื่อง เพลงที่ร้อง ชื่อคนร้อง คะแนน และข้อความที่แขกเขียน",
            "It can talk to devices on the home network, such as lamps, and tell them what it knows: your songs, which of them are sung, who sings, the scores, and what guests write",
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

/// The same below its name, which says the place already. It is one line, and a long one gets too small to read.
pub fn below_use(wanted: &Use) -> Text<String> {
    match wanted {
        Use::Network(_) => text(
            "โหลดจากที่นั่น และส่งเพลงในเครื่อง ชื่อคนร้อง คะแนน และข้อความของแขกไปได้",
            "It loads from there, and can send your songs, who sings, scores and what guests write",
        )
        .into(),
        Use::Home => text(
            "สั่งงานได้ และส่งเพลงในเครื่อง ชื่อคนร้อง คะแนน และข้อความของแขกไปได้",
            "It can talk to them, and send your songs, who sings, scores and what guests write",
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
    "ข้อมูลข้างในไม่ครบหรือไม่ถูกต้อง ลองถามคนที่ทำ",
    "It was not made right. Ask who made it",
);

/// Why a plugin is not on, or could not go. Here and below, every reason is named in each `match`, so that a new one does not
/// compile without words.
pub fn refused_plugin(refusal: &Refusal) -> Text<String> {
    if let Some(trouble) = trouble_of_app(refusal) {
        return trouble.into();
    }
    let (why, part) = match refusal {
        Refusal::Package(unfit) => refused_package(unfit),
        Refusal::Reader(why) => refused_reader(why),
        Refusal::TooClose(colors) => return too_close(*colors),
        Refusal::Typeface
        | Refusal::Background(_)
        | Refusal::Sound(_)
        | Refusal::Words(_)
        | Refusal::Picture(..)
        | Refusal::NoRoom
        | Refusal::Damaged
        | Refusal::Folder
        | Refusal::NotSaved
        | Refusal::NotRemoved
        | Refusal::NoLibrary => refused_part(refusal),
    };
    let after = |text: &str| match &part {
        Some(part) => format!("{text}: {part}"),
        None => text.to_owned(),
    };
    Text {
        thai: format!("ใช้ปลั๊กอินนี้ไม่ได้ {}", after(why.thai)),
        english: format!("Cannot use this plugin. {}", after(why.english)),
    }
}

/// What is not the fault of the file.
fn trouble_of_app(refusal: &Refusal) -> Option<Text> {
    match refusal {
        Refusal::Damaged => Some(COPY_LOST),
        Refusal::Folder => Some(NOT_SONGS),
        Refusal::NotSaved => Some(NOT_SAVED),
        Refusal::NotRemoved => Some(NOT_REMOVED),
        Refusal::NoLibrary => Some(NEEDS_LIBRARY),
        Refusal::NoRoom => Some(NO_ROOM),
        Refusal::Package(_)
        | Refusal::Reader(_)
        | Refusal::TooClose(_)
        | Refusal::Typeface
        | Refusal::Background(_)
        | Refusal::Sound(_)
        | Refusal::Words(_)
        | Refusal::Picture(..) => None,
    }
}

const NO_ROOM: Text = text(
    "มีปลั๊กอินวาดทับด้านบนครบ 4 ตัวแล้ว ตัวนี้เลยปิดอยู่ ปิดตัวอื่นก่อน แล้วค่อยเปิดตัวนี้",
    "Four plugins draw on top already, so this one is off. Turn one of them off first",
);
const NOT_SONGS: Text = text(
    "นี่คือโฟลเดอร์ ถ้าเป็นเพลง ให้ใช้ “เพิ่มโฟลเดอร์” ในหน้าตั้งค่า",
    "This is a folder. For songs, use “Add a folder” in the settings",
);
const NOT_SAVED: Text = text(
    "เก็บปลั๊กอินไม่ได้ ดูว่าดิสก์ยังมีที่ว่าง",
    "Cannot keep the plugin. See if the disk still has room",
);
const NOT_REMOVED: Text = text(
    "ลบไฟล์ของปลั๊กอินไม่ได้ ปิดไว้ให้แล้ว ลองเอาออกอีกครั้ง",
    "Cannot delete the file of the plugin. It is off. Try to remove it again",
);
/// Also while the library still opens.
pub const NEEDS_LIBRARY: Text = text(
    "ปลั๊กอินต้องใช้คลังเพลง ซึ่งยังไม่เปิด",
    "Plugins need the library, which is not open",
);

/// A sentence, and the part that it is about.
type Why = (Text, Option<String>);

/// A part of the look or of the script.
fn refused_part(refusal: &Refusal) -> Why {
    match refusal {
        Refusal::Typeface => (
            text(
                "ฟอนต์ของปลั๊กอินเสียหาย หรือขาดตัวอักษรที่จำเป็น",
                "Its typeface is damaged, or misses letters that it needs",
            ),
            None,
        ),
        Refusal::Background(background::Refusal::TooLarge) => (
            text("ภาพพื้นหลังใหญ่เกินไป", "Its background picture is too big"),
            None,
        ),
        Refusal::Background(background::Refusal::Broken | background::Refusal::NotSaved) => (
            text("เปิดภาพพื้นหลังไม่ได้", "Its background picture does not open"),
            None,
        ),
        Refusal::Sound(name) => (
            text(
                "เสียงนี้เปิดไม่ได้ หรือยาวเกิน 10 วินาที",
                "This sound does not open, or is longer than 10 seconds",
            ),
            Some(name.clone()),
        ),
        Refusal::Words(name) => (
            text(
                "เปลี่ยนข้อความที่ไม่มีในแอป",
                "It changes a sentence that the app does not have",
            ),
            Some(name.clone()),
        ),
        Refusal::Picture(name, background::Refusal::TooLarge) => (
            text(
                "ภาพของสคริปต์มีมากหรือใหญ่เกินไป",
                "The pictures of its script are too many or too big",
            ),
            Some(name.clone()),
        ),
        Refusal::Picture(name, background::Refusal::Broken | background::Refusal::NotSaved) => (
            text(
                "เปิดภาพของสคริปต์นี้ไม่ได้",
                "This picture of its script does not open",
            ),
            Some(name.clone()),
        ),
        Refusal::Package(_)
        | Refusal::Reader(_)
        | Refusal::TooClose(_)
        | Refusal::NoRoom
        | Refusal::Damaged
        | Refusal::Folder
        | Refusal::NotSaved
        | Refusal::NotRemoved
        | Refusal::NoLibrary => (ASK_MAKER, None), // untested: these have words of their own, above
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
        Unfit::TooLarge
        | Unfit::TooManyFiles
        | Unfit::BrokenZip
        | Unfit::Unreadable
        | Unfit::NoManifest
        | Unfit::OtherApi(_)
        | Unfit::Empty
        | Unfit::BadScript => return (refused_as_a_whole(unfit), None),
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
        Unfit::BadScript => text(
            "สคริปต์ไม่ใช่ข้อความ หรือใหญ่เกิน 512 KB",
            "Its script is no text, or has more than 512 KB",
        ),
        Unfit::Empty => text("ไม่มีทั้งหน้าตาและสคริปต์", "It has neither a look nor a script"),
        // Those after the first one have a part, and words of their own above.
        Unfit::BrokenZip
        | Unfit::BadId
        | Unfit::BadManifest(_)
        | Unfit::BadLook(_)
        | Unfit::Missing(_)
        | Unfit::BadName(_)
        | Unfit::NoFile(_)
        | Unfit::SameName(_) => NOT_A_PLUGIN,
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
        NotAReader::TooMuchCode
        | NotAReader::NoSection
        | NotAReader::Imports
        | NotAReader::CannotStart
        | NotAReader::Unsupported => return (refused_code(why), None),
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
        // Those after the first one have words of their own above.
        NotAReader::Unsupported
        | NotAReader::OpensOurs(_)
        | NotAReader::Missing(_)
        | NotAReader::BadSection
        | NotAReader::TooLarge
        | NotAReader::OtherApi(_)
        | NotAReader::NotWebAssembly => text(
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
            "Cannot use this plugin. Its texts would be hard to read: {one} is too close to {other}"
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
            Unfit::BadScript,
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
            Refusal::NoRoom,
            Refusal::TooClose([Token::Muted, Token::Surface]),
            Refusal::Typeface,
            Refusal::Background(background::Refusal::TooLarge),
            Refusal::Background(background::Refusal::Broken),
            Refusal::Picture(name(), background::Refusal::TooLarge),
            Refusal::Picture(name(), background::Refusal::Broken),
            Refusal::Sound("start".to_owned()),
            Refusal::Words("hello".to_owned()),
            Refusal::Damaged,
            Refusal::Folder,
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
    fn a_package_says_what_it_has_and_where_it_draws() {
        use DrawsOn::{Background, Stage, Top};
        for (has_look, place, thai, english) in [
            (true, None, "หน้าตา", "A look"),
            (false, Some(Stage), "วาดเวที", "Draws the stage"),
            (false, Some(Background), "วาดพื้นหลัง", "Draws the background"),
            (false, Some(Top), "วาดทับด้านบน", "Draws on top"),
            (
                true,
                Some(Stage),
                "หน้าตา และวาดเวที",
                "A look, and draws the stage",
            ),
        ] {
            let kind = kind_of_package(has_look, place);
            assert_eq!([&*kind.thai, &*kind.english], [thai, english]);
        }
    }

    #[test]
    fn a_row_says_why_something_of_it_does_not_show() {
        let other = Text {
            thai: "รถแห่".to_owned(),
            english: "Truck".to_owned(),
        };
        let gone = |place| state_of_plugin(&State::GaveWay(place, other.clone()));
        let stage = gone(DrawsOn::Stage);
        assert_eq!(stage.thai, "เวทีปิดอยู่ เพราะตอนนี้ รถแห่ ใช้แทน");
        assert_eq!(stage.english, "Its stage is off. Truck has that now");
        let background = gone(DrawsOn::Background).english;
        assert_eq!(background, "Its background is off. Truck has that now");
        // None goes from there, so nobody reads this.
        assert!(gone(DrawsOn::Top).english.contains("top"));
        for (why, reason) in [
            (Miss::Late, "it draws too slowly"),
            (
                Miss::Threw("Error: a".to_owned()),
                "it has a mistake: Error: a",
            ),
            (
                Miss::Wrong("no name".to_owned()),
                "it has a mistake: no name",
            ),
        ] {
            let said = state_of_plugin(&State::Stopped(why)).english;
            assert_eq!(said, format!("Stopped until the next song: {reason}"));
        }
    }

    #[test]
    fn a_row_has_the_first_endings_and_the_number_of_the_others() {
        let first = |endings: &[&str]| {
            let endings: Vec<_> = endings.iter().map(|one| (*one).to_owned()).collect();
            first_endings(&endings)
        };
        assert_eq!(first(&["lrc"]), ".lrc");
        assert_eq!(first(&["lrc", "txt", "abc"]), ".lrc .txt .abc");
        let [ten, eleven] = [10, 11].map(|length| "a".repeat(length));
        assert_eq!(first(&[&ten, &ten]), format!(".{ten} .{ten}"));
        assert_eq!(first(&[&ten, &eleven, "b"]), format!(".{ten} +2"));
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
            (
                Refusal::Picture("a.png".into(), background::Refusal::Broken),
                "a.png",
            ),
            (Refusal::Sound("end".to_owned()), "end"),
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
