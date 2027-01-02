//! All interface text, in Thai and in English, so that another language needs a change in one place only.
//!
//! Titles, artists, lyrics and the names of speakers and files are not in here: they are shown as they are.

mod plugins;
mod reasons;

use std::{collections::BTreeMap, time::Duration};

use gpui::{App, Global};
use jiff::civil::Date;
use qaraoke_library::{
    BackupContents, News, OpenError, ScanProgress, SyncContents, SyncFailure, SyncTrouble,
};
use qaraoke_plugins::{Line, script::Miss, shown};
use qaraoke_song::Channel;

use crate::{
    background::Refusal, backups::Failure, host::NotShared, language::Language, microphone::Deaf,
    phones::NoPhones, player::Trouble, programs::ProgramsNow, reader, theme::Theme,
    updates::NoUpdates,
};
use reasons::REASONS;

pub use plugins::*;

/// One text in every language. Leaving one out does not compile.
///
/// What is shown later or for longer keeps all of them, so that it follows when the language changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text<S = &'static str> {
    pub thai: S,
    pub english: S,
}

impl<S> Text<S> {
    pub fn of(&self, language: Language) -> &S {
        match language {
            Language::Thai => &self.thai,
            Language::English => &self.english,
        }
    }
}

impl<S: Clone> Text<S> {
    /// In the language that the app has now.
    pub fn get(&self, cx: &App) -> S {
        self.of(Language::current(cx)).clone()
    }
}

/// What is the same in every language, such as the title of a song.
impl From<String> for Text<String> {
    fn from(name: String) -> Self {
        Self {
            thai: name.clone(),
            english: name,
        }
    }
}

impl From<Text> for Text<String> {
    fn from(text: Text) -> Self {
        Self {
            thai: text.thai.to_owned(),
            english: text.english.to_owned(),
        }
    }
}

const fn text(thai: &'static str, english: &'static str) -> Text {
    Text { thai, english }
}

pub const APP_NAME: &str = "Qaraoke";

/// What is new in a version, in one line, and that version. Each release has another one, see `docs/release.md`.
pub const NEW: (&str, Text) = (
    "0.3.0",
    text(
        "จองเพลงจากมือถือได้ และมีคะแนนให้คนที่ร้องกับไมค์",
        "songs from your guests' phones, and a score for who sings with a microphone",
    ),
);

/// The greeting at midnight, above the year.
pub const HAPPY_NEW_YEAR: Text = text("สวัสดีปีใหม่", "Happy New Year");

/// The sentences that a look can change, with the names it has for them. docs/plugins.md has them too. Each of them has room
/// for 60 letters where it stands, and none says what a key does.
pub const CHANGEABLE: [(&str, Text); 4] = [
    ("next_song", NEXT_SONG),
    ("idle", INVITATION),
    ("summary", SUMMARY),
    ("new_year", HAPPY_NEW_YEAR),
];

/// What the look that is on says in the place of some of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changed(Vec<(Text, Text<String>)>);

impl Global for Changed {}

impl Changed {
    /// Takes each sentence with its name. Gives back the name that is none.
    pub fn new(words: &BTreeMap<String, Line>) -> Result<Self, String> {
        let change = |(name, line): (&String, &Line)| {
            let ours = CHANGEABLE.iter().find(|(known, _)| known == name);
            let (_, ours) = ours.ok_or_else(|| shown(name))?;
            let new = Text {
                thai: line.thai.clone(),
                english: line.english.clone(),
            };
            Ok((*ours, new))
        };
        words.iter().map(change).collect::<Result<_, _>>().map(Self)
    }
}

/// One of [`CHANGEABLE`], as it is now.
pub fn said(text: Text, cx: &App) -> String {
    let changed = cx.try_global::<Changed>();
    let changed = changed.and_then(|it| it.0.iter().find(|(ours, _)| *ours == text));
    changed.map_or_else(|| text.get(cx).to_owned(), |(_, new)| new.get(cx))
}

pub const SEARCH: Text = text(
    "พิมพ์ชื่อเพลง นักร้อง เนื้อเพลง หรือรหัสเพลง",
    "Type a song, a singer, some lyrics or a song code",
);
pub const NOTHING_FOUND: Text = text(
    "ไม่พบเพลงนี้ ลองพิมพ์ชื่อนักร้องหรือท่อนที่จำได้",
    "No such song here. Try the singer or a line you remember",
);
pub const NO_SONGS: Text = text(
    "ยังไม่มีเพลง เพิ่มโฟลเดอร์เพลงของคุณ",
    "No songs yet. Add the folder with your songs",
);
/// The title is the one in the song itself.
pub const TRY_DEMO: Text = text("ลองร้อง Auld Lang Syne", "Try singing Auld Lang Syne");
pub const ADD_FOLDER: Text = text("เพิ่มโฟลเดอร์", "Add a folder");
pub const SING_NOW: Text = text("ร้องเลย", "Sing now");
pub const CLEAR_SEARCH: Text = text("ล้างคำค้น", "Clear search");
pub const TO_STAGE: Text = text("กลับไปร้อง", "Back to the song");
pub const TO_SONGS: Text = text("กลับไปที่เพลง", "Back to the songs");
pub const ALL: Text = text("ทั้งหมด", "All");
pub const FAVOURITES: Text = text("เพลงโปรด", "Favourites");
pub const SUNG_LATELY: Text = text("เพิ่งร้อง", "Sung lately");
pub const SUNG_MOST: Text = text("ร้องบ่อย", "Sung most");
pub const NEVER_SUNG: Text = text("ยังไม่เคยร้อง", "Never sung");
pub const SUNG_LONG_AGO: Text = text("ไม่ได้ร้องมานาน", "Sung long ago");
pub const ALL_SUNG: Text = text(
    "ร้องครบทุกเพลงแล้ว เพลงใหม่จะมาอยู่ที่นี่",
    "You have sung every song. New ones will be here",
);
pub const NONE_LONG_AGO: Text = text(
    "เพลงที่ไม่ได้ร้องเกิน 30 วันจะมาอยู่ที่นี่",
    "Songs you have not sung for 30 days will be here",
);
pub const NOTHING_SUNG: Text = text(
    "ยังไม่มีเพลงที่ร้อง ร้องจบแล้วเพลงจะมาอยู่ที่นี่",
    "Nothing sung yet. The songs you sing will be here",
);
/// For a list that has songs, but none of them is in the library now.
pub const SONGS_GONE: Text = text(
    "เพลงในรายการนี้ไม่ได้อยู่ในคลังแล้ว เพิ่มโฟลเดอร์ของเพลงอีกครั้ง",
    "The songs of this list are not here now. Add their folder again",
);
pub const LISTS: Text = text("รายการเพลง", "Lists");
pub const SONGS: Text = text("เพลง", "Songs");
pub const QUEUE: Text = text("คิว", "Queue");
pub const EMPTY_QUEUE: Text = text("ยังไม่มีเพลงในคิว", "No songs in the queue yet");
pub const ADD_TO_QUEUE: Text = text("เพิ่มในคิว", "Add to queue");
pub const SING_QUEUE: Text = text("ร้องเพลงแรกในคิว", "Start the queue");
pub const MOVE: Text = text("เลื่อน", "Move");
pub const REMOVE: Text = text("เอาออก", "Remove");
/// The hint in the field for a name, and what the key for it does.
pub const WHO_SINGS: Text = text("ใครร้อง", "Who sings");
/// At the head of the queue, and what the key for it does.
pub const TAKE_TURNS: Text = text("สลับคนร้อง", "Taking turns");
pub const USE_NAME: Text = text("ใช้ชื่อนี้", "Use this name");
pub const PICK_NAME: Text = text("เลือกชื่อ", "Pick a name");
pub const DELETE_NAME: Text = text("ลบชื่อ", "Delete the name");
pub const LEAVE_NAME: Text = text("ไม่เปลี่ยน", "Leave it");
pub const SKIPPED: Text = text("ไฟล์ที่ข้าม", "Skipped files");
pub const NOTHING_SKIPPED: Text = text("ไม่มีไฟล์ที่ข้าม", "No skipped files");

pub const SONG_SETTINGS: Text = text("เสียงนำและตัวอักษร", "Guide melody and text");
pub const CHOOSE: Text = text("เลือก", "Choose");
pub const IN_USE: Text = text("ใช้อยู่", "In use");
pub const ENCODING: Text = text("ตัวอักษร", "Text");
pub const GUIDE: Text = text("เสียงนำ", "Guide melody");
pub const GUIDE_ON_OFF: Text = text("เปิดปิดเสียงนำ", "Guide melody on or off");
pub const NOT_READ: Text = text(
    "อ่านเนื้อเพลงแบบนี้ไม่ได้ ใช้แบบเดิมต่อ",
    "The lyrics cannot be read this way. They stay as they were",
);

pub const SETTINGS: Text = text("ตั้งค่า", "Settings");
pub const FOLDERS: Text = text("โฟลเดอร์เพลง", "Folders");
pub const REMOVE_FOLDER: Text = text("Enter เอาออก", "Enter to remove");
pub const LOOK_AGAIN: Text = text("ดูใหม่", "Look again");
pub const NO_NEW_SONGS: Text = text("ไม่มีเพลงใหม่", "No new songs");
pub const COPY: Text = text("Enter คัดลอก", "Enter to copy");
pub const COPIED: Text = text("คัดลอกแล้ว", "Copied");
pub const LICENSES: Text = text("สัญญาอนุญาต", "Licenses");
pub const OPEN: Text = text("Enter เปิด", "Enter to open");
pub const SPEAKER: Text = text("ลำโพง", "Speaker");
/// For a device that was chosen and is not connected.
pub const SPEAKER_AWAY: Text = text(
    "ลำโพงที่เลือกไว้ ยังไม่ได้เชื่อมต่อ",
    "The speaker you chose is not connected",
);
pub const MICROPHONE: Text = text("ไมโครโฟน", "Microphone");
pub const NO_MICROPHONE: Text = text("ไม่ใช้", "Not used");
pub const MICROPHONE_AWAY: Text = text(
    "ไมโครโฟนที่เลือกไว้ ยังไม่ได้เชื่อมต่อ",
    "The microphone you chose is not connected",
);
/// For somebody who thinks about choosing one.
pub const WHEN_IT_LISTENS: Text = text(
    "ฟังเฉพาะตอนเพลงเล่น และไม่บันทึกเสียง",
    "Listens only while a song plays, and never saves the sound",
);
/// Next to a dot on every screen, for as long as it does.
pub const LISTENING: Text = text("ฟังอยู่", "Listening");
pub const SCORE: Text = text("คะแนน", "Score");
/// The row of the score while there is no microphone.
pub const SCORE_NEEDS_MICROPHONE: Text =
    text("ปิด เลือกไมโครโฟนก่อน", "Off. Choose a microphone first");
