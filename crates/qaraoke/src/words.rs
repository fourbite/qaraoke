//! All interface text, so that another language needs a change in one place only.

use std::time::Duration;

use qaraoke_library::{News, OpenError, ScanProgress};
use qaraoke_song::Channel;

use crate::{player::Trouble, reader};

pub const APP_NAME: &str = "Qaraoke";

/// The greeting at midnight, above the year.
pub const HAPPY_NEW_YEAR: &str = "สวัสดีปีใหม่";

pub const SEARCH: &str = "พิมพ์ชื่อเพลง นักร้อง หรือรหัสเพลง";
pub const NOTHING_FOUND: &str = "ไม่พบเพลงนี้ ลองพิมพ์ชื่อนักร้องหรือบางส่วนของชื่อเพลง";
pub const NO_SONGS: &str = "ยังไม่มีเพลง เพิ่มโฟลเดอร์เพลงของคุณ";
/// The title is the one in the song itself.
pub const TRY_DEMO: &str = "ลองร้อง Auld Lang Syne";
pub const ADD_FOLDER: &str = "เพิ่มโฟลเดอร์";
pub const SING_NOW: &str = "ร้องเลย";
pub const CLEAR_SEARCH: &str = "ล้างคำค้น";
pub const TO_STAGE: &str = "กลับไปร้อง";
pub const TO_SONGS: &str = "กลับไปที่เพลง";
pub const SONGS: &str = "เพลง";
pub const QUEUE: &str = "คิว";
pub const EMPTY_QUEUE: &str = "ยังไม่มีเพลงในคิว";
pub const ADD_TO_QUEUE: &str = "เพิ่มในคิว";
pub const SING_QUEUE: &str = "ร้องเพลงแรกในคิว";
pub const MOVE: &str = "เลื่อน";
pub const REMOVE: &str = "เอาออก";
pub const SKIPPED: &str = "ไฟล์ที่ข้าม";
pub const NOTHING_SKIPPED: &str = "ไม่มีไฟล์ที่ข้าม";

pub const SONG_SETTINGS: &str = "เสียงนำและตัวอักษร";
pub const CHOOSE: &str = "เลือก";
pub const IN_USE: &str = "ใช้อยู่";
pub const ENCODING: &str = "ตัวอักษร";
pub const GUIDE: &str = "เสียงนำ";
pub const GUIDE_ON_OFF: &str = "เปิดปิดเสียงนำ";
pub const NOT_READ: &str = "อ่านเนื้อเพลงแบบนี้ไม่ได้ ใช้แบบเดิมต่อ";

pub const SETTINGS: &str = "ตั้งค่า";
pub const SPEAKER: &str = "ลำโพง";
/// For a device that was chosen and is not connected.
pub const SPEAKER_AWAY: &str = "ลำโพงที่เลือกไว้ ยังไม่ได้เชื่อมต่อ";
pub const VOLUME: &str = "ความดัง";
pub const LYRIC_DELAY: &str = "จังหวะเนื้อเพลง";
pub const TEST: &str = "Enter ทดสอบ";
pub const END_TEST: &str = "Enter หยุดทดสอบ";
pub const TEST_HINT: &str = "กด Left/Right จนไฟกะพริบพร้อมเสียงกลอง";
pub const SOUND_FONT: &str = "เสียงเครื่องดนตรี";
pub const NO_FILE: &str = "ยังไม่ได้เลือก";
pub const CHOOSE_FILE: &str = "เลือกไฟล์";
pub const SOUND_FONT_REFUSED: &str = "เปิดไฟล์เสียงเครื่องดนตรีนี้ไม่ได้ ใช้ไฟล์เดิมต่อ";
pub const COUNTDOWN: &str = "นับถอยหลังปีใหม่";
pub const TRY: &str = "ลองดูการนับถอยหลัง";
pub const CHANGE: &str = "ปรับ";
pub const BACK: &str = "กลับ";

