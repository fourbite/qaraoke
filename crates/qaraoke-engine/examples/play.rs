//! Plays a MIDI file, to listen to the player.
//!
//! `cargo run --release -p qaraoke-engine --example play -- sounds.sf2 song.mid`

use std::{
    error::Error,
    io::BufRead,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    time::Duration,
};

use qaraoke_engine::{Command, Key, Output, SoundFont, Speed, State};
use qaraoke_song::{Channel, Music};

const HELP: &str = "Type a command and Enter:
  pause, play, stop, quit
  key -12..12, speed 50..150, seek SECONDS, off CHANNEL, on CHANNEL";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [sounds, song] = args.as_slice() else {
        return Err("give a SoundFont and a MIDI file".into());
    };
    let music = Music::from_midi(&std::fs::read(song)?)?;
    let length = music.duration();
    // macOS keeps the session of a program that ends while its speaker is open. So Ctrl + C only ends the loop.
    let is_stopped = Arc::new(AtomicBool::new(false));
    let stop = is_stopped.clone();
    ctrlc::set_handler(move || stop.store(true, Ordering::Relaxed))?;
    let (output, mut controls) = Output::open(None, &SoundFont::open(Path::new(sounds))?)?;
    controls.send(Command::Load(Arc::new(music)))?;
    controls.send(Command::Play)?;
    println!("{HELP}");

    let lines = read_lines();
    let mut has_input = true;
    while !output.is_lost() {
        if is_stopped.load(Ordering::Relaxed) {
            return Ok(());
        }
        let line = if has_input {
            lines.recv_timeout(Duration::from_millis(200))
        } else {
            std::thread::sleep(Duration::from_millis(200));
            Err(RecvTimeoutError::Timeout)
        };
        match line {
            Ok(line) if line == "quit" => return Ok(()),
            Ok(line) => match parse(&line) {
                Some(command) => controls.send(command)?,
                None => println!("{HELP}"),
            },
            Err(error) => has_input &= error == RecvTimeoutError::Timeout,
        }
        let position = controls.position(output.now());
        println!(
            "{:7.2} / {:.2}",
            position.as_secs_f64(),
            length.as_secs_f64()
        );
        if controls.state() == State::Ended && position >= length {
            // Lets the last note fade.
            std::thread::sleep(Duration::from_secs(1));
            return Ok(());
        }
    }
    Err("the audio device is gone".into())
}

fn read_lines() -> mpsc::Receiver<String> {
    let (sender, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                return;
            }
        }
    });
    lines
}

fn parse(line: &str) -> Option<Command> {
    let (name, value) = line.split_once(' ').unwrap_or((line, ""));
    Some(match name {
        "play" => Command::Play,
        "pause" => Command::Pause,
        "stop" => Command::Stop,
        "key" => Command::Key(Key::new(value.parse().ok()?)),
        "speed" => Command::Speed(Speed::new(value.parse().ok()?)),
        "seek" => Command::Seek(Duration::try_from_secs_f64(value.parse().ok()?).ok()?),
        "off" => Command::Mute(Channel::from_number(value.parse().ok()?)?, true),
        "on" => Command::Mute(Channel::from_number(value.parse().ok()?)?, false),
        _ => return None,
    })
}