/// Next to every score.
pub const EXPERIMENTAL: Text = text("ทดลอง", "experimental");
pub const SCORE_DEPENDS: Text = text(
    "ขึ้นอยู่กับไมโครโฟน เสียงในห้อง และเสียงนำของเพลง",
    "It depends on the microphone, the room and the guide melody of the song",
);
/// Leaves the page of the score when no song waits.
pub const GO_ON: Text = text("ไปต่อ", "Go on");

/// The sentence below a score. It is kind about every one.
pub fn about_score(score: u8) -> Text {
    match score {
        90.. => text(
            "เพราะมาก ร้องถูกแทบทุกโน้ต",
            "Wonderful, you hit nearly every note",
        ),
        70..90 => text(
            "เพราะเลย ฟังแล้วอยากร้องตาม",
            "Lovely, it makes us want to sing along",
        ),
        50..70 => text("ร้องได้ดี เพลงนี้เข้ากับคุณ", "Nicely sung, this song suits you"),
        _ => text("สนุกจัง ขอบคุณที่ร้องให้ฟัง", "That was fun, thank you for singing"),
    }
}

/// Before macOS 13 the settings had another name and other parts, so this has only the words that both have.
const REFUSED_MACOS: Text = text(
    "Qaraoke ใช้ไมโครโฟนไม่ได้ เปิดได้ที่ การตั้งค่าของ macOS ในส่วนความเป็นส่วนตัว > ไมโครโฟน",
    "Qaraoke may not use the microphone. Allow it in the settings of macOS, under Privacy > Microphone",
);
const REFUSED_WINDOWS: Text = text(
    "Qaraoke ใช้ไมโครโฟนไม่ได้ เปิดได้ที่ การตั้งค่า > ความเป็นส่วนตัวและความปลอดภัย > ไมโครโฟน",
    "Qaraoke may not use the microphone. Allow it in Settings > Privacy & security > Microphone",
);
const CHOOSE_AGAIN: Text = text(
    "เลือกไมโครโฟนอีกครั้งเพื่ออนุญาต",
    "Choose the microphone again to allow it",
);

/// What to do when the chosen microphone does not listen.
pub fn deaf(deaf: Deaf) -> Text {
    match deaf {
        // untested: here, the CI on Windows runs it
        Deaf::Refused if cfg!(windows) => REFUSED_WINDOWS,
        Deaf::Refused => REFUSED_MACOS,
        Deaf::Forgotten => CHOOSE_AGAIN,
    }
}

pub const UPDATES: Text = text("อัปเดตเอง", "Update by itself");
/// What goes over the network, and where to.
pub const UPDATES_ON: Text = text(
    "เปิด ถามแค่ GitHub ว่ามีรุ่นไหนบ้าง",
    "On. Asks only GitHub for the list of versions",
);
pub const UPDATES_OFF: Text = text("ปิด ไม่ใช้อินเทอร์เน็ตเลย", "Off. Nothing goes over the internet");
/// Whether the app updates itself, or why it cannot, and what to do then.
pub fn updates(is_on: Result<bool, NoUpdates>) -> Text {
    match is_on {
        Ok(true) => UPDATES_ON,
        Ok(false) => UPDATES_OFF,
        Err(NoUpdates::Built) => text(
            "อัปเดตเองไม่ได้ เพราะแอปนี้สร้างเอง",
            "It cannot. Somebody built this app",
        ),
        Err(NoUpdates::Second) => text(
            "ตั้งค่าใน Qaraoke ที่เปิดไว้ก่อน",
            "Set in the Qaraoke that was opened first",
        ),
        Err(NoUpdates::Misplaced) => text(
            "อัปเดตเองไม่ได้ ย้ายแอปไปที่ Applications ก่อน",
            "Not here. Move the app to Applications first",
        ),
        Err(NoUpdates::Fixed) => text(
            "อัปเดตเองไม่ได้ ดูรุ่นใหม่ที่ GitHub",
            "It cannot. Look for new versions on GitHub",
        ),
    }
}
pub const WHAT_IS_NEW: Text = text("มีอะไรใหม่", "What is new");
pub const VOLUME: Text = text("ความดัง", "Volume");
pub const LYRIC_DELAY: Text = text("จังหวะเนื้อเพลง", "Lyric timing");
pub const TEST: Text = text("Enter ทดสอบ", "Enter to test");
pub const END_TEST: Text = text("Enter หยุดทดสอบ", "Enter to stop");
pub const TEST_HINT: Text = text(
    "กด Left/Right จนไฟกะพริบพร้อมเสียงกลอง",
    "Press Left/Right until the light blinks with the drum",
);
pub const SOUND_FONT: Text = text("เสียงเครื่องดนตรี", "Instruments");
pub const NO_FILE: Text = text("ยังไม่ได้เลือก", "None yet");
pub const CHOOSE_FILE: Text = text("เลือกไฟล์", "Choose a file");
pub const SOUND_FONT_REFUSED: Text = text(
    "เปิดไฟล์เสียงเครื่องดนตรีนี้ไม่ได้ ใช้ไฟล์เดิมต่อ",
    "This instrument file does not open. The one from before stays",
);
pub const LYRICS_ON: Text = text("จอเนื้อเพลง", "Lyrics on");
pub const SAME_DISPLAY: Text = text("จอเดียวกัน", "The same display");
/// Says why there is no choice.
pub const ONLY_DISPLAY: Text = text(
    "จอเดียวกัน เพราะต่ออยู่จอเดียว",
    "The same display, there is no other",
);
/// For a display whose name the system does not say.
pub const OTHER_DISPLAY: Text = text("อีกจอ", "Another display");
pub const THEME: Text = text("ธีม", "Theme");
pub const BACKGROUND: Text = text("ภาพพื้นหลัง", "Background picture");
/// What the arrow keys and Enter are for on that row.
pub const CHANGE_OR_CHOOSE_FILE: Text = text("Left/Right, เลือกไฟล์", "Left/Right, choose a file");
pub const MOVING_PICTURE: Text = text("ขยับตามเพลง", "Moves with the music");
pub const YOUR_PICTURE: Text = text("ภาพของคุณ", "Your own picture");
pub const COUNTDOWN: Text = text("นับถอยหลังปีใหม่", "New year countdown");
pub const TRY: Text = text("ลองดูการนับถอยหลัง", "Try the countdown");
pub const GUESS: Text = text("ทายเพลงบนหน้านาฬิกา", "Guess the song");
/// The switch for phones, and what it asks the first time.
pub const PHONES: Text = text("ให้มือถือจองเพลง", "Songs from phones");
pub const PHONES_QUESTION: Text = text(
    "ทุกคนใน Wi-Fi เดียวกันที่มีโค้ดจองเพลงได้",
    "For everyone in this Wi-Fi with the code",
);
pub const TURN_ON: Text = text("Enter เปิดเลย", "Enter to turn on");
pub const PHONES_INVITED: Text = text("สแกนเพื่อจองเพลง", "Scan to add a song");
pub const SCAN_OR_TYPE: Text = text(
    "สแกนด้วยมือถือ หรือพิมพ์ที่อยู่นี้ในเบราว์เซอร์",
    "Scan it with a phone, or type this into its browser",
);
/// Nobody can say from here why a phone does not get through.
pub const NO_PHONE_YET: Text = text(
    "มือถือเปิดไม่ได้? ดูว่าใช้ Wi-Fi เดียวกับคอมพิวเตอร์ ไฟร์วอลล์ให้ Qaraoke รับการเชื่อมต่อ และปิด VPN แล้ว",
    "A phone cannot open it? See that it has the same Wi-Fi as this computer, that the firewall lets Qaraoke take connections, and that no VPN is on",
);
pub const CHANGE_CODE: Text = text(
    "ให้มือถือทุกเครื่องออก แล้วใช้โค้ดใหม่",
    "Send all phones away and make a new code",
);
pub const CODE_CHANGED: Text = text(
    "มือถือทุกเครื่องออกแล้ว มีโค้ดใหม่",
    "All phones are out. There is a new code",
);
/// Whether phones can join, and how many are there. `None` for the moment before they can.
pub fn phones(count: Option<usize>) -> Text<String> {
    match count {
        None => OPENING.into(),
        Some(0) => text("เปิด ยังไม่มีมือถือ", "On, no phones yet").into(),
        Some(count) => Text {
            thai: format!("เปิด มีมือถือ {count} เครื่อง"),
            english: format!("On, {}", self::count(count, "phone", "phones")),
        },
    }
}
/// The name of every program, before what it says at the top of the stage.
pub const PROGRAM: Text = text("โปรแกรม", "Program");
/// The switch for programs on this computer, and what it asks the first time.
pub const PROGRAMS: Text = text("ให้โปรแกรมในเครื่องนี้ต่อได้", "Programs on this computer");
pub const PROGRAMS_QUESTION: Text = text(
    "โปรแกรมที่มีโค้ดจะรู้ชื่อคนร้องและสั่งเพลงได้",
    "One with the code hears who sings and can change the songs",
);
/// Whether they can come in, and how many are in.
pub fn programs(now: ProgramsNow) -> Text<String> {
    match now {
        ProgramsNow::Off => on_or_off(false).into(),
        ProgramsNow::OffWithPlugins => text("ปิดไว้พร้อมปลั๊กอินทั้งหมด", "Off, like all plugins").into(),
        ProgramsNow::Refused => text("เปิดไม่ได้", "Cannot open").into(),
        ProgramsNow::Starting => OPENING.into(),
        ProgramsNow::On(0) => text("เปิด ยังไม่มีโปรแกรม", "On, no programs yet").into(),
        ProgramsNow::On(count) => Text {
            thai: format!("เปิด มี {count} โปรแกรม"),
            english: format!("On, {}", self::count(count, "program", "programs")),
        },
    }
}
pub const NO_PROGRAMS: Text = text(
    "โปรแกรมต่อไม่ได้ เพราะพอร์ต 5273 ไม่ว่าง ปิดโปรแกรมที่ใช้พอร์ตนี้ แล้วปิดและเปิดสวิตช์อีกครั้ง",
    "Programs cannot connect, because port 5273 is taken. Close what uses it, then turn this off and on again",
);
pub const COPY_CODE: Text = text("Enter คัดลอกโค้ด", "Enter to copy the code");
pub const CODE_IS_A_KEY: Text = text(
    "ใครมีโค้ดนี้ก็สั่งเพลงได้ ใส่เฉพาะในโปรแกรมของคุณ",
    "Whoever has this code can change the songs. Put it only into your own programs",
);
pub const CHANGE_PROGRAM_CODE: Text = text(
    "ให้ทุกโปรแกรมออก แล้วใช้โค้ดใหม่",
    "Send all programs away and make a new code",
);
pub const NEW_CODE_QUESTION: Text = text(
    "ต้องใส่โค้ดใหม่ในทุกโปรแกรม",
    "Every program will need the new code",
);
pub const USE_NEW_CODE: Text = text("Enter ใช้โค้ดใหม่", "Enter for a new code");
pub const CODE_IS_NEW: Text = text("มีโค้ดใหม่แล้ว", "There is a new code");
const NO_NETWORK: Text = text(
    "คอมพิวเตอร์ยังไม่ได้ต่อ Wi-Fi หรือเน็ตบ้าน ต่อแล้วเปิดให้มือถือจองอีกครั้ง",
    "This computer is in no home network. Connect it to your Wi-Fi, then turn phones on again",
);
const UNKNOWN_NETWORK: Text = text(
    "ไม่แน่ใจว่าเน็ตไหนคือเน็ตบ้าน ปิด VPN แล้วต่อ Wi-Fi หรือสายแลนกับคอมพิวเตอร์โดยตรง จากนั้นเปิดอีกครั้ง",
    "It is not clear which network is yours. Turn off any VPN, connect this computer itself to Wi-Fi or a cable, then turn phones on again",
);
const PHONES_REFUSED: Text = text(
    "เปิดให้มือถือจองไม่ได้ ดูว่าไฟร์วอลล์ให้ Qaraoke รับการเชื่อมต่อ แล้วลองอีกครั้ง",
    "Phones cannot join. See that the firewall lets Qaraoke take connections, then try again",
);
const NETWORK_LOST: Text = text(
    "Wi-Fi หลุดหรือเปลี่ยนไป จึงปิดการจองจากมือถือ ต่อแล้วเปิดอีกครั้ง",
    "The Wi-Fi went away or is another one, so phones are off. Connect it, then turn them on again",
);
/// Why phones cannot join, and what to do.
pub fn no_phones(why: NoPhones) -> Text {
    match why {
        NoPhones::NoNetwork => NO_NETWORK,
        NoPhones::Unknown => UNKNOWN_NETWORK,
        NoPhones::Refused => PHONES_REFUSED,
        NoPhones::Lost => NETWORK_LOST,
    }
}
pub const HISTORY: Text = text("ประวัติการร้อง", "What was sung");
pub const CLEAR_HISTORY: Text = text("ล้างประวัติ", "Clear the history");
pub const CLEAR_HISTORY_QUESTION: Text = text(
    "ล้างทั้งหมดไหม เพลงโปรดยังอยู่",
    "Clear all of it? Favourites stay",
);
pub const CLEAR: Text = text("Enter ล้างเลย", "Enter to clear");
pub const NO_HISTORY: Text = text("ยังไม่มีประวัติ", "Nothing yet");
pub const BACKUP: Text = text("สำรองข้อมูล", "Backup");
pub const SAVE_BACKUP: Text = text("เก็บทุกอย่างไว้ในไฟล์เดียว", "Keep everything in one file");
pub const SAVED: Text = text("เก็บแล้ว", "Saved");
pub const SAVING: Text = text("กำลังเก็บ", "Saving");
pub const BRING_BACK: Text = text("ใส่จากไฟล์ที่เก็บไว้", "Bring back from a file");
pub const PUT_IN: Text = text("Enter ใส่เลย", "Enter to put it in");
pub const PUTTING_IN: Text = text("กำลังใส่", "Putting it in");
pub const BROUGHT_BACK: Text = text("ใส่ครบแล้ว", "All of it is here now");
pub const SHARING: Text = text("ใช้กับเครื่องอื่น", "Other computers");
pub const SHARE_FOLDER: Text = text("เลือกโฟลเดอร์ที่ซิงก์อยู่แล้ว", "Choose a folder that you sync");
pub const BEGIN: Text = text("Enter เริ่มเลย", "Enter to begin");
pub const BEGINNING: Text = text("กำลังเริ่ม", "Beginning");
/// Before anything is written into the folder, and for as long as it is in use.
pub const NAMES_GO_ALONG: Text = text(
    "ชื่อคนและประวัติของเครื่องนี้จะไปอยู่ในโฟลเดอร์ด้วย ใครเปิดโฟลเดอร์ได้ ก็อ่านและลบของพวกนี้ได้",
    "Names and history go into the folder too. Whoever can open it can read and delete them",
);
pub const STOP_SHARING_QUESTION: Text = text(
    "หยุดไหม ทุกอย่างในเครื่องนี้ยังอยู่",
    "Stop? All stays on this computer",
);
pub const STOP: Text = text("Enter หยุดเลย", "Enter to stop");
pub const STOPPING: Text = text("กำลังหยุด", "Stopping");
pub const DELETE_SHARED: Text = text("ลบทุกอย่างในโฟลเดอร์", "Delete everything in the folder");
pub const DELETE_SHARED_QUESTION: Text = text(
    "ลบไฟล์ของทุกเครื่องไหม ในเครื่องยังอยู่",
    "Delete for all? Each computer keeps its own",
);
pub const FORGET_LEFT: Text = text(
    "ไม่ต้องลองลบไฟล์เก่าในโฟลเดอร์อีก",
    "Stop trying to delete the old files",
);
pub const FORGET_LEFT_QUESTION: Text = text(
    "อาจยังมีไฟล์อยู่ในโฟลเดอร์ เลิกลองไหม",
    "Some may still be in the folder. Stop trying?",
);
pub const DELETING: Text = text("กำลังลบ", "Deleting");
pub const DELETED_FILES_STAY: Text = text(
    "บริการที่ซิงก์อาจเก็บไฟล์ที่ลบไว้อีกหลายสัปดาห์",
    "The service that syncs it may keep deleted files for some weeks",
);
/// In both at once, for somebody who cannot read the one that is on.
pub const LANGUAGE: &str = "ภาษา / Language";
pub const CHANGE: Text = text("ปรับ", "Change");
pub const BACK: Text = text("กลับ", "Back");