/// The menu bar of macOS.
pub const ABOUT: &str = "เกี่ยวกับ Qaraoke";
pub const OPEN_SETTINGS: &str = "ตั้งค่า…";
pub const HIDE: &str = "ซ่อน Qaraoke";
pub const HIDE_OTHERS: &str = "ซ่อนแอปอื่น";
pub const SHOW_ALL: &str = "แสดงทั้งหมด";
pub const QUIT: &str = "ออกจาก Qaraoke";
pub const VIEW: &str = "มุมมอง";
pub const FULL_SCREEN: &str = "เต็มจอ";
pub const WINDOW: &str = "หน้าต่าง";
pub const MINIMIZE: &str = "ย่อ";
pub const CLOSE: &str = "ปิด";

/// The break between two songs.
pub const NEXT_SONG: &str = "เพลงต่อไป";
pub const OPENING: &str = "กำลังเปิด";
pub const START_NOW: &str = "เริ่มเลย";
pub const WAIT: &str = "รอก่อน";
pub const COUNT_ON: &str = "นับต่อ";
pub const WAITING: &str = "รออยู่";

/// Under the clock, when nobody sings.
pub const INVITATION: &str = "พิมพ์ชื่อเพลงเพื่อเริ่มร้อง";

/// The name of a key that is pressed together with the main modifier of the system.
macro_rules! with_command {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("Cmd+", $key)
        } else {
            concat!("Ctrl+", $key)
        }
    };
}

pub const ENTER_KEY: &str = "Enter";
pub const SPACE_KEY: &str = "Space";
pub const ESCAPE_KEY: &str = "Esc";
pub const TAB_KEY: &str = "Tab";
pub const ADD_FOLDER_KEY: &str = with_command!("O");
pub const SING_NOW_KEY: &str = with_command!("Enter");
pub const NEXT_KEY: &str = with_command!("Right");
pub const MOVE_KEYS: &str = with_command!("Up/Down");
pub const REMOVE_KEY: &str = with_command!("Backspace");
pub const SKIPPED_KEY: &str = with_command!("E");
pub const SONG_SETTINGS_KEY: &str = with_command!("I");
pub const SETTINGS_KEY: &str = with_command!(",");
pub const TRY_KEY: &str = with_command!("T");
pub const ARROW_KEYS: &str = "Left/Right";

/// The key of a song, in semitones from its own.
pub fn key(semitones: i8) -> String {
    match semitones {
        0 => "คีย์ 0".to_owned(),
        _ => format!("คีย์ {semitones:+}"),
    }
}

pub fn speed(percent: u8) -> String {
    format!("ความเร็ว {percent}%")
}

pub fn percent(percent: u8) -> String {
    format!("{percent}%")
}

/// How much later than the sound the lyrics are, in milliseconds.
pub fn lyric_delay(ms: i16) -> String {
    let seconds = f32::from(ms.unsigned_abs()) / 1000.;
    match ms {
        0 => "ตามเสียง".to_owned(),
        1.. => format!("ช้าลง {seconds:.2} วินาที"),
        _ => format!("เร็วขึ้น {seconds:.2} วินาที"),
    }
}

/// The choice that leaves the device to the system, with the name of the one that plays.
pub fn system_speaker(playing: Option<&str>) -> String {
    match playing {
        Some(name) => format!("ตามระบบ ({name})"),
        None => "ตามระบบ".to_owned(),
    }
}

/// After a song went on with another speaker.
pub fn plays_on(speaker: &str) -> String {
    format!("ร้องต่อที่ {speaker}")
}

pub fn on_or_off(is_on: bool) -> &'static str {
    if is_on { "เปิด" } else { "ปิด" }
}

pub fn guide(is_on: bool) -> String {
    format!("{GUIDE} {}", on_or_off(is_on))
}

/// There is nothing to turn off until the user picks a channel.
pub fn no_guide() -> String {
    format!("ไม่พบเสียงนำ กด {SONG_SETTINGS_KEY} เพื่อเลือกเอง")
}

