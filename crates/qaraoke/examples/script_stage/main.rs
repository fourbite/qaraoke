//! A try-out for https://github.com/fourbite/qaraoke/issues/181: scripts draw around the lyrics. Not for the app.
//!
//! `cargo run --release -p qaraoke --features measure --example script_stage -- <what>`, where what is
//!
//! - `frames <box|app> <scripts> <width> <height> <seconds>`: the time of each frame, off screen
//! - `answers <box|app>`: the time of each answer, without drawing
//! - `bad <box|app>`: how long each script that misbehaves goes on
//! - `memory <box|app> <scripts>`: waits for ten seconds of the song, and then for somebody who looks from outside
//! - `pictures <folder>`: a few moments of the song as PNG files

mod bad;
mod engine;
mod flash;
mod in_app;
mod in_box;
mod party;
mod picture;
mod screen;
mod script;
mod show;
#[cfg(test)]
mod tests;
mod values;

use std::{
    env,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use engine::{Clock, Way};
use screen::Screen;
use script::{Package, Script};
use show::Show;

const FRAME: Duration = Duration::from_nanos(16_666_667);

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let number = |text: &str| text.parse::<u32>().expect("a number");
    match args[..] {
        ["frames", way, count, width, height, seconds] => frames(
            read_way(way),
            number(count) as usize,
            (number(width) as f32, number(height) as f32),
            Duration::from_secs(number(seconds).into()),
        ),
        ["answers", way] => answers(read_way(way)),
        ["bad", way] => bad_ones(read_way(way)),
        ["memory", way, count] => memory(read_way(way), number(count) as usize),
        ["pictures", folder] => pictures(folder),
        _ => panic!("see the top of main.rs"),
    }
}

fn read_way(name: &str) -> Way {
    let is_it = |way: &Way| format!("{way:?}").eq_ignore_ascii_case(name);
    Way::ALL.into_iter().find(is_it).expect("box or app")
}

fn clock() -> Clock {
    Arc::new(Instant::now)
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.
}

/// The median, the slowest one in 100, the slowest, and how many there are.
fn summary(mut times: Vec<Duration>) -> String {
    if times.is_empty() {
        return "not known".to_owned();
    }
    times.sort();
    let part = |part: f64| milliseconds(times[((times.len() - 1) as f64 * part) as usize]);
    format!(
        "median {:.2} ms, 99% {:.2} ms, longest {:.2} ms, of {}",
        part(0.5),
        part(0.99),
        part(1.),
        times.len()
    )
}

/// As fast as a screen shows them: 60 in a second.
fn frames(way: Way, count: usize, (width, height): (f32, f32), length: Duration) {
    let lyrics = party::lyrics(length);
    let scripts = party::scripts(way, count, &clock());
    let mut screen = Screen::new(width, height, Show::new(lyrics.clone(), scripts));
    let picture = screen.picture().size();
    screen.show(|show| show.tell(&party::start(100. * width / height)));

    let (mut whole, mut on_card, mut late) = (Vec::new(), Vec::new(), Vec::new());
    let (mut missed, mut told) = (0, 0);
    let start = Instant::now();
    let mut due = Duration::ZERO;
    while due < length {
        thread::sleep((start + due).saturating_duration_since(Instant::now()));
        let position = start.elapsed();
        let now = position.as_millis() as u64 + 1;
        for event in party::events(told..now, &lyrics) {
            screen.show(|show| show.tell(&event));
        }
        told = now;
        let before = Instant::now();
        let card = screen.draw(position);
        // The first second has what is drawn for the first time.
        if due >= Duration::from_secs(1) {
            whole.push(before.elapsed());
            on_card.extend(card);
            late.push((start.elapsed()).saturating_sub(due));
        }
        due += FRAME;
        while start.elapsed() > due + FRAME {
            due += FRAME;
            missed += 1;
        }
    }
    println!(
        "frames, {way:?}, {count} scripts, {} x {}, {} s",
        picture.width.0,
        picture.height.0,
        length.as_secs()
    );
    println!("  frame: {}", summary(whole.clone()));
    println!("  graphics card: {}", summary(on_card));
    println!("  words behind the song: {}", summary(late));
    let over = |most: u64| {
        let most = Duration::from_millis(most);
        whole.iter().filter(|time| **time > most).count()
    };
    let held = screen.show(|show| show.held_frames);
    println!(
        "  missed frames: {missed}, over 16 ms: {}, over 50 ms: {}, held for a flash: {held}",
        over(16),
        over(50)
    );
    screen.show(|show| show.scripts().for_each(report));
}