/// Also the heading of the last part of the settings.
pub const ABOUT: Text = text("เกี่ยวกับ Qaraoke", "About Qaraoke");
/// The page for a report, and its row in the settings.
pub const REPORT: Text = text("แจ้งปัญหา", "Report a problem");
pub const YOU_SEND: Text = text(
    "ทั้งหมดที่จะส่ง แอปไม่ส่งเอง คุณเป็นคนส่ง",
    "This is all of it. Qaraoke sends nothing, you do",
);
pub const SCAN: Text = text("หรือสแกนด้วยมือถือ", "Or scan with a phone");
pub const SEND_EMAIL: Text = text("ส่งอีเมล", "Send an email");
pub const OPENS_MAIL: Text = text("เปิดแอปอีเมล", "Opens your mail");
pub const SEND_FORM: Text = text("แจ้งบน GitHub", "Report on GitHub");
pub const NEEDS_ACCOUNT: Text = text("ต้องมีบัญชี ทุกคนอ่านได้", "Needs an account, public");
pub const COPY_REPORT: Text = text("คัดลอก", "Copy it");
pub const KNOWN_PROBLEMS: Text = text("ปัญหาที่รู้แล้ว", "Known Problems");
pub const GET_HELP: Text = text("ขอความช่วยเหลือ", "Get Help");
pub const OPENS_BROWSER: Text = text("เปิดเบราว์เซอร์", "Opens your browser");
pub const NO_STATUS: Text = text("", "");
/// What the app wrote down about itself, in the settings.
pub const LOG: Text = text("บันทึกของแอป", "Log of the app");
pub const OPEN_LOG: Text = text("เปิดบันทึก", "Open the log");
pub const DELETE_LOG: Text = text("ลบบันทึก", "Delete the log");
pub const DELETE_LOG_QUESTION: Text = text(
    "ลบทั้งหมดไหม รหัสปัญหาจะหายไปด้วย",
    "Delete all of it? Problem codes go too",
);
pub const DELETE: Text = text("Enter ลบเลย", "Enter to delete");
pub const DELETED: Text = text("ลบแล้ว", "Deleted");
pub const NOT_DELETED: Text = text("ลบไม่ได้", "Could not delete it");
/// The menu bar of macOS.
pub const HELP: Text = text("วิธีใช้", "Help");
pub const OPEN_REPORT: Text = text("แจ้งปัญหา…", "Report a Problem…");
pub const OPEN_SETTINGS: Text = text("ตั้งค่า…", "Settings…");
pub const HIDE: Text = text("ซ่อน Qaraoke", "Hide Qaraoke");
pub const HIDE_OTHERS: Text = text("ซ่อนแอปอื่น", "Hide Others");
pub const SHOW_ALL: Text = text("แสดงทั้งหมด", "Show All");
pub const QUIT: Text = text("ออกจาก Qaraoke", "Quit Qaraoke");
pub const VIEW: Text = text("มุมมอง", "View");
pub const FULL_SCREEN: Text = text("เต็มจอ", "Full Screen");
pub const WINDOW: Text = text("หน้าต่าง", "Window");
pub const MINIMIZE: Text = text("ย่อ", "Minimize");
pub const CLOSE: Text = text("ปิด", "Close");

/// The break between two songs.
pub const NEXT_SONG: Text = text("เพลงต่อไป", "Next song");
pub const OPENING: Text = text("กำลังเปิด", "Opening");
pub const START_NOW: Text = text("เริ่มเลย", "Start now");
pub const WAIT: Text = text("รอก่อน", "Wait");
pub const COUNT_ON: Text = text("นับต่อ", "Go on");
pub const WAITING: Text = text("รออยู่", "Waiting");

/// What the keys of the stage do, on the picker while the lyrics are on another display.
pub const PAUSE: Text = text("หยุดหรือร้องต่อ", "Pause or go on");
pub const CHANGE_KEY: Text = text("เปลี่ยนคีย์", "Change the key");

/// Under the clock, when nobody sings.
pub const INVITATION: Text = text(
    "พิมพ์ชื่อเพลงเพื่อเริ่มร้อง",
    "Type the name of a song to start singing",
);

/// Below that, under a line of a song that people can guess.
pub const WHICH_SONG: Text = text(
    "เพลงอะไรเอ่ย กด Enter เพื่อร้อง",
    "Which song is this? Enter to sing it",
);

/// In the same place, for a song that can be sung at once.
pub fn offer(title: &str) -> Text<String> {
    Text {
        thai: format!("กด Enter เพื่อร้อง {title}"),
        english: format!("Enter to sing {title}"),
    }
}