pub fn channel(channel: Channel) -> String {
    format!("ช่อง {}", channel.number())
}

/// The choice that leaves the channel to the guess.
pub fn guessed_channel(guess: Option<Channel>) -> String {
    let guess = guess.map_or("ไม่พบ".to_owned(), channel);
    format!("{AUTOMATIC} ({guess})")
}

const AUTOMATIC: &str = "อัตโนมัติ";

/// An encoding as the settings of a song have it.
pub fn encoding(name: Option<&str>) -> &'static str {
    match name {
        None => AUTOMATIC,
        Some("utf-8") => "UTF-8",
        Some(_) => "Windows-874",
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
pub fn starts_in(seconds: u32) -> String {
    format!("เริ่มใน {seconds} วินาที")
}

/// Where the song is that goes on behind the picker.
pub fn place(position: Duration, length: Duration, is_playing: bool) -> String {
    let place = format!("{} / {}", time(position), time(length));
    if is_playing {
        place
    } else {
        format!("หยุดอยู่ {place}")
    }
}

pub fn opening(title: &str) -> String {
    format!("{OPENING} {title}")
}

pub fn scanning(progress: ScanProgress) -> String {
    format!("กำลังหาเพลง พบแล้ว {} เพลง", progress.songs)
}

pub fn news(news: &News) -> String {
    match news {
        News::ScanFinished(progress) => scan_finished(*progress),
        News::DatabaseReplaced(_) => {
            "ข้อมูลเพลงเสียหาย เก็บไฟล์เดิมไว้ให้แล้ว เพิ่มโฟลเดอร์เพลงของคุณอีกครั้ง".to_owned()
        }
        News::NotSaved(_) => "บันทึกไม่ได้ ร้องต่อได้ แต่ลองดูว่าดิสก์ยังมีที่ว่าง".to_owned(),
    }
}

fn scan_finished(progress: ScanProgress) -> String {
    let added = format!("เพิ่มแล้ว {} เพลง", progress.added);
    match progress.skipped {
        0 => added,
        skipped => format!("{added} ข้าม {skipped} ไฟล์"),
    }
}

pub fn library_trouble(error: &OpenError) -> &'static str {
    match error {
        OpenError::InUse => "Qaraoke เปิดอยู่แล้วอีกหน้าต่างหนึ่ง ปิดหน้าต่างนี้แล้วใช้หน้าต่างเดิม",
        OpenError::Newer => "ข้อมูลเพลงมาจาก Qaraoke รุ่นใหม่กว่า ลงรุ่นใหม่แล้วเปิดอีกครั้ง",
        OpenError::Io(_) | OpenError::Database(_) => "เปิดข้อมูลเพลงไม่ได้ ปิดแล้วเปิด Qaraoke อีกครั้ง",
    }
}

pub fn trouble(trouble: Trouble) -> String {
    match trouble {
        Trouble::NoSoundFont => {
            "ยังไม่มีไฟล์เสียงเครื่องดนตรี เปิด Qaraoke ด้วย --sound-font ตามด้วยไฟล์ .sf2".to_owned()
        }
        Trouble::BadSoundFont => "เปิดไฟล์เสียงเครื่องดนตรีไม่ได้ ลองใช้ไฟล์ .sf2 อื่น".to_owned(),
        Trouble::BadBundle => {
            "ไฟล์เสียงเครื่องดนตรีในแอปหายหรือเสียหาย ลง Qaraoke ใหม่แล้วเปิดอีกครั้ง".to_owned()
        }
        Trouble::NoOutput => format!("เปิดลำโพงไม่ได้ ตรวจการเชื่อมต่อแล้วกด {NEXT_KEY}"),
        Trouble::OutputLost => "ลำโพงหลุดการเชื่อมต่อ เพลงจะเล่นต่อเองเมื่อมีลำโพง".to_owned(),
        Trouble::Song(problem) => format!("เปิดเพลงนี้ไม่ได้ {}", reason(reader::reason(problem))),
    }
}

