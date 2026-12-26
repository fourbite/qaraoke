//! Shows the stage with a made-up song and prints how steady the frames are.
//!
//! `cargo run --release -p qaraoke --example stage`, with `-- --full-screen` for the whole display.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{App, AppContext, QuitMode};
use qaraoke::{main_window, player::Place, stage::Stage};
use qaraoke_song::LyricLine;

/// When each line starts and how long one character takes, in milliseconds.
const SONG: [(u64, u64, &str); 6] = [
    (4000, 180, "ที่บ้านมีน้ำใส"),
    (7500, 150, "ผู้ใหญ่นั่งปิ่นโต เก็บดาว"),
    (12_000, 150, "ก๋วยเตี๋ยวชามโตรอเราอยู่"),
    (22_000, 150, "คืนนี้ร้องเพลงด้วยกัน"),
    (26_500, 120, "ร้องดังๆ ให้ฟ้าได้ยิน"),
    (30_000, 200, "แล้วพบกันใหม่"),
];

fn main() {
    let full_screen = std::env::args().any(|arg| arg == "--full-screen");
    let lyrics: Vec<_> = SONG.into_iter().filter_map(made_up_line).collect();
    let end = lyrics.last().expect("the song has lines").last_start() + Duration::from_secs(1);

    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            let frames = Rc::new(RefCell::new(Vec::new()));
            let drawn = frames.clone();
            // Stands in for the player, which counts the audio it has played.
            let start = Instant::now();
            let place = move |_: &mut App| {
                drawn.borrow_mut().push(Instant::now());
                Place {
                    position: start.elapsed(),
                    is_moving: true,
                }
            };
            let window = main_window::open(cx, move |window, cx| {
                if full_screen {
                    window.toggle_fullscreen();
                }
                cx.new(|_| Stage::new("เพลงที่แต่งขึ้น".to_owned(), None, lyrics, place))
            });
            cx.spawn(async move |cx| {
                let window = window.await.expect("the window opens");
                cx.background_executor().timer(end).await;
                let shown = window.update(cx, |_, window, _| {
                    (window.viewport_size(), window.scale_factor())
                });
                println!("window: {shown:?}");
                report(&frames.borrow());
                cx.update(|cx| cx.quit());
            })
            .detach();
            cx.activate(true);
        });
}

fn made_up_line((start, step, text): (u64, u64, &str)) -> Option<LyricLine> {
    let times = (0..).map(|index| Duration::from_millis(start + index * step));
    let characters = text
        .char_indices()
        .map(|(at, c)| &text[at..at + c.len_utf8()]);
    LyricLine::new(times.zip(characters))
}

/// Leaves out the first two seconds, while the window opens.
fn report(frames: &[Instant]) {
    let steady = frames
        .iter()
        .skip_while(|at| **at < frames[0] + Duration::from_secs(2));
    let steady: Vec<_> = steady.collect();
    let mut gaps: Vec<_> = steady.windows(2).map(|pair| *pair[1] - *pair[0]).collect();
    gaps.sort();
    let part = |part: f64| gaps[((gaps.len() - 1) as f64 * part) as usize];
    let usual = part(0.5);
    let late = gaps.iter().filter(|gap| **gap > usual * 3 / 2).count();
    println!("frames: {}", gaps.len());
    println!(
        "median {usual:.2?}, 99% {:.2?}, longest {:.2?}",
        part(0.99),
        part(1.)
    );
    println!("later than one and a half frames: {late}");
}