/// The page for words on a MIDI file: its key on the picker, and its three steps.
pub const PUT_WORDS: Text = text("ใส่เนื้อให้ MIDI", "Put words on a MIDI file");
pub const STEP_SONG: Text = text("เพลง", "Song");
pub const STEP_WORDS: Text = text("เนื้อ", "Words");
pub const STEP_TAPS: Text = text("จับจังหวะ", "Timing");
pub const STEP_CHECK: Text = text("ฟังและแก้", "Correct");
pub const STEP_SAVE: Text = text("บันทึก", "Save");
pub const CHOOSE_MUSIC: Text = text(
    "เลือกไฟล์ MIDI ของเพลงที่ยังไม่มีเนื้อ",
    "Choose the MIDI file of a song without words",
);
pub const NOTHING_COPIED: Text = text(
    "ยังไม่ได้คัดลอกเนื้อเพลง คัดลอกแล้วลองอีกครั้ง",
    "There are no words to paste. Copy them and try again",
);
pub const TOO_MANY_WORDS: Text = text(
    "ยาวเกินไปสำหรับหนึ่งเพลง คัดลอกมาแค่เนื้อของเพลงนี้",
    "That is too long for a song. Copy only the words of this one",
);
pub const ALL_TAPPED: Text = text(
    "ครบทุกคำแล้ว จังหวะที่จับไว้ไม่หายไปไหน",
    "Every word has its time, and all of it is kept",
);
pub const TAPS_NOT_SAVED: Text = text(
    "บันทึกไม่ได้ ถ้าปิดแอปตอนนี้ งานที่ทำไว้จะหาย ลองดูว่าดิสก์ยังมีที่ว่าง",
    "Cannot save. Your work is lost if the app closes now. See if the disk still has room",
);
/// Another file is under the path of the one that somebody worked on.
pub const OTHER_MUSIC: Text = text(
    "ไฟล์นี้เป็นเพลงอื่นแล้ว งานของไฟล์เดิมยังอยู่ ถ้าจะทำต่อ ให้เอาไฟล์เดิมกลับมาไว้ที่เดิม",
    "This file has other music now. Your work on the old one is kept. Put that file back to go on with it",
);
/// After words were changed, and some of them are new.
pub const NEW_WORDS: Text = text(
    "คำใหม่ยังไม่มีจังหวะ กด Enter แล้วจับจังหวะตรงที่ขีดเส้นใต้",
    "The new words have no time yet. Press Enter, and tap the underlined ones",
);
/// The last step of that page.
pub const RIGHTS: Text = text(
    "ร้องกันเองที่บ้านได้เลย แต่ถ้าจะแบ่งให้คนอื่น ต้องเป็นเพลงที่คุณแต่งเองหรือมีสิทธิ์แบ่งเท่านั้น",
    "Sing it at home as you like, and share only what you wrote or may share",
);
pub const SONG_SAVED: Text = text(
    "บันทึกแล้ว เพลงนี้อยู่ในรายการเพลงแล้ว",
    "Saved. The song is in your list now",
);
pub const NO_TITLE: Text = text("ใส่ชื่อเพลงก่อน", "Give the song a title first");
pub const NAME_TAKEN: Text = text(
    "โฟลเดอร์นี้มีไฟล์เพลงชื่อนี้แล้ว เปลี่ยนชื่อเพลง แล้วบันทึกอีกครั้ง",
    "This folder has a file for a song with that name. Change the title, and save again",
);
pub const ALL_AT_START: Text = text(
    "ทุกคำอยู่ตรงต้นเพลงพอดี กลับไปเลื่อนคำให้ช้าลง แล้วบันทึกอีกครั้ง",
    "Every word is at the very start. Go back, move them later, and save again",
);
pub const SONG_NOT_SAVED: Text = text(
    "บันทึกเพลงไม่ได้ ลองเลือกโฟลเดอร์อื่น หรือดูว่าดิสก์ยังมีที่ว่าง",
    "Cannot save the song. Try another folder, or see if the disk still has room",
);
pub const TITLE: Text = text("ชื่อเพลง", "Title");
pub const ARTIST: Text = text("ศิลปิน", "Artist");
/// In the field for the artist while it is empty.
pub const NO_ARTIST: Text = text("ไม่ใส่ก็ได้", "Can stay empty");
pub const FOLDER: Text = text("โฟลเดอร์", "Folder");
pub const OWN_FOLDER: Text = text("โฟลเดอร์ของ Qaraoke", "The folder of Qaraoke");
/// In the field for a line while it is empty.
pub const LINE_WORDS: Text = text("เนื้อของบรรทัดนี้", "The words of this line");
/// What the keys of that page do.
pub const TO_CHECK: Text = text("ไปฟังและแก้", "Go on to correct it");
pub const TO_SAVE: Text = text("ไปบันทึก", "Go on to save");
pub const LISTEN: Text = text("ฟังจากบรรทัดนี้", "Listen from this line");
pub const PIECE: Text = text("เลือกคำ", "Pick a piece");
pub const MOVE_PIECE: Text = text("เร็วขึ้น ช้าลง", "Earlier, later");
pub const CHANGE_LINE: Text = text("แก้เนื้อ", "Change words");
pub const USE_LINE: Text = text("ใช้เนื้อนี้", "Use these words");
pub const SAVE_SONG: Text = text("บันทึกเพลง", "Save the song");
pub const ANOTHER_FOLDER: Text = text("โฟลเดอร์อื่น", "Another folder");
pub const TO_WORDS: Text = text("ใส่เนื้อ", "Go on to the words");
pub const TO_TAPS: Text = text("ไปจับจังหวะ", "Go on to the timing");
pub const ANOTHER_FILE: Text = text("ไฟล์อื่น", "Another file");
pub const PASTE: Text = text("วางเนื้อเพลง", "Paste");
pub const REMOVE_WORDS: Text = text("ลบเนื้อ", "Remove all");
pub const UNDO: Text = text("ย้อนกลับ", "Undo");
pub const LINE: Text = text("เลือกบรรทัด", "Pick a line");
pub const PLACE: Text = text("เลือกจุด", "Pick a place");
pub const SPLIT_OR_JOIN: Text = text("แยกหรือรวมคำ", "Split or join");
pub const TAP: Text = text("คำถัดไป กดค้างได้", "Next piece, hold to stretch it");
pub const PAUSE_MUSIC: Text = text("หยุด", "Pause");
pub const PLAY_FROM_LINE: Text = text("เริ่มจากตรงนี้", "Play from here");
pub const LINE_BACK: Text = text("จับบรรทัดนี้ใหม่", "Do the line again");
pub const FIVE_SECONDS: Text = text("5 วินาที", "5 seconds");
pub const HALF_SPEED: Text = text("ช้าลงครึ่งหนึ่ง", "Half the speed");
pub const FULL_SPEED: Text = text("ความเร็วเดิม", "Full speed");

/// In the place of the line to guess, for a song that somebody asked for from a phone while everything rested.
pub fn wish(singer: Option<&str>, title: &str) -> Text<String> {
    match singer {
        Some(singer) => Text {
            thai: format!("{singer} อยากร้อง {title}"),
            english: format!("{singer} wants to sing {title}"),
        },
        None => Text {
            thai: format!("{title} รออยู่ในคิว"),
            english: format!("{title} waits in the queue"),
        },
    }
}

/// Below that.
pub const START_WISH: Text = text("กด Enter เพื่อเริ่มเพลง", "Enter to start the song");

/// The page about the last night of singing, which can be some days old.
pub const SUMMARY: Text = text("ค่ำคืนแห่งเสียงเพลง", "A night of songs");
pub const TOP_SINGER: Text = text("ร้องเยอะที่สุด", "Top singer");
pub const TOP_SONG: Text = text("เพลงที่ร้องบ่อยที่สุด", "Top song");
pub const BEST_SCORES: Text = text("คะแนนดีที่สุด", "Best scores");
pub const SAVE_PICTURE: Text = text("บันทึกเป็นภาพ", "Save as a picture");
pub const PICTURE_SAVED: Text = text("บันทึกภาพแล้ว", "The picture is saved");
pub const PICTURE_NOT_SAVED: Text = text(
    "บันทึกภาพไม่ได้ ลองเก็บไว้ที่อื่น หรือดูว่าดิสก์ยังมีที่ว่าง",
    "Cannot save the picture. Try another place, or see if the disk still has room",
);

/// The name of a key that is pressed together with the main modifier of the system.
macro_rules! with_command {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("Cmd+", $key)
        } else {
            concat!("Ctrl+", $key)
        }
    };
    ($before:literal, $key:literal, $after:literal) => {
        if cfg!(target_os = "macos") {
            concat!($before, "Cmd+", $key, $after)
        } else {
            concat!($before, "Ctrl+", $key, $after)
        }
    };
}

pub const NO_FAVOURITES: Text = text(
    with_command!("ยังไม่มีเพลงโปรด กด ", "D", " ที่เพลงที่ชอบ"),
    with_command!("No favourites yet. ", "D", " on a song you like"),
);

/// While there are no words on that page yet.
pub const PASTE_WORDS: Text = text(
    with_command!("คัดลอกเนื้อเพลง แล้วกด ", "V", " ที่นี่"),
    with_command!("Copy the words, then press ", "V", " here"),
);

/// Under the clock, after a night with some songs.
pub const LOOK_BACK: Text = text(
    with_command!("กด ", "Shift+S", " เพื่อดูสรุปการร้อง"),
    with_command!("", "Shift+S", " to look back at the night"),
);

pub const ENTER_KEY: &str = "Enter";
pub const SPACE_KEY: &str = "Space";
pub const ESCAPE_KEY: &str = "Esc";
pub const TAB_KEY: &str = "Tab";
pub const ADD_FOLDER_KEY: &str = with_command!("O");
pub const SING_NOW_KEY: &str = with_command!("Enter");
pub const NEXT_KEY: &str = with_command!("Right");
pub const MOVE_KEYS: &str = with_command!("Up/Down");
pub const UP_DOWN_KEYS: &str = "Up/Down";
pub const NAME_KEY: &str = with_command!("N");
pub const TURNS_KEY: &str = with_command!("Shift+N");
pub const REMOVE_KEY: &str = with_command!("Backspace");
pub const SKIPPED_KEY: &str = with_command!("E");
pub const NEWS_KEY: &str = with_command!("U");
pub const FAVOURITE_KEY: &str = with_command!("D");
pub const ALL_KEY: &str = with_command!("1");
pub const LIST_KEYS: &str = with_command!("1-6");
pub const PUT_WORDS_KEY: &str = with_command!("K");
pub const PASTE_KEY: &str = with_command!("V");
pub const UNDO_KEY: &str = with_command!("Z");
pub const BACKSPACE_KEY: &str = "Backspace";
pub const SONG_SETTINGS_KEY: &str = with_command!("I");
pub const SETTINGS_KEY: &str = with_command!(",");
pub const TRY_KEY: &str = with_command!("T");
pub const REPORT_KEY: &str = with_command!("R");
pub const CHANGE_CODE_KEY: &str = with_command!("Shift+P");
pub const PLUGINS_KEY: &str = with_command!("Shift+X");
pub const CHANGE_LINE_KEY: &str = with_command!("E");
pub const MOVE_PIECE_KEYS: &str = "Shift+Left/Right";
pub const ARROW_KEYS: &str = "Left/Right";
pub const KEY_KEYS: &str = "Up/Down";

/// The name of a language, in itself.
pub fn language(language: Language) -> &'static str {
    match language {
        Language::Thai => "ไทย",
        Language::English => "English",
    }
}

