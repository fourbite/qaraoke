//! All interface text, so that another language needs a change in one place only.

use std::time::Duration;

use qaraoke_library::{News, OpenError, ScanProgress};

use crate::player::Trouble;

pub const APP_NAME: &str = "Qaraoke";

/// The greeting at midnight, above the year.
pub const HAPPY_NEW_YEAR: &str = "สวัสดีปีใหม่";

pub const SEARCH: &str = "พิมพ์ชื่อเพลง นักร้อง หรือรหัสเพลง";
pub const NOTHING_FOUND: &str = "ไม่พบเพลงนี้ ลองพิมพ์ชื่อนักร้องหรือบางส่วนของชื่อเพลง";
pub const NO_SONGS: &str = "ยังไม่มีเพลง เพิ่มโฟลเดอร์เพลงของคุณ";
pub const ADD_FOLDER: &str = "เพิ่มโฟลเดอร์";
pub const SING_NOW: &str = "ร้องเลย";
pub const CLEAR_SEARCH: &str = "ล้างคำค้น";
pub const TO_STAGE: &str = "กลับไปร้อง";

pub const ENTER_KEY: &str = "Enter";
pub const ESCAPE_KEY: &str = "Esc";
pub const ADD_FOLDER_KEY: &str = if cfg!(target_os = "macos") {
    "Cmd+O"
} else {
    "Ctrl+O"
};

/// A place in a song, or the time until the new year, as `2:05`.
pub fn time(time: Duration) -> String {
    let seconds = time.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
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
        Trouble::NoOutput => "เปิดลำโพงไม่ได้ ตรวจการเชื่อมต่อแล้วเลือกเพลงอีกครั้ง".to_owned(),
        Trouble::OutputLost => "ลำโพงหลุดการเชื่อมต่อ เลือกเพลงอีกครั้งเพื่อร้องต่อ".to_owned(),
        Trouble::Song(code) => format!("เปิดเพลงนี้ไม่ได้ {}", reason(code)),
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
    use super::*;

    #[test]
    fn a_time_has_two_digits_for_the_seconds() {
        assert_eq!(time(Duration::from_millis(65_900)), "1:05");
        assert_eq!(time(Duration::from_secs(3599)), "59:59");
        let place = |is_playing| place(Duration::from_secs(5), Duration::from_secs(60), is_playing);
        assert_eq!(place(true), "0:05 / 1:00");
        assert_eq!(place(false), "หยุดอยู่ 0:05 / 1:00");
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
