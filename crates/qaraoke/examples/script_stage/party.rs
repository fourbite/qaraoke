//! A made-up song for as long as somebody measures, and what the scripts hear of it.

use std::{ops::Range, time::Duration};

use qaraoke_song::LyricLine;
use serde_json::{Value, json};

use super::{
    engine::{Clock, Way},
    script::{Package, Script},
    show::Images,
};

pub const TITLE: &str = "คืนนี้ที่งานวัด";
const LINES: [&str; 5] = [
    "ผู้ใหญ่นั่งปิ่นโต เก็บดาว",
    "ก๋วยเตี๋ยวชามโตรอเราอยู่",
    "ร้องเพลงด้วยกัน",
    "ให้ฟ้าได้ยินทั้งคืน",
    "ที่บ้านมีน้ำใส",
];
const SINGERS: [&str; 4] = ["แนน", "ต้น", "ฝน", "บอย"];
/// 120 beats in a minute.
pub const BEAT: u64 = 500;
const LINE: u64 = 4000;
/// So many lines are one turn, and then the next one sings.
const TURN: u64 = 4;

pub fn lyrics(length: Duration) -> Vec<LyricLine> {
    let starts = (2000..length.as_millis() as u64 + 2 * LINE).step_by(LINE as usize);
    let lines = starts.zip(LINES.iter().cycle()).map(|(start, text)| {
        let times = (0..).map(|index| Duration::from_millis(start + index * 120));
        let characters = text
            .char_indices()
            .map(|(at, c)| &text[at..at + c.len_utf8()]);
        LyricLine::new(times.zip(characters)).expect("a line has words")
    });
    lines.collect()
}

/// All that a script hears before the song.
pub fn start(width: f32) -> Value {
    json!({
        "what": "start", "at": 0, "width": width, "title": TITLE,
        "settings": {"teams": ["ส้ม", "ฟ้า"]},
    })
}

/// What happens in this part of the song.
pub fn events(during: Range<u64>, lyrics: &[LyricLine]) -> Vec<Value> {
    let mut events = Vec::new();
    for at in during {
        if at % (TURN * LINE) == 0 {
            let number = at / (TURN * LINE);
            if number > 0 {
                let points = 60 + number * 17 % 40;
                events.push(json!({"what": "points", "at": at, "points": points}));
            }
            let singer = SINGERS[number as usize % SINGERS.len()];
            events.push(json!({"what": "next", "at": at, "number": number, "singer": singer}));
        }
        if at % LINE == 2000 {
            let line = (at / LINE) as usize;
            let text = lyrics.get(line).map(LyricLine::text);
            events.push(json!({"what": "line", "at": at, "line": line, "text": text}));
        }
        if at % 7300 == 7299 {
            let key = if at / 7300 % 2 == 0 { "1" } else { "2" };
            events.push(json!({"what": "key", "at": at, "key": key}));
        }
        if at % BEAT == 0 {
            let beat = at / BEAT;
            events.push(json!({
                "what": "beat", "at": at, "every": BEAT, "beat": beat % 4, "bar": beat / 4,
            }));
        }
    }
    events
}

/// The first ones of these: the truck, the teams, and one that draws as much as it can.
pub fn packages(count: usize) -> Vec<(Package, Images)> {
    let package = |name: &str, script: &str, images: &[(&str, &[u8])]| {
        let files: Vec<_> = images.iter().map(|(_, file)| *file).collect();
        let package = Package {
            name: name.to_owned(),
            script: script.to_owned(),
            images: images.iter().map(|(name, _)| (*name).to_owned()).collect(),
        };
        (package, Images::read(&files))
    };
    let all = [
        package(
            "truck",
            include_str!("scripts/truck/script.js"),
            &[("wheel.png", include_bytes!("scripts/truck/wheel.png"))],
        ),
        package("teams", include_str!("scripts/teams/script.js"), &[]),
        package("paper", include_str!("scripts/paper/script.js"), &[]),
    ];
    all.into_iter().take(count).collect()
}

pub fn scripts(way: Way, count: usize, clock: &Clock) -> Vec<(Script, Images)> {
    let start = |(package, images)| (Script::start(way, package, clock.clone()), images);
    packages(count).into_iter().map(start).collect()
}