pub fn theme(theme: Theme) -> Text {
    match theme {
        Theme::Night => text("กลางคืน", "Night"),
        Theme::Sea => text("ทะเล", "Sea"),
        Theme::Forest => text("ป่า", "Forest"),
        Theme::Rose => text("กุหลาบ", "Rose"),
    }
}

/// Why a picture is not behind the lyrics now.
pub fn refused_picture(refusal: Refusal) -> Text {
    match refusal {
        Refusal::Broken => text(
            "เปิดภาพนี้ไม่ได้ ใช้พื้นหลังเดิมต่อ ลองไฟล์ JPEG, PNG หรือ WebP",
            "This picture does not open. The background stays as it was. Try a JPEG, PNG or WebP file",
        ),
        Refusal::TooLarge => text(
            "ภาพนี้ใหญ่เกินไป ใช้พื้นหลังเดิมต่อ ลองภาพที่ไม่เกิน 25 ล้านพิกเซล",
            "This picture is too big. The background stays as it was. Try one with up to 25 megapixels",
        ),
        Refusal::NotSaved => text(
            "บันทึกพื้นหลังไม่ได้ ใช้แบบเดิมต่อ ลองดูว่าดิสก์ยังมีที่ว่าง",
            "Cannot save the background. It stays as it was. See if the disk still has room",
        ),
    }
}

/// The new year, which comes in the common calendar.
pub fn year(year: i16) -> Text<String> {
    /// Years that the Buddhist calendar is ahead.
    const BUDDHIST: i16 = 543;
    Text {
        thai: (year + BUDDHIST).to_string(),
        english: year.to_string(),
    }
}

/// A day, in the calendar of the language.
pub fn date(date: Date) -> Text<String> {
    let month = usize::from(date.month().unsigned_abs()) - 1;
    let (day, month, year) = (date.day(), MONTHS[month], year(date.year()));
    Text {
        thai: format!("{day} {} {}", month.thai, year.thai),
        english: format!("{day} {} {}", month.english, year.english),
    }
}

const MONTHS: [Text; 12] = [
    text("มกราคม", "January"),
    text("กุมภาพันธ์", "February"),
    text("มีนาคม", "March"),
    text("เมษายน", "April"),
    text("พฤษภาคม", "May"),
    text("มิถุนายน", "June"),
    text("กรกฎาคม", "July"),
    text("สิงหาคม", "August"),
    text("กันยายน", "September"),
    text("ตุลาคม", "October"),
    text("พฤศจิกายน", "November"),
    text("ธันวาคม", "December"),
];

/// Behind the number of songs, where the number is larger than this.
pub fn songs_unit(songs: usize) -> Text {
    text("เพลง", if songs == 1 { "song" } else { "songs" })
}

pub fn songs(songs: usize) -> Text<String> {
    Text {
        thai: format!("{songs} เพลง"),
        english: count(songs, "song", "songs"),
    }
}

pub fn times(times: usize) -> Text<String> {
    Text {
        thai: format!("{times} ครั้ง"),
        english: count(times, "time", "times"),
    }
}

/// How long people sang, in hours and minutes: each number with what is behind it. The least is a minute.
pub fn hours_and_minutes(seconds: u64) -> Vec<(u64, Text)> {
    let minutes = ((seconds + 30) / 60).max(1);
    let hours = (minutes / 60, text("ชั่วโมง", "h"));
    let minutes = (minutes % 60, text("นาที", "min"));
    [hours, minutes]
        .into_iter()
        .filter(|(number, _)| *number > 0)
        .collect()
}

/// A number of things in English, where one of them has another word.
fn count(number: usize, one: &str, more: &str) -> String {
    match number {
        1 => format!("1 {one}"),
        _ => format!("{number} {more}"),
    }
}

/// The key of a song, in semitones from its own.
pub fn key(semitones: i8) -> Text<String> {
    let number = match semitones {
        0 => "0".to_owned(),
        _ => format!("{semitones:+}"),
    };
    Text {
        thai: format!("คีย์ {number}"),
        english: format!("Key {number}"),
    }
}

pub fn speed(percent: u8) -> Text<String> {
    Text {
        thai: format!("ความเร็ว {percent}%"),
        english: format!("Speed {percent}%"),
    }
}

pub fn percent(percent: u8) -> String {
    format!("{percent}%")
}

/// How much later than the sound the lyrics are, in milliseconds.
pub fn lyric_delay(ms: i16) -> Text<String> {
    let seconds = f32::from(ms.unsigned_abs()) / 1000.;
    match ms {
        0 => text("ตามเสียง", "With the sound").into(),
        1.. => Text {
            thai: format!("ช้าลง {seconds:.2} วินาที"),
            english: format!("{seconds:.2} seconds later"),
        },
        _ => Text {
            thai: format!("เร็วขึ้น {seconds:.2} วินาที"),
            english: format!("{seconds:.2} seconds earlier"),
        },
    }
}

/// The choice that leaves the device to the system, with the name of the one that plays.
pub fn system_speaker(playing: Option<&str>) -> Text<String> {
    let system = text("ตามระบบ", "Same as the system");
    match playing {
        Some(name) => Text {
            thai: format!("{} ({name})", system.thai),
            english: format!("{} ({name})", system.english),
        },
        None => system.into(),
    }
}

/// After a song went on with another speaker.
pub fn plays_on(speaker: &str) -> Text<String> {
    Text {
        thai: format!("ร้องต่อที่ {speaker}"),
        english: format!("Now on {speaker}"),
    }
}

/// How much is in a backup.
pub fn in_backup(contents: &BackupContents) -> Text<String> {
    amounts([contents.favourites, contents.sung, contents.names])
}

fn amounts([favourites, sung, names]: [usize; 3]) -> Text<String> {
    Text {
        thai: format!("เพลงโปรด {favourites} ร้อง {sung} ครั้ง ชื่อคน {names}"),
        english: format!("favourites {favourites}, sung {sung}, names {names}"),
    }
}

pub fn backup_question(contents: &BackupContents) -> Text<String> {
    let contents = in_backup(contents);
    Text {
        thai: format!("ใส่ไหม {}", contents.thai),
        english: format!("Add {}?", contents.english),
    }
}

/// The songs that were made here have their files in the backup. Nobody made one in most libraries.
pub fn made_in_backup(contents: &BackupContents) -> Option<Text<String>> {
    let made = contents.made;
    (made > 0).then(|| Text {
        thai: format!("มีเพลงที่ทำเอง {made} เพลงอยู่ในไฟล์ด้วย"),
        english: format!("Your own songs are in the file too: {made}"),
    })
}

/// About the songs that a backup has not, or not in a way that helps on another computer.
pub fn left_out(contents: &BackupContents) -> Option<Text<String>> {
    let BackupContents {
        unread, unknown, ..
    } = contents;
    if *unread > 0 {
        return Some(Text {
            thai: format!("เพลงที่ทำเอง {unread} เพลงไม่ได้อยู่ในไฟล์ เพราะเปิดไม่ได้ ต่อไดรฟ์แล้วเก็บอีกครั้ง"),
            english: format!(
                "Your own songs that do not open are not in the file: {unread}. Connect their drive, save again"
            ),
        });
    }
    (*unknown > 0).then(|| Text {
        thai: format!("เครื่องอื่นจะหาไม่เจอ {unknown} เพลง ต่อไดรฟ์ของเพลง เปิด Qaraoke แล้วเก็บอีกครั้ง"),
        english: format!(
            "Songs that another computer cannot find: {unknown}. Connect their drive, look again and save again"
        ),
    })
}

/// Why nothing was saved, or nothing came back.
pub fn no_backup(failure: Failure) -> Text {
    match failure {
        Failure::Singing => text(
            "มีคนร้องอยู่ จบเพลงก่อนแล้วค่อยใส่",
            "Somebody sings. Bring it back after the song",
        ),
        Failure::NotWritten => text(
            "เก็บไฟล์ไม่ได้ ลองเก็บไว้ที่อื่น หรือดูว่าดิสก์ยังมีที่ว่าง",
            "Cannot save the file. Try another place, or see if the disk still has room",
        ),
        Failure::NotSaved => text(
            "ยังทำไม่ได้ เพราะบันทึกล่าสุดลงดิสก์ไม่ได้ ดูว่าดิสก์ยังมีที่ว่าง",
            "Not now, the last changes are not on the disk. See if it still has room",
        ),
        Failure::TooLarge => text(
            "มากเกินกว่าที่ไฟล์สำรองไฟล์เดียวจะเก็บได้ ไม่มีอะไรเปลี่ยน",
            "This is more than one backup can hold. Nothing changed",
        ),
        Failure::Broken => text(
            "ไฟล์นี้ไม่ใช่ไฟล์สำรองของ Qaraoke หรือเสียหาย ไม่มีอะไรเปลี่ยน",
            "This is no backup of Qaraoke, or it is damaged. Nothing changed",
        ),
        Failure::Newer => text(
            "ไฟล์นี้มาจาก Qaraoke รุ่นใหม่กว่า อัปเดตก่อนแล้วลองอีกครั้ง ไม่มีอะไรเปลี่ยน",
            "This is from a newer Qaraoke. Update first, then try again. Nothing changed",
        ),
        Failure::Unreadable => text(
            "เปิดไฟล์นี้ไม่ได้ ไม่มีอะไรเปลี่ยน",
            "This file does not open. Nothing changed",
        ),
        Failure::NotBroughtBack => text(
            "ใส่ไม่ได้ ทุกอย่างยังเหมือนเดิม ดูว่าดิสก์ยังมีที่ว่าง",
            "Cannot put it in. All is as it was. See if the disk still has room",
        ),
    }
}

/// How much comes in from the other computers when this one begins to share a folder.
pub fn comes_in(contents: &SyncContents) -> Text<String> {
    let mut comes = amounts([contents.favourites, contents.sung, contents.names]);
    comes.thai.insert_str(0, "จะได้เพิ่ม ");
    comes.english.insert_str(0, "Comes in: ");
    comes
}

