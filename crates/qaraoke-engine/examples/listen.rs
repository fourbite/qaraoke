//! Prints the notes that somebody sings, to try a real microphone and a real voice.
//!
//! `cargo run --release -p qaraoke-engine --example listen` lists the microphones, and with `-- "NAME"` it
//! listens to that one until Ctrl + C. The system may ask first. The sound is not saved.

use std::{
    error::Error,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::sleep,
    time::Duration,
};

use qaraoke_engine::{Input, NoteFinder, input_devices};

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

fn main() -> Result<(), Box<dyn Error>> {
    let devices = input_devices();
    let Some(name) = std::env::args().nth(1) else {
        for device in devices {
            println!("{}", device.name);
        }
        return Ok(());
    };
    let device = devices.into_iter().find(|device| device.name == name);
    let device = device.ok_or("there is no microphone with this name")?;
    let failed = |error| format!("the microphone does not open: {error:?}");
    // macOS can keep the session of a program that ends while a stream is open. So Ctrl + C only ends the loop.
    let is_stopped = Arc::new(AtomicBool::new(false));
    let stop = is_stopped.clone();
    ctrlc::set_handler(move || stop.store(true, Ordering::Relaxed))?;
    let (input, mut heard) = Input::open(&device.id).map_err(failed)?;
    input.start().map_err(failed)?;
    let mut finder = NoteFinder::new(heard.sample_rate());
    while !input.is_lost() {
        if is_stopped.load(Ordering::Relaxed) {
            return Ok(());
        }
        sleep(Duration::from_millis(100));
        let mut notes = Vec::new();
        heard.take(|samples, sung_at| notes.extend(finder.hear(samples, sung_at)));
        if let Some(sung) = notes.last() {
            let note = sung.note.round() as usize;
            let (name, octave) = (NAMES[note % 12], note / 12);
            println!("{name}{} {:3.0}%", octave as i32 - 1, sung.sureness * 100.);
        }
    }
    Err("the microphone is gone".into())
}