fn report(script: &Script) {
    let report = script.report();
    println!(
        "  {}: first picture after {:.0} ms, answers: {}, misses: {}, stopped: {:?}",
        script.name,
        report.first.map_or(f64::NAN, milliseconds),
        summary(report.answers),
        report.misses,
        script.end()
    );
}

/// Two minutes of the song, one script after the other.
fn answers(way: Way) {
    println!("answers, {way:?}");
    let lyrics = party::lyrics(Duration::from_secs(120));
    for (package, _) in party::packages(3) {
        let script = Script::start(way, package, clock());
        script.tell(party::start(178.));
        for event in party::events(0..120_000, &lyrics) {
            while !script.is_idle() {
                thread::sleep(Duration::from_micros(200));
            }
            script.tell(event);
        }
        while !script.is_idle() {
            thread::sleep(Duration::from_millis(1));
        }
        report(&script);
    }
    // How many shapes fit into the time.
    for count in [50, 100, 200, 300, 500] {
        let source =
            include_str!("scripts/paper/script.js").replace("ON_BEATS = false", "ON_BEATS = true");
        let package = Package {
            name: format!("{count} new shapes with every beat"),
            script: source.replace("PIECES = 500", &format!("PIECES = {count}")),
            images: Vec::new(),
        };
        let script = Script::start(way, package, clock());
        script.tell(party::start(178.));
        for event in party::events(0..20_000, &[]) {
            while !script.is_idle() {
                thread::sleep(Duration::from_micros(200));
            }
            script.tell(event);
        }
        while !script.is_idle() {
            thread::sleep(Duration::from_millis(1));
        }
        report(&script);
    }
}

fn bad_ones(way: Way) {
    println!("scripts that misbehave, {way:?}");
    for (name, script, _) in bad::BAD {
        let package = Package {
            name: name.to_owned(),
            script: script.to_owned(),
            images: Vec::new(),
        };
        let script = Script::start(way, package, clock());
        let start = Instant::now();
        while script.end().is_none() && start.elapsed() < Duration::from_secs(20) {
            script.tell(serde_json::json!({"what": "beat"}));
            thread::sleep(Duration::from_millis(1));
        }
        println!(
            "  {name}: {:?} after {:.0} ms",
            script.end(),
            milliseconds(start.elapsed())
        );
    }
}

fn memory(way: Way, count: usize) {
    let lyrics = party::lyrics(Duration::from_secs(10));
    let scripts = party::scripts(way, count, &clock());
    for (script, _) in &scripts {
        script.tell(party::start(178.));
    }
    for beat in 0..20 {
        thread::sleep(Duration::from_millis(100));
        for event in party::events(beat * 500..(beat + 1) * 500, &lyrics) {
            scripts
                .iter()
                .for_each(|(script, _)| script.tell(event.clone()));
        }
    }
    println!("ready");
    thread::sleep(Duration::from_secs(5));
    assert!(scripts.iter().all(|(script, _)| script.end().is_none()));
}

fn pictures(folder: &str) {
    let lyrics = party::lyrics(Duration::from_secs(60));
    // It stands still, so that a script is never late here.
    let start = Instant::now();
    let clock: Clock = Arc::new(move || start);
    for (name, count) in [("one", 1), ("two", 2), ("three", 3)] {
        let scripts = party::scripts(Way::Box, count, &clock);
        let mut screen = Screen::new(1920., 1080., Show::new(lyrics.clone(), scripts));
        screen.show(|show| show.tell(&party::start(1920. / 10.8)));
        let mut told = 0;
        for at in (0..52_000).step_by(100) {
            for event in party::events(told..at, &lyrics) {
                screen.show(|show| show.tell(&event));
            }
            told = at;
            while !screen.show(|show| show.scripts().all(Script::is_idle)) {
                thread::sleep(Duration::from_millis(1));
            }
            screen.draw(Duration::from_millis(at));
        }
        let picture = screen.picture();
        let size = picture.size();
        let bytes: Vec<u8> = picture
            .pixels()
            .iter()
            .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
            .collect();
        let file = std::path::Path::new(folder).join(format!("{name}.png"));
        let (width, height) = (size.width.0 as u32, size.height.0 as u32);
        image::save_buffer(file, &bytes, width, height, image::ColorType::Rgb8)
            .expect("the folder is there");
    }
}
