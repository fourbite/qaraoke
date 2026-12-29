//! Shows the stage with a made-up song and prints how steady the frames are.
//!
//! `cargo run --release -p qaraoke --example stage`, with `-- --full-screen` for the whole display and
//! `-- --picture` for a made-up picture behind the lyrics, or `-- --moving` for the one that moves with the
//! instruments, which are made up too.

mod common;

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{App, AppContext, QuitMode};
use image::{Rgb, RgbImage};
use qaraoke::{background::Background, main_window, player::Place, stage::Stage};
use qaraoke_engine::Strengths;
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
    let has_picture = std::env::args().any(|arg| arg == "--picture");
    let moves = std::env::args().any(|arg| arg == "--moving");
    let folder = std::env::temp_dir().join("qaraoke-stage-picture");
    let lyrics: Vec<_> = SONG.into_iter().filter_map(made_up_line).collect();
    let end = lyrics.last().expect("the song has lines").last_start() + Duration::from_secs(1);

    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            // It has to live as long as the window.
            let background = cx.new(|cx| Background::new(&folder, cx));
            background.update(cx, |background, cx| {
                if has_picture {
                    background.choose(busy_picture(&folder), cx);
                }
                if moves {
                    background.set_moving(true, cx);
                }
            });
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
                let strengths = move |_: &mut App| made_up_strengths(start.elapsed());
                cx.new(|_| {
                    Stage::new("เพลงที่แต่งขึ้น".to_owned(), None, lyrics, place)
                        .with_strengths(strengths)
                })
            });
            cx.spawn(async move |cx| {
                let window = window.await.expect("the window opens");
                cx.background_executor().timer(end).await;
                let shown = window.update(cx, |_, window, _| {
                    (window.viewport_size(), window.scale_factor())
                });
                let is_shown = cx.update(|cx| Background::has_picture(cx));
                assert_eq!(is_shown, has_picture && !moves);
                drop(background);
                let _ = std::fs::remove_dir_all(&folder);
                println!("window: {shown:?}, picture: {is_shown}, moving: {moves}");
                common::report_frames(&frames.borrow());
                cx.update(|cx| cx.quit());
            })
            .detach();
            cx.activate(true);
        });
}

/// As large as a television, and with something bright in every place.
fn busy_picture(folder: &Path) -> PathBuf {
    let picture = RgbImage::from_fn(3840, 2160, |x, y| {
        Rgb([x / 8, y / 5, x / 3 + y / 7].map(|value| value as u8))
    });
    std::fs::create_dir_all(folder).expect("a temporary folder");
    let file = folder.join("original.png");
    picture.save(&file).expect("the picture is saved");
    file
}

/// Each group plays again and again, at its own pace.
fn made_up_strengths(at: Duration) -> Strengths {
    let strengths = [500, 750, 330, 2000, 1100].map(|every| {
        let since = at.as_millis() % every;
        1. - since as f32 / every as f32
    });
    Strengths::new(strengths)
}

fn made_up_line((start, step, text): (u64, u64, &str)) -> Option<LyricLine> {
    let times = (0..).map(|index| Duration::from_millis(start + index * step));
    let characters = text
        .char_indices()
        .map(|(at, c)| &text[at..at + c.len_utf8()]);
    LyricLine::new(times.zip(characters))
}
