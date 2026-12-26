//! All interface text, so that another language needs a change in one place only.

use std::time::Duration;

use qaraoke_library::{News, OpenError, ScanProgress};

use crate::player::Trouble;

pub const APP_NAME: &str = "Qaraoke";

pub const SEARCH: &str = "พิมพ์ชื่อเพลง นักร้อง หรือรหัสเพลง";
pub const NOTHING_FOUND: &str = "ไม่พบเพลงนี้ ลองพิมพ์ชื่อนักร้องหรือบางส่วนของชื่อเพลง";
pub const NO_SONGS: &str = "ยังไม่มีเพลง เพิ่มโฟลเดอร์เพลงของคุณ";
pub const ADD_FOLDER: &str = "เพิ่มโฟลเดอร์";
pub const SING_NOW: &str = "ร้องเลย";
pub const CLEAR_SEARCH: &str = "ล้างคำค้น";
pub const TO_STAGE: &str = "กลับไปร้อง";
pub const PAUSED: &str = "หยุดอยู่";

pub const ENTER_KEY: &str = "Enter";
pub const ESCAPE_KEY: &str = "Esc";
pub const ADD_FOLDER_KEY: &str = if cfg!(target_os = "macos") {
    "Cmd+O"
} else {
    "Ctrl+O"
};

/// A place in a song, as `2:05`.
pub fn time(time: Duration) -> String {
    let seconds = time.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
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

/// Why a file was skipped, from the code that the reader or the library gave.
pub fn reason(code: &str) -> &'static str {
    match code {
        "too-large" => "ไฟล์ใหญ่หรือยาวเกินไป",
        "music-cut-off" => "ไฟล์ดนตรีไม่ครบ",
        "not-midi" => "ไฟล์ดนตรีเสียหาย",
        "midi-kind" => "ไฟล์ดนตรีเป็นแบบที่ยังไม่รองรับ",
        "no-notes" => "ไฟล์ไม่มีดนตรี",
        "no-lyrics" => "ไฟล์ไม่มีเนื้อเพลง",
        "words-missing" => "ไม่มีไฟล์เนื้อเพลง (.lyr)",
        "times-missing" => "ไม่มีไฟล์จังหวะเนื้อเพลง (.cur)",
        "words-cut-off" => "ไฟล์เนื้อเพลงไม่ครบ",
        "times-cut-off" => "ไฟล์จังหวะเนื้อเพลงไม่ครบ",
        "not-a-song" => "ไฟล์นี้ไม่ใช่เพลง",
        "name" => "ชื่อไฟล์มีตัวอักษรที่อ่านไม่ได้",
        "panic" => "ไฟล์นี้ทำให้ตัวอ่านเพลงมีปัญหา",
        // Also what the system says about a file, which the library keeps as it is.
        _ => "อ่านไฟล์ไม่ได้ ตรวจว่าไดรฟ์ยังต่ออยู่",
    }
}
