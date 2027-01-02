//! Measures the stage with scripts around the lyrics, off screen, and draws pictures of it.
//!
//! `cargo run --release -p qaraoke --example scripts -- <what>`, where what is
//!
//! - `frames <scripts> <width> <height> <seconds>`: the time of each frame until the graphics card is done with it. 1 is the
//!   truck, 3 are the truck, the teams and the paper, and 6 are scripts that take all that they may
//! - `pictures <folder>`: a few moments as PNG files
//! - `folder <package> <file> <width> <height> <seconds>`: one moment of the package in a folder, as a PNG file

use std::{
    cell::Cell,
    env,
    path::Path,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use gpui::{AppContext, BgraImage, Entity, TestAppContext, WindowHandle, px, size};
use qaraoke::{
    player::Place,
    plugins::Made,
    scripts::{self, Ready, Scripts, Song},
    stage::Stage,
    theme,
};
use qaraoke_plugins::script::{Clock, Tuning};
use qaraoke_song::{Beat, LyricLine};

const FRAME: Duration = Duration::from_nanos(16_666_667);
const LINES: [&str; 5] = [
    "ผู้ใหญ่นั่งปิ่นโต เก็บดาว",
    "ก๋วยเตี๋ยวชามโตรอเราอยู่",
    "ร้องเพลงด้วยกัน",
    "ให้ฟ้าได้ยินทั้งคืน",
    "ที่บ้านมีน้ำใส",
];
/// 120 beats in a minute.
const BEAT: u64 = 500;

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let number = |text: &str| text.parse::<u32>().expect("a number");
    match args[..] {
        ["frames", count, width, height, seconds] => frames(
            number(count) as usize,
            (number(width) as f32, number(height) as f32),
            Duration::from_secs(number(seconds).into()),
        ),
        ["pictures", folder] => pictures(Path::new(folder)),
        ["folder", package, file, width, height, seconds] => {
            let screen = (number(width) as f32, number(height) as f32);
            let show = Show::with(vec![ready(Path::new(package))], screen);
            picture(
                show,
                Duration::from_secs(number(seconds).into()),
                Path::new(file),
            );
        }
        _ => panic!("see the top of main.rs"),
    }
}

fn names(count: usize) -> Vec<&'static str> {
    if count > 3 {
        return vec!["greedy"; count];
    }
    ["truck", "teams", "paper"][..count].to_vec()
}

fn ready(folder: &Path) -> Ready {
    let made = Made::read(folder).unwrap_or_else(|refusal| panic!("{refusal:?}"));
    made.script.expect("it has a script")
}

struct Show {
    cx: TestAppContext,
    window: WindowHandle<Stage>,
    scripts: Entity<Scripts>,
    place: Rc<Cell<Duration>>,
}

impl Show {
    /// Scripts of ours, by their names.
    fn new(names: &[&str], screen: (f32, f32)) -> Self {
        let folder =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../qaraoke-plugins/examples/scripts");
        let scripts = names.iter().enumerate().map(|(number, name)| {
            let mut ready = ready(&folder.join(name));
            // The same one several times.
            ready.hash = format!("{name}-{number}");
            if *name == "greedy" {
                use qaraoke_plugins::DrawsOn::{Background, Stage, Top};
                ready.on = [Background, Stage, Top, Top, Top, Top][number];
            }
            ready
        });
        Self::with(scripts.collect(), screen)
    }

    /// `width` and `height` are the points of the screen.
    fn with(all: Vec<Ready>, (width, height): (f32, f32)) -> Self {
        let mut cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(gpui_platform::current_headless_renderer)
            .build();
        cx.update(|cx| theme::load_font(cx));
        let scripts = cx.new(|cx| Scripts::new(Clock::default(), scripts::seed(), cx));
        for ready in all {
            scripts.update(&mut cx, |scripts, cx| scripts.turn_on(ready, cx));
        }
        let place = Rc::new(Cell::new(Duration::ZERO));
        let (at, with) = (place.clone(), scripts.clone());
        // Off screen, two points of the screen are one unit of the window.
        let window = cx
            .open_headless_window(size(px(width / 2.), px(height / 2.)), |_, cx| {
                cx.new(|cx| {
                    let of_beat = at.clone();
                    let place = move |_: &mut gpui::App| Place {
                        position: at.get(),
                        is_moving: true,
                    };
                    let title = "คืนนี้ที่งานวัด".to_owned();
                    Stage::new(title, None, lyrics(), place).with_scripts(
                        with,
                        move |_| Some(beat_at(of_beat.get())),
                        cx,
                    )
                })
            })
            .expect("there is a renderer");
        scripts.update(&mut cx, |scripts, cx| {
            let song = Song {
                title: "คืนนี้ที่งานวัด".to_owned(),
                singer: "แนน".to_owned(),
                ..Song::default()
            };
            scripts.begin_song(song, Tuning::default(), cx);
        });
        cx.run_until_parked_with_frame();
        Self {
            cx,
            window,
            scripts,
            place,
        }
    }

    /// Draws the frame of this moment.
    fn draw(&mut self, at: Duration) {
        self.place.set(at);
        self.window
            .update(&mut self.cx, |_, _, cx| cx.notify())
            .expect("the window is open");
        self.cx.run_until_parked_with_frame();
    }