/// Why something is not shared with the other computers, or why the file of another one was left alone.
pub fn not_shared(why: NotShared) -> Text {
    match why {
        NotShared::File(SyncTrouble::Broken) => text(
            "ไฟล์ของเครื่องอื่นไม่ครบหรือเสียหาย ไม่มีอะไรหาย จะลองใหม่เมื่อเปิดแอปครั้งหน้า",
            "A file of another computer is not whole. Nothing is lost, and the next start tries again",
        ),
        NotShared::File(SyncTrouble::Newer) => text(
            "เครื่องอื่นใช้ Qaraoke รุ่นใหม่กว่า อัปเดตเครื่องนี้ก่อน",
            "Another computer has a newer Qaraoke. Update this one",
        ),
        NotShared::File(SyncTrouble::TooLarge) => text(
            "ไฟล์ของเครื่องอื่นใหญ่เกินไป เลยไม่ได้อ่าน ถ้าร้องมาเยอะแล้ว สำรองข้อมูลแล้วล้างประวัติในทุกเครื่อง",
            "Another computer's file is too large. If much was sung, make a backup and clear the history on each",
        ),
        NotShared::File(SyncTrouble::Away) => text(
            "ไฟล์ของเครื่องอื่นยังมาไม่ถึง ดูว่าแอปที่ซิงก์ทำงานอยู่ แล้วเปิด Qaraoke ใหม่",
            "A file of another computer is not here yet. See if the app that syncs it runs, then open Qaraoke again",
        ),
        NotShared::Failed(failure) => sharing_failed(failure),
        NotShared::Singing => text(
            "มีคนร้องอยู่ จบเพลงก่อนแล้วค่อยเริ่ม",
            "Somebody sings. Begin after the song",
        ),
        NotShared::Ended => text(
            "เครื่องอื่นลบทุกอย่างในโฟลเดอร์แล้ว ในเครื่องนี้ยังอยู่ครบ ถ้าจะใช้ต่อ เลือกโฟลเดอร์อีกครั้ง",
            "Another computer deleted all in the folder. All is still here. Choose the folder again to go on",
        ),
        NotShared::NotDeleted => text(
            "ลบไฟล์ในโฟลเดอร์ได้ไม่หมด ลองอีกครั้ง หรือลบไฟล์ที่ชื่อขึ้นต้นด้วย Qaraoke เอง",
            "Not all files in the folder could be deleted. Try again, or delete those that begin with Qaraoke",
        ),
    }
}

const FOLDER_NOT_USED: Text = text(
    "ใช้โฟลเดอร์นี้ไม่ได้ ดูว่ายังอยู่และเขียนได้ จะลองใหม่เมื่อเปิดแอปครั้งหน้า",
    "Cannot use the folder. See if it is there and takes files. The next start tries again",
);
const NOT_ON_THE_DISK: Text = text(
    "ยังทำไม่ได้ เพราะบันทึกล่าสุดลงดิสก์ไม่ได้ ดูว่าดิสก์ยังมีที่ว่าง",
    "Not now, the last changes are not on the disk. See if it still has room",
);
const TOO_MUCH_TO_SHARE: Text = text(
    "มากเกินกว่าที่ไฟล์เดียวจะเก็บได้ เลยยังไม่ได้แชร์ สำรองข้อมูลก่อน แล้วล้างประวัติ ซึ่งจะล้างในเครื่องอื่นด้วย",
    "Too much to share. Make a backup, then clear the history. This clears it on other computers too",
);

fn sharing_failed(failure: SyncFailure) -> Text {
    match failure {
        SyncFailure::Folder => FOLDER_NOT_USED,
        SyncFailure::NotSaved => NOT_ON_THE_DISK,
        SyncFailure::TooLarge => TOO_MUCH_TO_SHARE,
    }
}

/// The first lines of the file for the other computers, for whoever unpacks it.
const ABOUT_SHARED: [Text; 3] = [
    text(
        "ไฟล์นี้ทำให้ Qaraoke ในเครื่องอื่นเหมือนกับเครื่องนี้",
        "With this file, Qaraoke on other computers has the same as this one.",
    ),
    text(
        "ในนี้มีชื่อของคนที่ร้อง ใครร้องเมื่อไร ได้คะแนนเท่าไร เพลงโปรด และการตั้งค่าของแต่ละเพลง",
        "It has the names of people who sang, who sang when and with which score, the favourites, and the settings of each song.",
    ),
    text(
        "ไม่มีไฟล์เพลง เพลงอยู่ในนี้แค่เป็นรหัส",
        "No song is in it, only a code for each.",
    ),
];

pub fn about_shared() -> Vec<String> {
    in_both(&ABOUT_SHARED)
}

/// What the notice says after everything in the folder was deleted. It has nothing about anybody.
pub fn about_deleted() -> Vec<String> {
    in_both(&[text(
        "มีคนลบไฟล์ของ Qaraoke ในโฟลเดอร์นี้ เครื่องอื่นจะหยุดใช้โฟลเดอร์นี้เมื่อเห็นไฟล์นี้",
        "Somebody deleted the files of Qaraoke in this folder. Other computers stop using it when they see this one.",
    )])
}

/// The first lines of a backup, for whoever opens it in an editor. In both languages, because nobody knows who
/// that is.
const ABOUT_BACKUP: [Text; 5] = [
    text(
        "ไฟล์สำรองของ Qaraoke",
        "A backup of Qaraoke, for karaoke at home.",
    ),
    text(
        "ในนี้มีชื่อของคนที่ร้อง ใครร้องเมื่อไร ได้คะแนนเท่าไร เพลงโปรด การตั้งค่า และเพลงที่ทำเองในแอป",
        "It has the names of people who sang, who sang when and with which score, the favourites, the settings, and the songs made in the app.",
    ),
    text(
        "ไม่มีเพลงจากที่อื่น เพลงเหล่านั้นอยู่ในนี้แค่เป็นรหัส หรือชื่อไฟล์และโฟลเดอร์",
        "Songs from elsewhere are not in it, only a code for each, or the name of its file and folder.",
    ),
    text(
        "มีชื่อคนอยู่ ส่งให้เฉพาะคนที่ไว้ใจ",
        "Because it has names of people, give it only to somebody you trust.",
    ),
    text(
        "ใส่กลับ: เปิดการตั้งค่าใน Qaraoke แล้วเลือก ใส่จากไฟล์ที่เก็บไว้",
        "To bring it back, open the settings of Qaraoke and choose Bring back from a file.",
    ),
];

pub fn about_backup() -> Vec<String> {
    in_both(&ABOUT_BACKUP)
}

/// All lines in one language, and then in the other.
fn in_both(lines: &[Text]) -> Vec<String> {
    let thai = lines.iter().map(|line| line.thai);
    let english = lines.iter().map(|line| line.english);
    thai.chain(english).map(str::to_owned).collect()
}

pub fn on_or_off(is_on: bool) -> Text {
    if is_on {
        text("เปิด", "On")
    } else {
        text("ปิด", "Off")
    }
}

pub fn guide(is_on: bool) -> Text<String> {
    let value = on_or_off(is_on);
    Text {
        thai: format!("{} {}", GUIDE.thai, value.thai),
        english: format!("{} {}", GUIDE.english, value.english.to_lowercase()),
    }
}

/// After the song that is on became a favourite, or is none any more.
pub fn favourite(is_favourite: bool) -> Text<String> {
    if is_favourite {
        text("เพิ่มในเพลงโปรดแล้ว", "Added to the favourites").into()
    } else {
        text("เอาออกจากเพลงโปรดแล้ว", "No longer a favourite").into()
    }
}

/// There is nothing to turn off until the user picks a channel.
pub fn no_guide() -> Text<String> {
    Text {
        thai: format!("ไม่พบเสียงนำ กด {SONG_SETTINGS_KEY} เพื่อเลือกเอง"),
        english: format!("No guide melody found. {SONG_SETTINGS_KEY} to pick one"),
    }
}

pub fn channel(channel: Channel) -> Text<String> {
    let number = channel.number();
    Text {
        thai: format!("ช่อง {number}"),
        english: format!("Channel {number}"),
    }
}

/// The choice that leaves the channel to the guess.
pub fn guessed_channel(guess: Option<Channel>) -> Text<String> {
    let guess = guess.map_or(text("ไม่พบ", "none found").into(), channel);
    Text {
        thai: format!("{} ({})", AUTOMATIC.thai, guess.thai),
        english: format!("{} ({})", AUTOMATIC.english, guess.english.to_lowercase()),
    }
}

const AUTOMATIC: Text = text("อัตโนมัติ", "Automatic");

/// An encoding as the settings of a song have it.
pub fn encoding(name: Option<&str>) -> Text {
    match name {
        None => AUTOMATIC,
        Some("utf-8") => text("UTF-8", "UTF-8"),
        Some(_) => text("Windows-874", "Windows-874"),
    }
}