/// With the title of the song when there is one, because the queue goes on by itself and nobody may
/// have asked for this song just now.
pub fn failed(trouble: Trouble, title: Option<&str>) -> String {
    let text = self::trouble(trouble);
    match title {
        Some(title) => format!("{title}: {text}"),
        None => text,
    }
}

/// Why a file was skipped, for each code that the reader or the library gives.
const REASONS: &[(&str, &str)] = &[
    ("too-large", "ไฟล์ใหญ่หรือยาวเกินไป"),
    ("music-cut-off", "ไฟล์ดนตรีไม่ครบ"),
    ("not-midi", "ไฟล์ดนตรีเสียหาย"),
    ("midi-kind", "ไฟล์ดนตรีเป็นแบบที่ยังไม่รองรับ"),
    ("no-notes", "ไฟล์ไม่มีดนตรี"),
    ("no-lyrics", "ไฟล์ไม่มีเนื้อเพลง"),
    ("words-missing", "ไม่มีไฟล์เนื้อเพลง (.lyr)"),
    ("times-missing", "ไม่มีไฟล์จังหวะเนื้อเพลง (.cur)"),
    ("words-cut-off", "ไฟล์เนื้อเพลงไม่ครบ"),
    ("times-cut-off", "ไฟล์จังหวะเนื้อเพลงไม่ครบ"),
    ("not-a-song", "ไฟล์นี้ไม่ใช่เพลง"),
    ("name", "ชื่อไฟล์มีตัวอักษรที่อ่านไม่ได้"),
    ("panic", "ไฟล์นี้ทำให้ตัวอ่านเพลงมีปัญหา"),
];

/// Also for what the system says about a file, which the library keeps as it is.
const UNREADABLE: &str = "อ่านไฟล์ไม่ได้ ตรวจว่าไดรฟ์ยังต่ออยู่";

pub fn reason(code: &str) -> &'static str {
    let known = REASONS.iter().find(|(known, _)| *known == code);
    known.map_or(UNREADABLE, |(_, text)| text)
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
        assert_eq!(place(true), "0:05 / 1:00");
        assert_eq!(place(false), "หยุดอยู่ 0:05 / 1:00");
    }

    /// The table of texts in the design has what the app says.
    #[test]
    fn the_design_page_has_these_texts() {
        let page = include_str!("../../../docs/design.md");
        let (_, table) = page.split_once("| Moment | Text |").unwrap();
        let progress = ScanProgress {
            songs: 0,
            added: 320,
            skipped: 4,
        };
        let cut_off = Trouble::Song(Problem::CutOff(Part::Words));
        let texts = [
            NO_SONGS.to_owned(),
            TRY_DEMO.to_owned(),
            NOTHING_FOUND.to_owned(),
            news(&News::ScanFinished(progress)),
            opening("Moon"),
            trouble(Trouble::OutputLost),
            plays_on("TV"),
            trouble(Trouble::NoOutput).replace("Ctrl", "Cmd"),
            trouble(Trouble::BadBundle),
            failed(cut_off, Some("Moon")),
            no_guide().replace("Ctrl", "Cmd"),
            NOT_READ.to_owned(),
            SPEAKER_AWAY.to_owned(),
            SOUND_FONT_REFUSED.to_owned(),
            TEST_HINT.to_owned(),
            starts_in(8),
            INVITATION.to_owned(),
        ];
        let in_table: Vec<_> = table.split('`').skip(1).step_by(2).collect();
        assert_eq!(in_table, texts);
    }

    #[test]
    fn numbers_are_in_the_text() {
        let progress = ScanProgress {
            songs: 7,
            added: 320,
            skipped: 4,
        };
        assert_eq!(scanning(progress), "กำลังหาเพลง พบแล้ว 7 เพลง");
        let finished = News::ScanFinished(progress);
        assert_eq!(news(&finished), "เพิ่มแล้ว 320 เพลง ข้าม 4 ไฟล์");
    }
}