    fn is_idle(&self) -> bool {
        self.scripts
            .read_with(&self.cx, |scripts, _| scripts.are_idle())
    }
}

fn lyrics() -> Vec<LyricLine> {
    let starts = (2000_u64..).step_by(4000).take(1000);
    let lines = starts.zip(LINES.iter().cycle()).map(|(start, text)| {
        let times = (0..).map(|index| Duration::from_millis(start + index * 120));
        let characters = text
            .char_indices()
            .map(|(at, c)| &text[at..at + c.len_utf8()]);
        LyricLine::new(times.zip(characters)).expect("a line has words")
    });
    lines.collect()
}

fn beat_at(at: Duration) -> Beat {
    let number = at.as_millis() as u64 / BEAT;
    let start = Duration::from_millis(number * BEAT);
    Beat {
        start,
        end: start + Duration::from_millis(BEAT),
        beat: (number % 4) as u32,
        bar: (number / 4) as u32,
    }
}

/// As fast as a screen shows them: 60 in a second.
fn frames(count: usize, screen: (f32, f32), length: Duration) {
    let mut show = Show::new(&names(count), screen);
    let (mut times, mut ours) = (Vec::new(), Vec::new());
    let mut missed = 0;
    let start = Instant::now();
    let (mut due, mut last) = (Duration::ZERO, start);
    while due < length {
        thread::sleep((start + due).saturating_duration_since(Instant::now()));
        let before = Instant::now();
        // The clock of the app follows the real one, so that it notices when frames come late.
        show.cx.advance_clock(before - last);
        last = before;
        show.draw(start.elapsed());
        let reckoned = before.elapsed();
        // The picture is there only when the graphics card is done. Getting it takes the same time with and without scripts.
        let _ = show.cx.capture_screenshot(show.window.into());
        // The first two seconds have what is drawn for the first time.
        if due >= Duration::from_secs(2) {
            times.push(before.elapsed());
            ours.push(reckoned);
        }
        due += FRAME;
        while start.elapsed() > due + FRAME {
            due += FRAME;
            missed += 1;
        }
    }
    let over = times.iter().filter(|time| time.as_millis() >= 50).count();
    let long: Vec<_> = times
        .iter()
        .enumerate()
        .filter(|(_, time)| time.as_millis() >= 50)
        .map(|(at, time)| format!("{} ms after frame {at}", time.as_millis()))
        .take(10)
        .collect();
    let (ends, shapes) = show
        .scripts
        .read_with(&show.cx, |scripts, _| (scripts.stopped(), scripts.shapes()));
    times.sort();
    ours.sort();
    let of_ours = |part: f64| ours[((ours.len() - 1) as f64 * part) as usize].as_secs_f64() * 1000.;
    let part = |part: f64| times[((times.len() - 1) as f64 * part) as usize].as_secs_f64() * 1000.;
    println!(
        "{count} scripts, {} x {}: median {:.1} ms, 99% {:.1} ms, longest {:.1} ms, {over} of {} over 50 ms, {missed} missed, stopped: {ends}, {shapes} shapes in the last one",
        screen.0,
        screen.1,
        part(0.5),
        part(0.99),
        part(1.),
        times.len(),
    );
    println!(
        "  until the graphics card gets it: median {:.1} ms, 99% {:.1} ms",
        of_ours(0.5),
        of_ours(0.99),
    );
    if !long.is_empty() {
        println!("  {}", long.join(", "));
    }
}

fn pictures(folder: &Path) {
    std::fs::create_dir_all(folder).expect("a folder");
    for (name, screen, names, at) in [
        ("scripts", (1920., 1080.), &["truck", "teams"][..], 11_200),
        (
            "paper",
            (1920., 1080.),
            &["truck", "teams", "paper"][..],
            15_300,
        ),
        ("small", (960., 600.), &["truck", "teams"][..], 7_100),
        ("large", (3840., 2160.), &["truck", "teams"][..], 23_100),
        ("title", (1920., 1080.), &["truck", "teams"][..], 3_000),
    ] {
        let show = Show::new(names, screen);
        picture(
            show,
            Duration::from_millis(at),
            &folder.join(format!("{name}.png")),
        );
    }
}

/// Goes to this moment of the song as the app would, and saves what is there.
fn picture(mut show: Show, at: Duration, file: &Path) {
    for step in (0..=at.as_millis() as u64).step_by(40) {
        let begin = Instant::now();
        loop {
            show.draw(Duration::from_millis(step));
            if show.is_idle() {
                break;
            }
            assert!(
                begin.elapsed() < Duration::from_secs(20),
                "it does not answer"
            );
            thread::sleep(Duration::from_millis(1));
        }
        show.cx.advance_clock(Duration::from_millis(40));
    }
    show.draw(at);
    let picture = show.cx.capture_screenshot(show.window.into());
    save(&picture.expect("the renderer gives the picture back"), file);
}

fn save(picture: &BgraImage, file: &Path) {
    let bytes: Vec<u8> = picture
        .pixels()
        .iter()
        .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
        .collect();
    let (width, height) = (
        picture.size().width.0 as u32,
        picture.size().height.0 as u32,
    );
    image::save_buffer(file, &bytes, width, height, image::ColorType::Rgb8)
        .expect("the folder is there");
}