/// A place in a song, or the time until the new year, as `2:05`.
pub fn time(time: Duration) -> String {
    let seconds = time.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The time of the day.
pub fn clock(hour: i8, minute: i8) -> String {
    format!("{hour:02}:{minute:02}")
}

/// Behind the title of the next song, on the picker.
pub fn starts_in(seconds: u32) -> Text<String> {
    Text {
        thai: format!("เริ่มใน {seconds} วินาที"),
        english: format!("Starts in {}", count(seconds as usize, "second", "seconds")),
    }
}

/// In the break and at the start of a song.
pub fn next_singer(name: &str) -> Text<String> {
    Text {
        thai: format!("ถัดไป {name}"),
        english: format!("Next up {name}"),
    }
}

/// Why a script was stopped, for the people who sing.
fn why_stopped(why: &Miss) -> Text {
    match why {
        Miss::Late => text("วาดช้าเกินไป", "it draws too slowly"),
        Miss::Stuck => text("ทำงานไม่จบ", "it never finishes"),
        Miss::TooMuchMemory => text("ใช้หน่วยความจำมากเกินไป", "it uses too much memory"),
        Miss::Broken => text("ทำงานต่อไม่ได้", "it cannot go on"),
        Miss::Threw(_) | Miss::Wrong(_) => text("มีข้อผิดพลาด", "it has a mistake"),
    }
}

/// On the stage, when a script of a plugin was stopped until the next song. The text of an error is only in the settings.
pub fn script_stopped(name: &Line, why: &Miss) -> Text<String> {
    let why = why_stopped(why);
    Text {
        thai: format!("ปิด {} ไว้จนกว่าจะถึงเพลงหน้า เพราะ{}", name.thai, why.thai),
        english: format!(
            "{} is off until the next song: {}",
            name.english, why.english
        ),
    }
}

/// Before a name is taken out of the names, the queue and the history.
pub fn delete_name(name: &str) -> Text<String> {
    Text {
        thai: format!("ลบชื่อ {name} ทุกที่ไหม"),
        english: format!("Delete {name} everywhere?"),
    }
}

/// Where the song is that goes on behind the picker.
pub fn place(position: Duration, length: Duration, is_playing: bool) -> Text<String> {
    let place = format!("{} / {}", time(position), time(length));
    if is_playing {
        return place.into();
    }
    Text {
        thai: format!("หยุดอยู่ {place}"),
        english: format!("Paused {place}"),
    }
}

pub fn opening(title: &str) -> Text<String> {
    Text {
        thai: format!("{} {title}", OPENING.thai),
        english: format!("{} {title}", OPENING.english),
    }
}

pub fn scanning(progress: ScanProgress) -> Text<String> {
    let songs = progress.songs;
    Text {
        thai: format!("กำลังหาเพลง พบแล้ว {songs} เพลง"),
        english: format!(
            "Looking for songs, {} so far",
            count(songs, "song", "songs")
        ),
    }
}

pub fn news(news: &News) -> Text<String> {
    match news {
        News::ScanFinished(progress) => scan_finished(*progress),
        News::DatabaseReplaced(_) => text(
            "ข้อมูลเพลงเสียหาย เก็บไฟล์เดิมไว้ให้แล้ว เพิ่มโฟลเดอร์เพลงของคุณอีกครั้ง",
            "The song list was damaged. The old file is kept. Add the folder with your songs again",
        )
        .into(),
        News::NotSaved(_) => text(
            "บันทึกไม่ได้ ร้องต่อได้ แต่ลองดูว่าดิสก์ยังมีที่ว่าง",
            "Cannot save. You can sing on, but see if the disk still has room",
        )
        .into(),
    }
}

/// How many songs a folder has, and whether it can be reached now.
pub fn songs_in(songs: usize, is_available: bool) -> Text<String> {
    let songs = self::songs(songs);
    if is_available {
        return songs;
    }
    Text {
        thai: format!("เข้าไม่ถึง {}", songs.thai),
        english: format!("Away, {}", songs.english),
    }
}

/// Before a folder is taken out of the library.
pub fn remove_folder_question(name: &str) -> Text<String> {
    Text {
        thai: format!("เอา {name} ออกไหม ไฟล์เพลงยังอยู่"),
        english: format!("Remove {name}? The files stay"),
    }
}

/// What a scan found that somebody asked for in the settings.
pub fn found(progress: ScanProgress) -> Text<String> {
    match progress.added {
        0 => NO_NEW_SONGS.into(),
        _ => scan_finished(progress),
    }
}

pub fn version(version: &str) -> Text<String> {
    Text {
        thai: format!("รุ่น {version}"),
        english: format!("Version {version}"),
    }
}

/// At the first start of another version.
pub fn updated(version: &str) -> Text<String> {
    let (known, new) = NEW;
    if version != known {
        return Text {
            thai: format!("ตอนนี้เป็น Qaraoke รุ่น {version} แล้ว"),
            english: format!("This is Qaraoke {version} now"),
        };
    }
    Text {
        thai: format!("Qaraoke รุ่น {version} {}", new.thai),
        english: format!("New in Qaraoke {version}: {}", new.english),
    }
}

/// All that is in a report. The question is for the person, who writes the answer below it. Every letter makes the
/// squares of the QR code smaller, a Thai one nine times as much.
pub fn report(version: &str, system: &str, code: Option<&str>, plugins: usize) -> Text<String> {
    let about = format!("{APP_NAME} {version}\n{system}");
    let code = |name| code.map_or_else(String::new, |code| format!("\n{name} {code}"));
    let plugins = |name| match plugins {
        0 => String::new(),
        _ => format!("\n{name} {plugins}"),
    };
    let [code_thai, code_english] = ["รหัส", "Problem code"].map(code);
    let [plugins_thai, plugins_english] = ["ปลั๊กอิน", "Plugins:"].map(plugins);
    Text {
        thai: format!("เกิดอะไรขึ้น\n\n\n{about}{code_thai}{plugins_thai}"),
        english: format!("What happened?\n\n\n{about}{code_english}{plugins_english}"),
    }
}

/// At the start, after a run that did not end normally.
pub fn did_not_close() -> Text<String> {
    Text {
        thai: format!("ครั้งก่อน Qaraoke ไม่ได้ปิดตามปกติ กด {REPORT_KEY} เพื่อแจ้งปัญหา"),
        english: format!("Last time, Qaraoke did not close as usual. {REPORT_KEY} to report it"),
    }
}

fn scan_finished(progress: ScanProgress) -> Text<String> {
    let ScanProgress { added, skipped, .. } = progress;
    let songs = Text {
        thai: format!("เพิ่มแล้ว {added} เพลง"),
        english: format!("Added {}", count(added, "song", "songs")),
    };
    if skipped == 0 {
        return songs;
    }
    let files = count(skipped, "file", "files");
    Text {
        thai: format!("{} ข้าม {skipped} ไฟล์", songs.thai),
        english: format!("{}, skipped {files}", songs.english),
    }
}

pub fn library_trouble(error: &OpenError) -> Text {
    match error {
        OpenError::InUse => text(
            "Qaraoke เปิดอยู่แล้วอีกหน้าต่างหนึ่ง ปิดหน้าต่างนี้แล้วใช้หน้าต่างเดิม",
            "Qaraoke is open in another window already. Close this one and use that one",
        ),
        OpenError::Newer => text(
            "ข้อมูลเพลงมาจาก Qaraoke รุ่นใหม่กว่า ลงรุ่นใหม่แล้วเปิดอีกครั้ง",
            "The song list is from a newer Qaraoke. Install that one and open it again",
        ),
        OpenError::Io(_) | OpenError::Database(_) => text(
            "เปิดข้อมูลเพลงไม่ได้ ปิดแล้วเปิด Qaraoke อีกครั้ง",
            "The song list does not open. Close Qaraoke and open it again",
        ),
    }
}

pub fn trouble(trouble: Trouble) -> Text<String> {
    match trouble {
        Trouble::NoSoundFont => text(
            "ยังไม่มีไฟล์เสียงเครื่องดนตรี เปิด Qaraoke ด้วย --sound-font ตามด้วยไฟล์ .sf2",
            "No instruments yet. Start Qaraoke with --sound-font and an .sf2 file",
        )
        .into(),
        Trouble::BadSoundFont => text(
            "เปิดไฟล์เสียงเครื่องดนตรีไม่ได้ ลองใช้ไฟล์ .sf2 อื่น",
            "The instrument file does not open. Try another .sf2 file",
        )
        .into(),
        Trouble::BadBundle => text(
            "ไฟล์เสียงเครื่องดนตรีในแอปหายหรือเสียหาย ลง Qaraoke ใหม่แล้วเปิดอีกครั้ง",
            "The instruments in the app are missing or damaged. Install Qaraoke again",
        )
        .into(),
        Trouble::NoOutput => Text {
            thai: format!("เปิดลำโพงไม่ได้ ตรวจการเชื่อมต่อแล้วกด {NEXT_KEY}"),
            english: format!(
                "Cannot open the speaker. Check its connection, then press {NEXT_KEY}"
            ),
        },
        Trouble::OutputLost => text(
            "ลำโพงหลุดการเชื่อมต่อ เพลงจะเล่นต่อเองเมื่อมีลำโพง",
            "Lost the speaker. The song goes on when there is one",
        )
        .into(),
        Trouble::Song(why) => {
            let reason = reason(reader::reason(why));
            Text {
                thai: format!("เปิดเพลงนี้ไม่ได้ {}", reason.thai),
                english: format!("This song does not open. {}", reason.english),
            }
        }
    }
}

/// With the title of the song when there is one, because the queue goes on by itself and nobody may
/// have asked for this song just now.
pub fn failed(trouble: Trouble, title: Option<&str>) -> Text<String> {
    let text = self::trouble(trouble);
    match title {
        Some(title) => Text {
            thai: format!("{title}: {}", text.thai),
            english: format!("{title}: {}", text.english),
        },
        None => text,
    }
}

/// Also for what the system says about a file, which the library keeps as it is.
const UNREADABLE: Text = text(
    "อ่านไฟล์ไม่ได้ ตรวจว่าไดรฟ์ยังต่ออยู่",
    "Cannot read it. Check the drive",
);

pub fn reason(code: &str) -> Text<String> {
    if let Some(text) = code.strip_prefix(reader::SAYS) {
        // The start is short, to leave room in the row.
        return Text {
            thai: format!("ปลั๊กอิน: {text}"),
            english: format!("Plugin: {text}"),
        };
    }
    let known = REASONS.iter().find(|(known, ..)| *known == code);
    known
        .map_or(UNREADABLE, |(_, thai, english)| text(thai, english))
        .into()
}

#[cfg(test)]
mod tests {
    use qaraoke_song::{Part, Problem};

    use super::*;

    #[test]
    fn a_time_has_two_digits_for_the_seconds() {
        assert_eq!(time(Duration::from_millis(65_900)), "1:05");
        assert_eq!(time(Duration::from_secs(3599)), "59:59");
        let place = |is_playing| place(Duration::from_secs(5), Duration::from_secs(60), is_playing);
        assert_eq!(place(true), "0:05 / 1:00".to_owned().into());
        assert_eq!(place(false).thai, "หยุดอยู่ 0:05 / 1:00");
        assert_eq!(place(false).english, "Paused 0:05 / 1:00");
    }

    #[test]
    fn a_backup_says_which_songs_it_does_not_help_with() {
        let left_out = |unread, unknown| {
            let contents = BackupContents {
                unread,
                unknown,
                ..BackupContents::default()
            };
            super::left_out(&contents).map(|text| text.english)
        };
        assert_eq!(left_out(0, 0), None);
        // A song that is lost matters more than one that only this computer finds.
        assert!(left_out(2, 3).unwrap().contains("not in the file: 2"));
        assert!(left_out(0, 3).unwrap().contains("cannot find: 3"));
    }

    #[test]
    fn the_files_for_other_computers_say_what_they_are_in_both_languages() {
        let about = about_shared();
        assert_eq!(about.len(), 2 * ABOUT_SHARED.len());
        assert!(about[1].contains("ชื่อของคนที่ร้อง") && about[4].contains("names of people"));
        let deleted = about_deleted();
        assert_eq!(deleted.len(), 2);
        assert!(deleted[0].contains("ลบ") && deleted[1].contains("deleted"));
    }

    #[test]
    fn a_backup_says_how_many_songs_were_made_here_when_there_are_some() {
        let made = |made| {
            made_in_backup(&BackupContents {
                made,
                ..BackupContents::default()
            })
        };
        assert_eq!(made(0), None);
        assert!(made(2).unwrap().english.ends_with(": 2"));
    }

    /// Somebody who has too much to share finds the two rows in the settings by these words.
    #[test]
    fn too_much_to_share_says_what_helps() {
        let of_this_one = NotShared::Failed(SyncFailure::TooLarge);
        for why in [of_this_one, NotShared::File(SyncTrouble::TooLarge)] {
            let Text { thai, english } = not_shared(why);
            let backup = thai.find(BACKUP.thai).expect(thai);
            assert!(backup < thai.find(CLEAR_HISTORY.thai).expect(thai));
            let backup = english.find("backup").expect(english);
            assert!(backup < english.find("clear the history").expect(english));
        }
        // Clearing goes along, which nobody would expect.
        let Text { thai, english } = not_shared(of_this_one);
        assert!(thai.contains("เครื่องอื่น") && english.contains("other computers"));
    }

    /// The table of texts in the design has what the app says, in both languages.
    #[test]
    fn the_design_page_has_these_texts() {
        let page = include_str!("../../../docs/design.md");
        let (_, table) = page.split_once("| Moment | Thai | English |").unwrap();
        let progress = ScanProgress {
            songs: 0,
            added: 320,
            skipped: 4,
        };
        let cut_off = Trouble::Song(Problem::CutOff(Part::Words).into());
        let backup = BackupContents {
            favourites: 12,
            sung: 340,
            names: 5,
            ..BackupContents::default()
        };
        let coming = SyncContents {
            favourites: 2,
            sung: 34,
            names: 3,
        };
        let texts = [
            NO_SONGS.into(),
            TRY_DEMO.into(),
            NOTHING_FOUND.into(),
            NO_FAVOURITES.into(),
            NOTHING_SUNG.into(),
            ALL_SUNG.into(),
            NONE_LONG_AGO.into(),
            SONGS_GONE.into(),
            favourite(true),
            favourite(false),
            CLEAR_HISTORY_QUESTION.into(),
            in_backup(&backup),
            SAVED.into(),
            backup_question(&backup),
            BROUGHT_BACK.into(),
            no_backup(Failure::Singing).into(),
            no_backup(Failure::Broken).into(),
            no_backup(Failure::Newer).into(),
            SHARE_FOLDER.into(),
            comes_in(&coming),
            NAMES_GO_ALONG.into(),
            STOP_SHARING_QUESTION.into(),
            DELETE_SHARED.into(),
            DELETE_SHARED_QUESTION.into(),
            FORGET_LEFT.into(),
            FORGET_LEFT_QUESTION.into(),
            DELETED_FILES_STAY.into(),
            not_shared(NotShared::File(SyncTrouble::Broken)).into(),
            not_shared(NotShared::File(SyncTrouble::Newer)).into(),
            not_shared(NotShared::File(SyncTrouble::TooLarge)).into(),
            not_shared(NotShared::File(SyncTrouble::Away)).into(),
            not_shared(NotShared::Failed(SyncFailure::Folder)).into(),
            not_shared(NotShared::Failed(SyncFailure::NotSaved)).into(),
            not_shared(NotShared::Failed(SyncFailure::TooLarge)).into(),
            not_shared(NotShared::Singing).into(),
            not_shared(NotShared::Ended).into(),
            not_shared(NotShared::NotDeleted).into(),
            remove_folder_question("Karaoke"),
            songs_in(320, false),
            NO_NEW_SONGS.into(),
            news(&News::ScanFinished(progress)),
            updated("0.3.0"),
            updated("0.3.1"),
            opening("Moon"),
            trouble(Trouble::OutputLost),
            plays_on("TV"),
            trouble(Trouble::NoOutput),
            trouble(Trouble::BadBundle),
            failed(cut_off, Some("Moon")),
            no_guide(),
            NOT_READ.into(),
            SPEAKER_AWAY.into(),
            MICROPHONE_AWAY.into(),
            WHEN_IT_LISTENS.into(),
            LISTENING.into(),
            REFUSED_MACOS.into(),
            REFUSED_WINDOWS.into(),
            CHOOSE_AGAIN.into(),
            SCORE_NEEDS_MICROPHONE.into(),
            about_score(90).into(),
            about_score(70).into(),
            about_score(50).into(),
            about_score(49).into(),
            EXPERIMENTAL.into(),
            SCORE_DEPENDS.into(),
            SOUND_FONT_REFUSED.into(),
            refused_picture(Refusal::Broken).into(),
            refused_picture(Refusal::TooLarge).into(),
            refused_picture(Refusal::NotSaved).into(),
            PHONES_QUESTION.into(),
            phones(Some(3)),
            NO_PHONE_YET.into(),
            CODE_CHANGED.into(),
            no_phones(NoPhones::NoNetwork).into(),
            no_phones(NoPhones::Unknown).into(),
            no_phones(NoPhones::Refused).into(),
            no_phones(NoPhones::Lost).into(),
            PROGRAMS_QUESTION.into(),
            programs(ProgramsNow::On(2)),
            NO_PROGRAMS.into(),
            CODE_IS_A_KEY.into(),
            NEW_CODE_QUESTION.into(),
            TEST_HINT.into(),
            ONLY_DISPLAY.into(),
            starts_in(8),
            next_singer("พี่เอ"),
            delete_name("พี่เอ"),
            did_not_close(),
            without_plugins(false),
            WHAT_FOR.into(),
            NOT_CHECKED.into(),
            SCRIPT_HEARS.into(),
            SCRIPT_DOES.into(),
            STAYS_OFF.into(),
            refused_plugin(&crate::plugins::Refusal::NoRoom),
            state_of_plugin(&crate::plugins::State::Stopped(Miss::Late)),
            all_plugins(true),
            all_plugins(false),
            took_place_of(&["1", "2"].map(str::to_owned)),
            GIVEN_UP.into(),
            refused_plugin(&crate::plugins::Refusal::Package(
                qaraoke_plugins::Unfit::BrokenZip,
            )),
            DELETE_LOG_QUESTION.into(),
            YOU_SEND.into(),
            INVITATION.into(),
            WHICH_SONG.into(),
            offer("Moon"),
            wish(Some("พี่เอ"), "Moon"),
            wish(None, "Moon"),
            START_WISH.into(),
            LOOK_BACK.into(),
            SUMMARY.into(),
            PICTURE_SAVED.into(),
            PICTURE_NOT_SAVED.into(),
            CHOOSE_MUSIC.into(),
            PASTE_WORDS.into(),
            NOTHING_COPIED.into(),
            TOO_MANY_WORDS.into(),
            ALL_TAPPED.into(),
            TAPS_NOT_SAVED.into(),
            OTHER_MUSIC.into(),
            NEW_WORDS.into(),
            RIGHTS.into(),
            SONG_SAVED.into(),
            NO_TITLE.into(),
            NAME_TAKEN.into(),
            ALL_AT_START.into(),
            SONG_NOT_SAVED.into(),
            HAPPY_NEW_YEAR.into(),
            year(2027),
        ];
        let texts = texts.into_iter().flat_map(|text| [text.thai, text.english]);
        let texts: Vec<_> = texts.map(|text| text.replace("Ctrl", "Cmd")).collect();
        let in_table: Vec<_> = table.split('`').skip(1).step_by(2).collect();
        assert_eq!(in_table, texts);
    }

    /// People who make a look read the names there.
    #[test]
    fn the_page_about_plugins_has_the_sentences_that_can_be_changed() {
        let page = include_str!("../../../docs/plugins.md");
        let (_, table) = page
            .split_once("| Name | Where it stands | As it is |")
            .unwrap();
        // Git may end the lines in another way on Windows.
        let rows = table.lines().skip(2).take_while(|row| row.starts_with('|'));
        let rows: Vec<Vec<_>> = rows
            .map(|row| row.split('`').skip(1).step_by(2).collect())
            .collect();
        let expected = CHANGEABLE.map(|(name, text)| vec![name, text.thai, text.english]);
        assert_eq!(rows, expected);
    }

    #[test]
    fn a_refused_microphone_has_the_way_on_this_system() {
        let way = deaf(Deaf::Refused).english;
        assert_eq!(way.contains("the settings of macOS,"), !cfg!(windows));
        assert_eq!(way.contains("in Settings >"), cfg!(windows));
        assert_eq!(deaf(Deaf::Forgotten), CHOOSE_AGAIN);
    }

    #[test]
    fn numbers_are_in_the_text() {
        let progress = |songs, added, skipped| ScanProgress {
            songs,
            added,
            skipped,
        };
        assert_eq!(scanning(progress(7, 0, 0)).thai, "กำลังหาเพลง พบแล้ว 7 เพลง");
        let finished = |added, skipped| news(&News::ScanFinished(progress(0, added, skipped)));
        assert_eq!(finished(320, 4).thai, "เพิ่มแล้ว 320 เพลง ข้าม 4 ไฟล์");

        // Only English has another word for one.
        for (songs, text) in [(0, "0 songs"), (1, "1 song"), (2, "2 songs")] {
            let text = format!("Looking for songs, {text} so far");
            assert_eq!(scanning(progress(songs, 0, 0)).english, text);
        }
        assert_eq!(finished(1, 0).english, "Added 1 song");
        assert_eq!(finished(2, 1).english, "Added 2 songs, skipped 1 file");
        assert_eq!(starts_in(1).english, "Starts in 1 second");
    }

    #[test]
    fn a_text_inside_another_one_is_in_small_letters_in_english() {
        assert_eq!(guide(false).english, "Guide melody off");
        assert_eq!(guide(true).english, "Guide melody on");
        assert_eq!(guessed_channel(None).english, "Automatic (none found)");
        let channel = guessed_channel(Channel::from_number(5));
        assert_eq!(channel.english, "Automatic (channel 5)");
    }

    #[test]
    fn the_lyric_timing_says_which_way_it_goes() {
        let texts = [0, 150, -1000].map(|ms| lyric_delay(ms).english);
        let expected = [
            "With the sound",
            "0.15 seconds later",
            "1.00 seconds earlier",
        ];
        assert_eq!(texts, expected);
    }

    #[test]
    fn a_day_has_its_month_and_the_year_of_the_language() {
        let day = date(jiff::civil::date(2026, 12, 31));
        assert_eq!(
            [day.thai, day.english],
            ["31 ธันวาคม 2569", "31 December 2026"]
        );
        let day = date(jiff::civil::date(2027, 1, 1));
        assert_eq!([day.thai, day.english], ["1 มกราคม 2570", "1 January 2027"]);
    }

    #[test]
    fn a_long_time_has_hours_and_a_short_one_is_a_minute() {
        let said = |seconds| {
            let parts = hours_and_minutes(seconds).into_iter();
            let parts = parts.map(|(number, unit)| format!("{number} {}", unit.english));
            parts.collect::<Vec<_>>().join(" ")
        };
        for (seconds, text) in [
            (1, "1 min"),
            (89, "1 min"),
            (90, "2 min"),
            (3569, "59 min"),
            (3570, "1 h"),
            (3600, "1 h"),
            (8040, "2 h 14 min"),
        ] {
            assert_eq!(said(seconds), text, "{seconds}");
        }
    }

    #[test]
    fn a_year_is_in_the_calendar_of_the_language() {
        let year = year(2027);
        assert_eq!([year.thai, year.english], ["2570", "2027"]);
    }

    #[test]
    fn a_script_that_was_stopped_is_named_with_the_reason() {
        let name = Line {
            thai: "รถแห่".to_owned(),
            english: "Parade truck".to_owned(),
        };
        let said = |why| script_stopped(&name, &why).english;
        let start = "Parade truck is off until the next song: ";
        for (why, reason) in [
            (Miss::Late, "it draws too slowly"),
            (Miss::Stuck, "it never finishes"),
            (Miss::TooMuchMemory, "it uses too much memory"),
            (Miss::Broken, "it cannot go on"),
            (Miss::Wrong("no name".to_owned()), "it has a mistake"),
            (Miss::Threw("a".to_owned()), "it has a mistake"),
        ] {
            assert_eq!(said(why), format!("{start}{reason}"));
        }
        let page = include_str!("../../../docs/design.md");
        let Text { thai, english } = script_stopped(&name, &Miss::Late);
        assert!(page.contains(&thai) && page.contains(&english));
    }
}
