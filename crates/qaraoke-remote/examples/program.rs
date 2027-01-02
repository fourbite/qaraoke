//! A song without the app, to try a program with: `cargo run -p qaraoke-remote --example program`.
//!
//! It is made up, makes no sound and begins again and again. What the program asks for is only printed.

use std::{
    error::Error,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use qaraoke_plugins::script::{Event, Piece, Script, Tuning, What};
use qaraoke_remote::{ProgramCode, Programs};
use serde_json::{Map, Value};

const BEAT: Duration = Duration::from_millis(500);
const WORDS: [&str; 4] = ["ร้อง ", "เพลง ", "กัน ", "ไหม"];

fn main() -> Result<(), Box<dyn Error>> {
    let (sender, joined) = mpsc::channel();
    let code = ProgramCode::new()?;
    let programs = Programs::start(Programs::PORT, code, move || {
        let (script, outside) = Script::outside(|| {});
        let _ = sender.send(script);
        outside
    })?;
    println!("{}\n{code}", programs.address());
    let began = Instant::now();
    let mut inside: Vec<Script> = Vec::new();
    for beat in 0..=u32::MAX {
        let (song, beat) = (beat / 32, beat % 32);
        let at = BEAT * beat;
        for script in &inside {
            for act in script.take_asks().acts {
                println!("{act:?}");
            }
        }
        inside.retain(|script| !script.is_gone());
        if beat == 0 {
            // Those that come in the middle wait for the next start.
            inside.extend(joined.try_iter());
        }
        let tell = |at, what| {
            let now = began.elapsed();
            let event = Event { at, now, what };
            inside.iter().for_each(|script| script.tell(event.clone()));
        };
        if beat == 0 {
            tell(at, start(song));
        }
        if beat % 8 == 2 {
            // Two beats before its first word.
            tell(at + BEAT * 2, line(beat / 8));
        }
        let (bar, beat_of_bar) = (beat / 4, beat % 4);
        tell(
            at,
            What::Beat {
                beat: beat_of_bar,
                bar,
                every: BEAT,
            },
        );
        thread::sleep(
            (began + BEAT * (song * 32 + beat + 1)).saturating_duration_since(Instant::now()),
        );
    }
    Ok(())
}

fn start(number: u32) -> What {
    What::Start {
        width: 177.8,
        title: format!("เพลงที่ {}", number + 1),
        artist: "Nobody".to_owned(),
        length: BEAT * 32,
        tuning: Tuning::default(),
        number,
        singer: String::new(),
        settings: Map::new(),
        remembered: Value::Null,
        is_new_song: true,
    }
}

fn line(line: u32) -> What {
    let times = (line * 8 + 4..).zip(WORDS);
    let times = times.map(|(beat, word)| Piece(BEAT * beat, word.to_owned()));
    What::Line {
        line: line as usize,
        text: WORDS.concat(),
        times: times.collect(),
    }
}
