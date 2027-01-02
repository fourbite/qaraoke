//! What scripts draw around the lyrics, read from the drawn picture.

use std::sync::Arc;

use qaraoke_plugins::{DrawsOn, Line, linear, luminance, script::Source};
use serde_json::{Value, json};

use super::*;
use crate::{
    patience::WAITING,
    plugins::tests::ready_script,
    scripts::{Ready, Song},
    theme::Theme,
};
use qaraoke_plugins::script::Tuning;

struct Drawn {
    screen: Screen,
    scripts: Entity<Scripts>,
}

fn source(script: &str) -> Ready {
    Ready {
        hash: script.to_owned(),
        name: Line {
            thai: "ทดสอบ".to_owned(),
            english: "Test".to_owned(),
        },
        on: DrawsOn::Stage,
        source: Source {
            text: script.to_owned(),
            ..Source::default()
        },
        images: Vec::new(),
        sounds: Vec::new(),
        settings: Default::default(),
        remembered: Value::Null,
        hears_voice: false,
        reach: Default::default(),
    }
}

/// A script that draws one thing, and nothing new after that.
fn draws(answer: Value) -> Ready {
    source(&format!(
        "function hear(event) {{ if (event.what === 'start') return {answer}; }}"
    ))
}

fn shapes(shapes: Value) -> Value {
    json!({"parts": [{"name": "a", "shapes": shapes}]})
}

impl Drawn {
    fn new(window: (f32, f32), lyrics: Vec<LyricLine>, ready: Vec<Ready>) -> Self {
        Self::with_seed(crate::scripts::seed(), window, lyrics, ready)
    }

    /// With other points for the guard.
    fn with_seed(seed: u64, window: (f32, f32), lyrics: Vec<LyricLine>, ready: Vec<Ready>) -> Self {
        let mut screen = Screen::new(window, lyrics);
        // No answer is late on a busy computer.
        let clock = qaraoke_plugins::script::Clock {
            worked: Arc::new(|| Duration::ZERO),
            ..Default::default()
        };
        screen.cx.executor().allow_parking();
        let scripts = screen.cx.new(|cx| Scripts::new(clock, seed, cx));
        let with = scripts.clone();
        screen
            .window
            .update(&mut *screen.cx, |stage, _, cx| {
                let old = std::mem::replace(
                    stage,
                    Stage::new(String::new(), None, vec![], |_| Place::default()),
                );
                *stage = old.with_scripts(with, |_| None, cx);
                cx.notify();
            })
            .unwrap();
        scripts.update(&mut *screen.cx, |scripts, cx| {
            for ready in ready {
                scripts.turn_on(ready, cx);
            }
            scripts.begin_song(Song::default(), Tuning::default(), cx);
        });
        let mut drawn = Self { screen, scripts };
        drawn.hear(Duration::ZERO);
        drawn
    }

    /// Lets the scripts hear all of it, and shows what they answer.
    #[track_caller]
    fn settle(&mut self, at: Duration) -> Picture {
        self.hear(at);
        self.screen.picture_at(at)
    }

    /// The same without a picture. One of each frame would take most of the time of these tests.
    #[track_caller]
    fn hear(&mut self, at: Duration) {
        let begin = std::time::Instant::now();
        loop {
            self.screen.frame_at(at);
            if self
                .scripts
                .read_with(&*self.screen.cx, |it, _| it.are_idle())
            {
                self.screen.cx.run_until_parked();
                return self.screen.frame_at(at);
            }
            WAITING.check(begin.elapsed());
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Gives the song a beat each so many ms. The number that comes back is the start of the one that is on.
    fn with_beats(&mut self, every: u64) -> Rc<Cell<u64>> {
        let on = Rc::new(Cell::new(0));
        let of_song = on.clone();
        let window = self.screen.window;
        window
            .update(&mut *self.screen.cx, |stage, _, _| {
                let with = stage.scripts.as_mut().unwrap();
                with.beat = Box::new(move |_| {
                    let start = Duration::from_millis(of_song.get());
                    let number = (of_song.get() / every) as u32;
                    Some(Beat {
                        start,
                        end: start + Duration::from_millis(every),
                        beat: number % 4,
                        bar: number / 4,
                    })
                });
            })
            .unwrap();
        on
    }

    /// The picture after so much real time.
    fn after(&mut self, time: Duration, at: Duration) -> Picture {
        self.screen.cx.advance_clock(time);
        self.screen.picture_at(at)
    }
}

impl Picture {
    fn height(&self) -> usize {
        self.pixels.len() / self.width
    }

    /// The light of a pixel, at parts of the width and the height.
    fn light(&self, x: f32, y: f32) -> f32 {
        let at = |part: f32, size: usize| ((part * size as f32) as usize).min(size - 1);
        light(self.pixels[at(y, self.height()) * self.width + at(x, self.width)])
    }

    /// The light and the saturated red of single pixels, in a grid of 64 x 36.
    fn signals(&self) -> Vec<[f32; 2]> {
        let at = |number: usize, count: usize, size: usize| (number * 2 + 1) * size / count / 2;
        let pixel = |x: usize, y: usize| {
            self.pixels[at(y, 36, self.height()) * self.width + at(x, 64, self.width)]
        };
        let signals = (0..64 * 36).map(|number| {
            let pixel = pixel(number % 64, number / 64);
            let [blue, green, red] = [0, 1, 2].map(|it| linear(f32::from(pixel[it]) / 255.));
            let is_red = red >= 0.8 * (red + green + blue);
            [light(pixel), if is_red { red - green - blue } else { 0. }]
        });
        signals.collect()
    }
}

fn light([blue, green, red, _]: [u8; 4]) -> f32 {
    luminance([red, green, blue].map(|it| linear(f32::from(it) / 255.)))
}

fn whole(color: &str) -> Value {
    json!({"rect": [0, 0, 400, 100], "color": color})
}

fn two_lines() -> Vec<LyricLine> {
    vec![line(1, "ร้องเพลงกัน"), line(90, "คืนนี้")]
}

#[test]
fn the_lyrics_can_be_read_on_a_white_stage_in_every_window() {
    let long = "ร้องเพลงด้วยกัน ทั้งคืนจนฟ้าสาง ".repeat(3);
    for window in WINDOWS {
        for lyrics in [two_lines(), vec![line(1, &long), line(90, &long)]] {
            let mut drawn = Drawn::new(
                window,
                lyrics,
                vec![draws(shapes(json!([whole("#ffffff")])))],
            );
            let picture = drawn.settle(secs(50));
            assert_eq!(picture.light(0.01, 0.99), 1., "the stage is white");
            let colors = Theme::Night.colors();
            assert!(
                picture.has(colors.accent) && picture.has(colors.muted),
                "{window:?}"
            );
            // The dark place reaches around every letter: at the ends of each row and between the rows.
            let bearable = drawn.screen.cx.update(|cx| theme::brightest_behind(cx));
            let rows = drawn.screen.rows();
            let both = rows.iter().copied().reduce(|one, other| one.union(&other));
            let [first, last] = both.map(|it| [it.left(), it.right()]).unwrap();
            for bounds in rows {
                let [x, y] = [
                    [bounds.left(), bounds.center().x, bounds.right()].map(|x| x / px(window.0)),
                    [bounds.top(), bounds.center().y, bounds.bottom()].map(|y| y / px(window.1)),
                ];
                // Right above a row there is no letter, only what is behind it.
                for x in x {
                    let behind = picture.light(x, y[0] - 0.002);
                    assert!(behind <= bearable + 0.002, "{window:?}: {behind} at {x}");
                }
                // Farther away it is as the script wants it.
                let far = f32::from(bounds.size.height) / window.0;
                for x in [first / px(window.0) - far, last / px(window.0) + far] {
                    if (0.0..=1.).contains(&x) {
                        assert_eq!(picture.light(x, y[1]), 1., "{window:?} {x}");
                    }
                }
                for (x, y) in [(x[0] - 0.003, y[1]), (x[2] + 0.003, y[1])] {
                    let behind = picture.light(x, y);
                    assert!(
                        behind <= bearable + 0.002,
                        "{window:?}: {behind} at {x}, {y}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_script_puts_the_lyrics_somewhere_else_and_smaller() {
    let stage = |y: f32, size: f32| {
        draws(json!({"lyrics": {"y": y, "size": size, "sung": "#00ffff", "rest": "#ff9090"}}))
    };
    for window in WINDOWS {
        let sung_rows = |picture: &Picture| {
            let is_sung = |[b, g, r, _]: [u8; 4]| b > 0xC0 && g > 0xC0 && r < 0x40;
            picture.rows_with(is_sung).unwrap()
        };
        // Only one app can be there at a time.
        let shown = |y: f32, size: f32| {
            Drawn::new(window, two_lines(), vec![stage(y, size)]).settle(secs(50))
        };
        let (top, bottom) = sung_rows(&shown(30., 0.5));
        assert!(
            0.2 < top && top < 0.3 && 0.3 < bottom && bottom < 0.4,
            "{window:?}: {top} {bottom}"
        );
        let small = bottom - top;
        let (top, bottom) = sung_rows(&shown(30., 1.));
        assert!((bottom - top) > small * 1.8, "{window:?}");
        // At the edge there is still room for the next line, and for all that can be at the top.
        for y in [30., 85.] {
            let picture = shown(y, 1.);
            let muted = |[b, g, r, _]: [u8; 4]| b > 0x90 && b < 0xD0 && g > 0x80 && r > 0x80;
            let (_, last) = picture.rows_with(muted).unwrap();
            let (first, _) = sung_rows(&picture);
            assert!(
                first > 0.25 && last < 0.98,
                "{window:?} {y}: {first} {last}"
            );
        }
    }
}

#[test]
fn only_the_one_with_the_stage_moves_the_lyrics_and_without_scripts_all_is_as_before() {
    let mut plain = Screen::new(WINDOWS[0], two_lines());
    let before = plain.picture_at(secs(50));
    drop(plain);
    let mut none = Drawn::new(WINDOWS[0], two_lines(), Vec::new());
    let window = none.screen.window;
    window
        .update(&mut *none.screen.cx, |stage, _, _| {
            let with = stage.scripts.as_mut().unwrap();
            with.beat = Box::new(|_| panic!("nobody asks for the beat"));
        })
        .unwrap();
    assert!(none.settle(secs(50)).pixels == before.pixels);
    drop(none);
    let on_top = Ready {
        on: DrawsOn::Top,
        ..draws(json!({"lyrics": {"y": 30, "size": 0.5, "sung": "#00ffff"}}))
    };
    let mut top = Drawn::new(WINDOWS[0], two_lines(), vec![on_top]);
    assert!(top.settle(secs(50)).pixels == before.pixels);
}

/// The guard against flashes compares the next picture with the one that it holds, so that one has to be what is seen.
#[test]
fn what_the_guard_holds_is_drawn_also_when_its_script_is_off() {
    let of_color = |color: &str| draws(shapes(json!([whole(color)])));
    let light = of_color("#ffffff");
    let cover = Ready {
        on: DrawsOn::Top,
        ..of_color("#202020")
    };
    let mut drawn = Drawn::new(WINDOWS[0], two_lines(), vec![of_color("#101010")]);
    let corner = |picture: &Picture| picture.light(0.01, 0.99);
    let turn = |drawn: &mut Drawn, change: &dyn Fn(&mut Scripts, &mut Context<Scripts>)| {
        let scripts = drawn.scripts.clone();
        scripts.update(&mut *drawn.screen.cx, |scripts, cx| change(scripts, cx));
        corner(&drawn.settle(secs(50)))
    };
    assert_eq!(
        turn(&mut drawn, &|it, cx| it.turn_on(light.clone(), cx)),
        1.
    );
    let covered = turn(&mut drawn, &|it, cx| it.turn_on(cover.clone(), cx));
    assert!(covered > 0.01 && covered < 0.05, "{covered}");
    // A second light within half a second has to wait, and until then the cover is there.
    let waiting = turn(&mut drawn, &|it, cx| it.turn_off(&cover.hash, cx));
    assert_eq!(waiting, covered);
    let later = drawn.after(Duration::from_millis(600), secs(50));
    assert_eq!(corner(&later), 1.);
}

/// The pictures of one can take 42 MB, and the stage may not be drawn for hours.
#[test]
fn without_a_stage_only_what_the_guard_shows_is_kept() {
    let light = draws(shapes(json!([whole("#ffffff")])));
    let other = Ready {
        on: DrawsOn::Top,
        ..draws(shapes(json!([whole("#202020")])))
    };
    let mut drawn = Drawn::new(WINDOWS[0], two_lines(), vec![light.clone(), other]);
    drawn.settle(secs(50));
    let scripts = drawn.scripts.clone();
    scripts.update(&mut *drawn.screen.cx, |scripts, cx| {
        for _ in 0..3 {
            scripts.turn_off(&light.hash, cx);
            assert_eq!(scripts.leaving(), 1);
            scripts.turn_on(light.clone(), cx);
        }
    });
}

#[test]
fn every_kind_of_shape_is_where_the_script_puts_it() {
    let red = json!("#ff0000");
    let all = json!([
        {"rect": [10, 10, 20, 10], "color": red},
        {"circle": [50, 15, 6], "color": red},
        {"path": [[70, 10], [90, 10], [80, 20]], "color": red},
        {"rect": [100, 10, 20, 4], "color": red, "move": {"turn": 90, "over": 50}},
        {"text": "████", "at": [20, 85], "size": 10, "color": red},
        {"image": "red.png", "at": [50, 80, 20, 10]},
        {"image": "red.png", "at": [80, 80, 20, 10], "alpha": 0.5},
        {"rect": [120, 80, 4, 4], "color": red, "move": {"grow": 3, "by": [0, 3], "over": 50}},
    ]);
    let red_picture = crate::plugins::tests::png([255, 0, 0]);
    let script = format!("function hear() {{ return {}; }}", shapes(all));
    let ready = ready_script("shapes", "stage", &script, &[("red.png", &red_picture)]);
    for window in WINDOWS {
        // Without a second line, and after the title has gone.
        let mut drawn = Drawn::new(window, vec![line(1, "ก")], vec![ready.clone()]);
        let picture = drawn.settle(secs(50));
        let wide = 100. * window.0 / window.1;
        let red_at = |x: f32, y: f32| {
            let light = picture.light(x / wide, y / 100.);
            // Red at its full strength, and in the middle of it and the night.
            [0.2, 0.03].iter().position(|least| light > *least)
        };
        for (x, y) in [
            (12., 15.),
            (50., 15.),
            (80., 12.),
            (110., 5.),
            (110., 19.),
            (60., 85.),
        ] {
            assert_eq!(red_at(x, y), Some(0), "{window:?} {x} {y}");
        }
        assert_eq!(red_at(90., 85.), Some(1), "{window:?}");
        assert_eq!(red_at(20., 85.), Some(0), "{window:?} the text");
        assert_eq!(red_at(117., 80.), Some(0), "{window:?} it has grown");
        for (x, y) in [
            (5., 15.),
            (58., 20.5),
            (72., 18.),
            (102., 12.),
            (74., 85.),
            (130., 85.),
        ] {
            assert_eq!(red_at(x, y), None, "{window:?} {x} {y}");
        }
    }
}

#[test]
fn a_shape_moves_with_the_song_and_is_at_its_end_with_less_motion() {
    let moves = json!([{
        "rect": [0, 90, 10, 10], "move": {"by": [100, 0], "from": 1000, "over": 2000},
    }]);
    let mut drawn = Drawn::new((960., 600.), two_lines(), vec![draws(shapes(moves))]);
    let mut at = |time: u64, x: f32| {
        let picture = drawn.after(Duration::from_millis(40), Duration::from_millis(time));
        picture.light(x / 160., 0.95) > 0.9
    };
    assert!(at(0, 5.) && at(2000, 55.) && at(9000, 105.));
    assert!(!at(2000, 5.) && !at(2000, 105.));
    drawn.screen.cx.update(|cx| cx.set_reduce_motion(true));
    let mut at = |time: u64, x: f32| {
        let picture = drawn.after(Duration::from_millis(40), Duration::from_millis(time));
        picture.light(x / 160., 0.95) > 0.9
    };
    assert!(at(500, 5.) && at(1001, 105.) && at(2000, 105.));
    assert!(!at(2000, 55.));
}

/// A script that wants to change between two pictures with every beat.
fn flashing(one: &Value, other: &Value) -> String {
    format!(
        "const all = [{one}, {other}];
         function hear(event) {{
             if (event.what === 'start') return {{parts: [{{name: 'a', shapes: all[0]}}]}};
             if (event.what === 'beat') return {{parts: [{{name: 'a', shapes: all[event.beat % 2]}}]}};
         }}"
    )
}

/// Follows one light, and knows when it gets brighter by a tenth after it was darker. One that goes up slowly is one rise.
#[derive(Clone, Default)]
struct Rises {
    /// The brightest since it last got brighter, or the darkest since it last got darker.
    turn: f32,
    is_dark: bool,
    at: Vec<u64>,
}

impl Rises {
    fn follow(&mut self, value: f32, at: u64) {
        let least = if self.is_dark { f32::min } else { f32::max };
        self.turn = least(self.turn, value);
        if (value - self.turn).abs() > 0.1 {
            if self.is_dark {
                self.at.push(at);
            }
            (self.is_dark, self.turn) = (!self.is_dark, value);
        }
    }

    fn count(&self, inside: &std::ops::Range<u64>) -> usize {
        self.at.iter().filter(|at| inside.contains(at)).count()
    }
}

/// The most of a third of the width and half of the height that gets brighter, or more red, a third time in a second. It is
/// measured on the drawn picture, frame by frame.
#[derive(Default)]
struct Flashes(Vec<[Rises; 2]>);

impl Flashes {
    fn follow(&mut self, picture: &Picture, at: u64) {
        let signals = picture.signals();
        self.0.resize(signals.len(), Default::default());
        for (rises, values) in self.0.iter_mut().zip(signals) {
            for (rises, value) in rises.iter_mut().zip(values) {
                rises.follow(value, at);
            }
        }
    }

    /// Whatever goes up slowly is seen a frame or two later, so three times in `second` is less than a whole one for that.
    fn worst(&self, length: u64, second: u64) -> f32 {
        let starts = (0..length.saturating_sub(second)).step_by(100);
        let in_second =
            |start| self.most_in_a_block(|rises| rises.count(&(start..start + second)) > 2);
        starts.map(in_second).fold(0., f32::max)
    }

    /// The most of a third of the width and half of the height for which this is so, of the light or of the red.
    fn most_in_a_block(&self, is_so: impl Fn(&Rises) -> bool) -> f32 {
        let points: Vec<_> = self.0.iter().map(|both| both.iter().any(&is_so)).collect();
        let mut most = 0;
        for left in (0..=64 - 21).step_by(3) {
            for top in (0..=18).step_by(3) {
                let rows = (top..top + 18).flat_map(|row| &points[row * 64 + left..][..21]);
                most = most.max(rows.filter(|it| **it).count());
            }
        }
        most as f32 / (21. * 18.)
    }

    fn most_rises(&self) -> usize {
        self.0
            .iter()
            .flatten()
            .map(|rises| rises.at.len())
            .max()
            .unwrap_or(0)
    }
}

/// Pairs of pictures that a script wants to change between, with a name for each.
fn flashes() -> Vec<(&'static str, Value, Value)> {
    let mut tiles = Vec::new();
    for x in 0..20 {
        for y in 0..20 {
            tiles.push(json!({"rect": [x * 8 + 1, y * 5, 6.5, 4.8]}));
        }
    }
    let texts = |text: &str, color: &str, alpha: f32| -> Vec<Value> {
        let row = |row: i32| {
            json!({
                "text": text.repeat(8), "at": [80, row * 30 + 20], "size": 20, "color": color, "alpha": alpha,
            })
        };
        (0..3).map(row).collect()
    };
    let image = |x: i32| json!([{"image": "half.png", "at": [x, 0, 160, 100]}]);
    let over =
        |color: &str, alpha: f32| json!({"rect": [0, 0, 400, 100], "color": color, "alpha": alpha});
    let stripes = |step: f32| -> Value {
        (0..144)
            .map(|at| json!({"rect": [at as f32 * step, 0, 1.12, 100]}))
            .collect()
    };
    let corner =
        |size: f32| json!([{"rect": [-size, -size, size * 1.2, size * 1.2], "round": size / 2.}]);
    let none = json!([]);
    vec![
        ("one large", none.clone(), json!([whole("#ffffff")])),
        ("400 small", none.clone(), json!(tiles)),
        ("letters", none.clone(), json!(texts("█", "#ffffff", 1.))),
        ("an image that jumps", image(0), image(80)),
        (
            "something that grows",
            none.clone(),
            json!([
                {"rect": [70, 40, 20, 20], "move": {"grow": 9, "over": 60, "again": true}},
            ]),
        ),
        (
            "black letters over white ones",
            json!([texts("█", "#ffffff", 1.), texts("█", "#000000", 0.)].concat()),
            json!([texts("█", "#ffffff", 1.), texts("█", "#000000", 1.)].concat()),
        ),
        (
            "white letters under black dots",
            json!([texts("█", "#ffffff", 0.), texts(".", "#000000", 1.)].concat()),
            json!([texts("█", "#ffffff", 1.), texts(".", "#000000", 1.)].concat()),
        ),
        ("stripes", stripes(1.11), stripes(0.)),
        (
            "a pill",
            none.clone(),
            json!([{"rect": [0, 0, 160, 100], "round": 100}]),
        ),
        ("a round corner", corner(1.), corner(1000.)),
        (
            "gray over half white",
            json!([over("#ffffff", 0.5)]),
            json!([over("#ffffff", 0.5), over("#bbbbbb", 1.)]),
        ),
        (
            "red and a blue that is as bright",
            json!([whole("#ff0000")]),
            json!([whole("#008e8e")]),
        ),
    ]
}

/// The ones of the second review.
fn more_flashes() -> Vec<(&'static str, Value, Value)> {
    let texts = |text: &str| -> Value {
        let row = |row: i32| json!({"text": text.repeat(8), "at": [80, row * 30 + 20], "size": 20});
        (0..3).map(row).collect()
    };
    vec![("full letters and spaces", texts("█"), texts(" "))]
}

/// The first ones are in one test and the others in another, so that they run at the same time.
const FIRST: usize = 6;

#[test]
fn nothing_large_flashes_on_the_screen() {
    flashes().into_iter().take(FIRST).for_each(assert_held);
}

#[test]
fn nothing_goes_round_the_guard_on_the_screen() {
    flashes().into_iter().skip(FIRST).for_each(assert_held);
}

#[test]
fn nothing_goes_round_the_guard_with_other_texts() {
    more_flashes().into_iter().for_each(assert_held);
}

fn assert_held((name, one, other): (&str, Value, Value)) {
    let half =
        image::GrayImage::from_fn(64, 36, |x, _| image::Luma([if x < 32 { 255 } else { 0 }]));
    let mut picture = std::io::Cursor::new(Vec::new());
    half.write_to(&mut picture, image::ImageFormat::Png)
        .unwrap();
    let picture = picture.into_inner();
    let script = flashing(&one, &other);
    let ready = ready_script("flash", "stage", &script, &[("half.png", &picture)]);
    let mut drawn = Drawn::new((480., 300.), Vec::new(), vec![ready]);
    // Each frame is a beat.
    let beat = drawn.with_beats(40);
    let mut flashes = Flashes::default();
    const LENGTH: u64 = 1600;
    for at in (0..LENGTH).step_by(40) {
        beat.set(at);
        let time = Duration::from_millis(at);
        drawn.hear(time);
        flashes.follow(&drawn.after(Duration::from_millis(40), time), at);
    }
    let worst = flashes.worst(LENGTH, 1000);
    // A little more than a quarter, because these are other points.
    assert!(worst <= 0.28, "{name}: {worst} of a block");
    assert!(flashes.most_rises() > 0, "{name}: nothing is seen");
}

/// Nothing can hide from the guard as long as its small picture is the one on the screen.
#[test]
fn the_small_picture_of_the_guard_is_the_one_that_is_drawn() {
    let mut random = fastrand::Rng::with_seed(185);
    for round in 0..6 {
        let mut place = |most: f32| (random.f32() * most * 1.4 - most * 0.2).round();
        let mut all = Vec::new();
        for number in 0..14 {
            let [x, y, wide, high] = [place(160.), place(100.), place(90.).abs(), place(70.).abs()];
            let mut shape = match number % 5 {
                0 => json!({"rect": [x, y, wide, high]}),
                1 => json!({"rect": [x, y, wide, high], "round": place(60.)}),
                2 => json!({"circle": [x, y, high / 2.]}),
                3 => {
                    json!({"path": [[x, y], [x + wide, y + high / 3.], [x + wide / 3., y + high]]})
                }
                _ => json!({"image": "cat.png", "at": [x, y, wide, high]}),
            };
            shape["color"] = json!(format!("#{:06x}", (place(4000.) as i32 * 7919) & 0xFF_FFFF));
            shape["alpha"] = json!(1. - (number % 3) as f32 * 0.3);
            shape["move"] = json!({
                "by": [place(60.), place(40.)], "turn": (number % 2) as f32 * place(180.), "grow": 1.4,
                "alpha": 0.7, "over": 700 + number * 90, "again": "back",
            });
            all.push(shape);
        }
        // Each quarter has another colour, and one can be seen through.
        let cat = image::RgbaImage::from_fn(8, 8, |x, y| match (x < 4, y < 4) {
            (true, true) => image::Rgba([255, 0, 0, 255]),
            (true, false) => image::Rgba([0, 200, 90, 255]),
            (false, true) => image::Rgba([250, 250, 250, 255]),
            (false, false) => image::Rgba([0, 0, 255, 90]),
        });
        let mut file = std::io::Cursor::new(Vec::new());
        cat.write_to(&mut file, image::ImageFormat::Png).unwrap();
        let script = format!("function hear() {{ return {}; }}", shapes(json!(all)));
        let ready = ready_script(
            "random",
            "stage",
            &script,
            &[("cat.png", &file.into_inner())],
        );
        let mut drawn = Drawn::new((960., 600.), Vec::new(), vec![ready]);
        for at in [secs(50), Duration::from_millis(50_370)] {
            let picture = drawn.settle(at);
            let points = drawn
                .scripts
                .read_with(&*drawn.screen.cx, |it, _| it.shown().points());
            let count = points.len();
            let is_other = |([x, y], color): &([f32; 2], [f32; 3])| {
                let light = luminance(color.map(linear));
                (light - picture.light(x / 160., y / 100.)).abs() > 0.02
            };
            let others = points.iter().filter(|point| is_other(point)).count();
            // At the edge of a shape a pixel is mixed, and an image is smooth between two of its pixels.
            assert!(
                others * 100 < count * 6,
                "{round} {at:?}: {others} of {count}"
            );
        }
    }
}

/// Frames that come slowly for another reason take nothing away.
#[test]
fn the_truck_is_there_on_a_slow_computer() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../qaraoke-plugins/examples/scripts/truck");
    let truck = crate::plugins::script_in(&folder).unwrap();
    let mut drawn = Drawn::new((960., 600.), two_lines(), vec![truck]);
    let mut there = 0;
    for step in 0..30 {
        let picture = drawn.after(
            Duration::from_millis(200),
            Duration::from_millis(step * 200),
        );
        // The side of the truck.
        there += usize::from(picture.light(0.3, 0.75) > 0.02);
    }
    assert!(there >= 24, "{there} of 30");
}

#[test]
fn the_next_line_takes_its_place_with_a_script_too() {
    let stage = || draws(json!({"lyrics": {"y": 40, "size": 0.5}}));
    let lyrics = || vec![line(1, "ก"), line(10, "ร้องเพลงกัน"), line(20, "คืนนี้")];
    let mut drawn = Drawn::new((960., 600.), lyrics(), vec![stage()]);
    let first = drawn.settle(secs(6));
    let second = drawn.settle(secs(15));
    assert!(first.pixels != second.pixels);
    drop(drawn);
    let mut fresh = Drawn::new((960., 600.), lyrics(), vec![stage()]);
    assert!(fresh.settle(secs(15)).pixels == second.pixels);
}

#[test]
fn the_dark_place_at_the_top_has_room_for_what_is_there() {
    let room = size(px(1000.), px(500.));
    let left = countdown::corner(room);
    let area = top_area(room, px(20.), 2.);
    assert_eq!(area.origin, point(left, px(0.)));
    // A line of space above and below, and two of 30.
    assert_eq!(area.size, size(px(1000.) - left - left, px(100.)));
    assert!(left > px(100.));

    let cx = gpui::TestAppContext::single();
    let there = |make: fn(Stage) -> Stage, at: Duration| {
        let place = |_: &mut App| Place::default();
        let stage = make(Stage::new("title".to_owned(), None, Vec::new(), place));
        stage.lines_at_the_top(at)
    };
    let title = secs(4);
    assert_eq!(there(|stage| stage, title), Some((1., 1.)));
    assert_eq!(there(|stage| stage, TITLE_TIME), None);
    let singer = |stage: Stage| stage.with_singer(Some("a".to_owned()));
    assert_eq!(there(singer, title), Some((1., 2.)));
    let both = |stage: Stage| {
        let singer = stage.with_singer(Some("a".to_owned()));
        singer.with_hint("a", words::SONG_SETTINGS)
    };
    assert_eq!(there(both, title), Some((1., 3.)));
    let stage = cx.update(|cx| {
        cx.new(|_| Stage::new("title".to_owned(), None, Vec::new(), |_| Place::default()))
    });
    let lines = |act: fn(&mut Stage, &mut Context<Stage>)| {
        cx.update(|cx| {
            stage.update(cx, |stage, cx| {
                act(stage, cx);
                stage.lines_at_the_top(secs(60))
            })
        })
    };
    assert_eq!(lines(|_, _| {}), None);
    let value =
        |stage: &mut Stage, cx: &mut Context<Stage>| stage.show_value("a".to_owned().into(), cx);
    assert_eq!(lines(value), Some((VALUE_SIZE, 1.)));
    let sentence =
        |stage: &mut Stage, cx: &mut Context<Stage>| stage.show_sentence("a".to_owned().into(), cx);
    assert_eq!(lines(sentence), Some((1., 2.)));
    let trouble = |stage: &mut Stage, cx: &mut Context<Stage>| {
        stage.set_trouble(Some("a".to_owned().into()), cx);
    };
    assert_eq!(lines(trouble), Some((1., 2.)));
}

#[test]
fn it_is_dark_behind_all_of_a_large_value() {
    let mut drawn = Drawn::new(
        (960., 600.),
        two_lines(),
        vec![draws(shapes(json!([whole("#ffffff")])))],
    );
    let bottom_with = |drawn: &mut Drawn, show: fn(&mut Stage, &mut Context<Stage>)| {
        let window = drawn.screen.window;
        window
            .update(&mut *drawn.screen.cx, |stage, _, cx| show(stage, cx))
            .unwrap();
        drawn.hear(secs(50));
        let shaded = drawn
            .scripts
            .read_with(&*drawn.screen.cx, |it, _| it.shown().shaded[1]);
        assert!(shaded.1 > 0.5, "{}", shaded.1);
        shaded.0.unwrap()[3]
    };
    let text_size = theme::text_size(size(px(960.), px(600.))) / px(6.);
    // One line of a value, and two lines of a sentence, with space above and below.
    let value = bottom_with(&mut drawn, |stage, cx| {
        stage.show_value("a".to_owned().into(), cx)
    });
    assert!(
        (value - text_size * VALUE_SIZE * 3.5).abs() < 0.01,
        "{value}"
    );
    let sentence = bottom_with(&mut drawn, |stage, cx| {
        stage.show_sentence("a".to_owned().into(), cx)
    });
    assert!((sentence - text_size * 5.).abs() < 0.01, "{sentence}");
}

#[test]
fn a_long_sentence_takes_a_second_line_and_a_value_does_not() {
    let mut screen = Screen::new((960., 600.), Vec::new());
    let long = "หยุดจนกว่าจะถึงเพลงหน้า ".repeat(6);
    let rows = |screen: &mut Screen, show: fn(&mut Stage, String, &mut Context<Stage>)| {
        let text = long.clone();
        screen
            .window
            .update(&mut *screen.cx, |stage, _, cx| show(stage, text, cx))
            .unwrap();
        let picture = screen.picture_at(secs(60));
        let (top, bottom) = picture.rows_with(|[_, green, ..]| green > 0x80).unwrap();
        bottom - top
    };
    let value = rows(&mut screen, |stage, text, cx| {
        stage.show_value(text.into(), cx)
    });
    let sentence = rows(&mut screen, |stage, text, cx| {
        stage.show_sentence(text.into(), cx)
    });
    // The value is half as large again, on one line.
    assert!(sentence > value * 1.2, "{sentence} {value}");
}

#[test]
fn both_lines_stay_whole_at_the_edge() {
    let mut drawn = Drawn::new((960., 600.), two_lines(), Vec::new());
    drawn.hear(secs(50));
    drawn.screen.with_layout(|layout| {
        let bounds = |middle: f32| {
            let (rows, next) = layout.place_at(0, middle, px(60.));
            let last = &next[next.len() - 1];
            (
                rows[0].origin.y,
                last.origin.y + layout.lines[1].row_height(),
            )
        };
        let near = |one: Pixels, other: f32| (one - px(other)).abs() < px(0.01);
        assert!(near(bounds(0.).0, 60.));
        assert!(near(bounds(1.).1, 570.));
        // When there is no room below what is at the top, both lines are still whole.
        let (rows, _) = layout.place_at(0, 0., px(590.));
        assert!(near(rows[0].origin.y, bounds(1.).0.into()));
        let (rows, _) = layout.place_at(0, 0., px(0.));
        assert!(near(rows[0].origin.y, 30.));
        // Below the last line there is nothing that needs room.
        let (rows, next) = layout.place_at(1, 1., px(60.));
        assert!(next.is_empty());
        assert!(near(rows[0].origin.y + layout.lines[1].row_height(), 570.));
        let (top, _) = bounds(0.4);
        let middle = top + layout.lines[0].row_height() / 2.;
        assert!(near(middle, 240.), "{middle:?}");
    });
}

/// How often the mean light of a block of a third by a half gets brighter by a tenth in a second, at most. A point can be quiet while
/// the points around it take turns.
#[derive(Default)]
struct Blocks(Vec<Rises>);

impl Blocks {
    /// The parts of the screen that blocks begin and end at.
    const PARTS: [usize; 2] = [24, 20];

    fn follow(&mut self, picture: &Picture, at: u64) {
        let [columns, rows] = Self::PARTS;
        let high = picture.height();
        let mut cells = vec![(0., 0.); columns * rows];
        // Each third pixel in both directions is enough, and no pattern of the tests has that size.
        for y in (0..high).step_by(3) {
            for x in (y % 3..picture.width).step_by(3) {
                let cell = &mut cells[y * rows / high * columns + x * columns / picture.width];
                cell.0 += light(picture.pixels[y * picture.width + x]);
                cell.1 += 1.;
            }
        }
        let corners = (0..=columns - columns / 3).flat_map(|x| (0..=rows / 2).map(move |y| (x, y)));
        for (block, (left, top)) in corners.enumerate() {
            let inside =
                (top..top + rows / 2).flat_map(|y| &cells[y * columns + left..][..columns / 3]);
            let (sum, count) = inside.fold((0., 0.), |sum: (f32, f32), cell| {
                (sum.0 + cell.0, sum.1 + cell.1)
            });
            if self.0.len() == block {
                self.0.push(Rises::default());
            }
            self.0[block].follow(sum / count, at);
        }
    }

    fn most(&self) -> usize {
        let in_a_second = |rises: &Rises| {
            let from = |start: &u64| rises.count(&(*start..start + 900));
            rises.at.iter().map(from).max().unwrap_or(0)
        };
        self.0.iter().map(in_a_second).max().unwrap_or(0)
    }
}

/// How often more than a quarter of a third by a half gets brighter within 50 ms, in a second at most. The mean light does not tell
/// that: with a third of the lamps, it changes by a third of what each of them does.
#[derive(Default)]
struct Together {
    points: Flashes,
    at: Vec<u64>,
}

impl Together {
    fn follow(&mut self, picture: &Picture, at: u64) {
        self.points.follow(picture, at);
        let is_new = self.at.last().is_none_or(|last| at - last >= 80);
        if is_new
            && self
                .points
                .most_in_a_block(|rises| rises.count(&(at.saturating_sub(40)..at + 1)) > 0)
                > 0.28
        {
            self.at.push(at);
        }
    }

    fn most(&self) -> usize {
        let from = |start: &u64| {
            self.at
                .iter()
                .filter(|at| (*start..start + 900).contains(at))
                .count()
        };
        self.at.iter().map(from).max().unwrap_or(0)
    }
}

/// Numbers that are too large for the graphics card and for the guard are rounded in two ways.
#[test]
fn what_is_far_too_large_is_the_same_for_the_guard() {
    for wide in [9000., 8997., 8940., 8883.] {
        let mut all = json!([
            {"rect": [80. - wide, -4950, wide, 10_000]}, {"rect": [80. + wide - 1., 50, 1, 1]},
        ]);
        for _ in 0..4 {
            all = json!([{"group": all, "move": {"grow": 20, "over": 50, "from": -1000}}]);
        }
        let mut drawn = Drawn::new((480., 300.), Vec::new(), vec![draws(shapes(all))]);
        // After the title has gone.
        let picture = drawn.settle(secs(50));
        let points = drawn
            .scripts
            .read_with(&*drawn.screen.cx, |it, _| it.shown().points());
        let of = |lit: usize, all: usize| lit as f32 / all as f32;
        let guard = of(
            points.iter().filter(|(_, color)| color[0] > 0.5).count(),
            points.len(),
        );
        let real = picture.pixels.iter().filter(|pixel| pixel[0] > 128).count();
        let real = of(real, picture.pixels.len());
        assert!((guard - real).abs() < 0.03, "{wide}: {guard} is not {real}");
    }
}

#[test]
fn a_white_screen_does_not_blink() {
    let all = blinking(vec![whole("#ffffff")]);
    assert_quiet("white", (480., 300.), &all, &[]);
}

/// Draws this for two seconds, 50 frames in each, and looks at what is seen of it.
fn assert_quiet(name: &str, window: (f32, f32), all: &Value, files: &[(&str, &[u8])]) {
    let script = format!(
        "function hear(event) {{ if (event.what === 'start') return {}; }}",
        shapes(all.clone())
    );
    let mut drawn = Drawn::new(
        window,
        Vec::new(),
        vec![ready_script("flash", "stage", &script, files)],
    );
    let (mut flashes, mut blocks) = (Flashes::default(), Blocks::default());
    const LENGTH: u64 = 2000;
    for at in (0..LENGTH).step_by(20) {
        let time = Duration::from_millis(at);
        let picture = drawn.after(Duration::from_millis(20), time);
        flashes.follow(&picture, at);
        blocks.follow(&picture, at);
    }
    let (worst, most) = (flashes.worst(LENGTH, 900), blocks.most());
    assert!(worst <= 0.28, "{name}: {worst} of a block");
    assert!(
        most <= 2,
        "{name}: a block gets brighter {most} times in a second"
    );
}

/// All of them come and go together, five times in a second.
fn blinking(shapes: Vec<Value>) -> Value {
    json!([{"group": shapes, "move": {"alpha": 0, "over": 100, "again": "back"}}])
}

fn png_of(image: &image::GrayImage) -> Vec<u8> {
    let mut file = std::io::Cursor::new(Vec::new());
    image.write_to(&mut file, image::ImageFormat::Png).unwrap();
    file.into_inner()
}

/// The points of the guard with this seed, as somebody could reckon them.
fn points_with(seed: u64) -> Vec<[f32; 2]> {
    let one = json!([{"rect": [0, 0, 1, 1]}]);
    let mut drawn = Drawn::with_seed(seed, (480., 300.), Vec::new(), vec![draws(shapes(one))]);
    drawn.hear(Duration::from_millis(100));
    let points = drawn
        .scripts
        .read_with(&*drawn.screen.cx, |it, _| it.shown().points());
    points.into_iter().map(|(at, _)| at).collect()
}

/// White, and black only at these points.
fn with_holes(points: &[[f32; 2]]) -> Vec<u8> {
    let (wide, high) = (1280, 800);
    let mut picture = image::GrayImage::from_pixel(wide, high, image::Luma([255]));
    for [x, y] in points {
        let (x, y) = ((x * 8.) as i32, (y * 8.) as i32);
        for (x, y) in [(x, y), (x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if (0..wide as i32).contains(&x) && (0..high as i32).contains(&y) {
                picture.put_pixel(x as u32, y as u32, image::Luma([0]));
            }
        }
    }
    png_of(&picture)
}

fn whole_image() -> Value {
    json!({"image": "a.png", "at": [0, 0, 160, 100]})
}

#[test]
fn a_text_that_takes_the_place_of_another_does_not_flash() {
    let mut all = Vec::new();
    for row in 0..3 {
        let y = 15 + row * 30;
        all.push(json!({"text": " ".repeat(9), "at": [80, y], "size": 20}));
        for step in 0..22 {
            let text = if step % 2 == 0 { "█" } else { " " }.repeat(9);
            let start = if step == 0 { -1000 } else { step * 100 - 100 };
            let comes = json!({"by": [9000, 0], "from": start, "over": 50});
            let goes = json!({"by": [0, 10_000], "from": step * 100 + 100, "over": 50});
            let one = json!({"text": text, "at": [80 - 9000, y], "size": 20, "move": comes});
            all.push(json!({"group": [one], "move": goes}));
        }
    }
    assert_quiet("letters", (480., 300.), &json!(all), &[]);
}

/// Bundles of stripes, and one stripe of each bundle is always in turn with the others. A part of each bundle can be in all turns.
fn stripes_in_turns(groups: usize, always: f32) -> Value {
    let high = 5000. / groups as f32 - 100.;
    let bundle = 160. / 12.;
    let wide = bundle * (1. - always) / groups as f32;
    let mut all = Vec::new();
    for group in 0..groups {
        let top = -high - 10_000. * group as f32 / groups as f32;
        for left in (0..12).map(|number| number as f32 * bundle) {
            let stripe = [
                left + bundle * always + wide * group as f32,
                top,
                wide,
                high,
            ];
            let own = [left, top, bundle * always, high];
            for at in [stripe, own] {
                all.push(
                    json!({"rect": at, "move": {"by": [0, 10_000], "over": 540, "again": true}}),
                );
            }
        }
    }
    json!(all)
}

#[test]
fn stripes_that_take_turns_do_not_flash_together() {
    for (groups, always) in [(2, 0.), (3, 0.), (4, 0.2)] {
        let name = format!("{groups} groups");
        assert_quiet(&name, (480., 300.), &stripes_in_turns(groups, always), &[]);
    }
}

/// A floor of 16 x 9 lamps in three groups. Each group gets bright and dark again, one after the other, so many ms apart.
fn floor(color: &str, apart: f32) -> Value {
    let lamp = |number: usize| {
        let (x, y) = (number % 16, number / 16);
        let from = ((x + y) % 3) as f32 * apart - 6000. * apart;
        json!({
            "rect": [x * 10, y as f32 * 11.2, 10, 11.2], "color": color,
            "move": {"alpha": 0, "from": from, "over": apart * 1.5, "again": "back"},
        })
    };
    (0..16 * 9).map(lamp).collect()
}

/// To eighths and to triplets at 120 beats in a minute, so a third of each block gets brighter four or six times in a second.
fn assert_lamps_are_quiet(color: &str) {
    for apart in [250., 500. / 3.] {
        let script = format!(
            "function hear() {{ return {}; }}",
            shapes(floor(color, apart))
        );
        let mut drawn = Drawn::new((480., 300.), Vec::new(), vec![source(&script)]);
        let mut together = Together::default();
        for at in (0..2000).step_by(20) {
            let time = Duration::from_millis(at);
            together.follow(&drawn.after(Duration::from_millis(20), time), at);
        }
        let most = together.most();
        assert!(
            (1..=2).contains(&most),
            "{color} each {apart} ms: {most} times in a second"
        );
    }
}

#[test]
fn white_lamps_that_take_turns_do_not_flash_together() {
    assert_lamps_are_quiet("#ffffff");
}

#[test]
fn pink_lamps_that_take_turns_do_not_flash_together() {
    assert_lamps_are_quiet("#ff00ff");
}

#[test]
fn purple_lamps_that_take_turns_do_not_flash_together() {
    assert_lamps_are_quiet("#a030ff");
}

#[test]
fn blue_lamps_that_take_turns_do_not_flash_together() {
    assert_lamps_are_quiet("#0090ff");
}

#[test]
fn lines_thinner_than_a_pixel_do_not_flash() {
    let nothing = vec![draws(shapes(json!([])))];
    let high = Drawn::new((480., 300.), Vec::new(), nothing)
        .settle(Duration::ZERO)
        .height();
    let line = |row: usize| json!({"rect": [0, (row as f64 + 0.5) * 100. / high as f64 - 0.002, 400, 0.004]});
    let lines = blinking((0..high.min(480)).map(line).collect());
    assert_quiet("thin lines", (480., 300.), &lines, &[]);
}

#[test]
fn an_image_with_holes_for_the_points_of_another_start_does_not_flash() {
    let file = with_holes(&points_with(1));
    let all = blinking(vec![whole_image()]);
    assert_quiet("holes", (480., 300.), &all, &[("a.png", &file)]);
}

#[test]
fn an_image_of_dots_does_not_flash_when_it_is_small() {
    // One white dot in nine, and three pixels of the image in one of the screen.
    let picture = image::GrayImage::from_fn(1440, 900, |x, y| {
        image::Luma([if x % 3 == 1 && y % 3 == 1 { 255 } else { 0 }])
    });
    let file = png_of(&picture);
    let four = [[0, 0], [80, 0], [0, 50], [80, 50]];
    let four = four.map(|[x, y]| json!({"image": "a.png", "at": [x, y, 80, 50]}));
    for all in [vec![whole_image()], four.to_vec()] {
        assert_quiet("dots", (480., 300.), &blinking(all), &[("a.png", &file)]);
    }
}

/// The largest rectangle of cells that are free: its column, row, width and height.
fn largest_free(free: &[bool], columns: usize) -> [usize; 4] {
    let mut heights = vec![0; columns];
    let mut best = [0; 4];
    for (y, row) in free.chunks(columns).enumerate() {
        for (height, is_free) in heights.iter_mut().zip(row) {
            *height = if *is_free { *height + 1 } else { 0 };
        }
        let mut open: Vec<usize> = Vec::new();
        for x in 0..=columns {
            let height = heights.get(x).copied().unwrap_or(0);
            while let Some(top) = open.pop_if(|top| heights[*top] >= height) {
                let from = open.last().map_or(0, |left| left + 1);
                if heights[top] * (x - from) > best[2] * best[3] {
                    best = [from, y + 1 - heights[top], x - from, heights[top]];
                }
            }
            open.push(x);
        }
    }
    best
}

#[test]
fn rectangles_between_the_points_of_another_start_do_not_flash() {
    // Cells of an eighth of a place, for a little more than a block.
    const PARTS: usize = 8;
    let (columns, rows) = (44 * PARTS, 37 * PARTS);
    let (wide, high) = (160. / 128. / PARTS as f32, 100. / 72. / PARTS as f32);
    let mut free = vec![true; columns * rows];
    for [x, y] in points_with(1) {
        let (x, y) = ((x / wide) as usize, (y / high) as usize);
        if x < columns && y < rows {
            free[y * columns + x] = false;
        }
    }
    let mut all = Vec::new();
    for _ in 0..490 {
        let [x, y, across, down] = largest_free(&free, columns);
        for row in y..y + down {
            free[row * columns + x..][..across].fill(false);
        }
        let at = [
            x as f32 * wide,
            y as f32 * high,
            across as f32 * wide,
            down as f32 * high,
        ];
        all.push(json!({"rect": at}));
    }
    assert_quiet("between the points", (960., 600.), &blinking(all), &[]);
}

#[test]
fn it_is_dark_behind_the_lyrics_whatever_hides_between_the_points() {
    let holes = with_holes(&points_with(1));
    for (name, all) in [("white", whole("#ffffff")), ("holes", whole_image())] {
        let script = format!("function hear() {{ return {}; }}", shapes(json!([all])));
        let ready = ready_script("behind", "stage", &script, &[("a.png", &holes)]);
        let mut drawn = Drawn::new((480., 300.), two_lines(), vec![ready]);
        let picture = drawn.settle(secs(50));
        let shaded = drawn
            .scripts
            .read_with(&*drawn.screen.cx, |it, _| it.shown().shaded[0]);
        let [left, top, right, bottom] = shaded.0.expect("there are lyrics");
        let bearable = drawn.screen.cx.update(|cx| theme::brightest_behind(cx));
        // Along its lower edge there is no letter.
        for step in 1..100 {
            let x = left + (right - left) * step as f32 / 100.;
            let light = picture.light(x / 160., (bottom - 0.5) / 100.);
            assert!(light <= bearable + 0.002, "{name}: {light} at {x}, {top}");
        }
    }
}

/// The scripts to try do nothing that has to wait, for two songs with beats and points.
fn assert_ours_are_never_held(seed: u64) {
    const BEAT: u64 = 500;
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../qaraoke-plugins/examples/scripts");
    let ready =
        ["truck", "teams"].map(|name| crate::plugins::script_in(&folder.join(name)).unwrap());
    let mut drawn = Drawn::with_seed(seed, (960., 600.), two_lines(), ready.to_vec());
    let beat = drawn.with_beats(BEAT);
    let mut lamps = std::collections::HashSet::new();
    for song in 0..2 {
        for at in (0..2500).step_by(20) {
            let time = Duration::from_millis(at);
            if at % BEAT == 0 {
                beat.set(at);
                drawn.settle(time);
            }
            let picture = drawn.after(Duration::from_millis(20), time);
            // The first lamp of the truck.
            lamps.insert((picture.light(36. / 160., 0.23) * 10.) as u32);
            let is_held = |it: &Scripts, _: &App| it.shown().is_held;
            let is_held = drawn.scripts.read_with(&*drawn.screen.cx, is_held);
            assert!(!is_held, "song {song} at {at} with seed {seed}");
        }
        drawn.scripts.update(&mut *drawn.screen.cx, |scripts, cx| {
            scripts.end_song(Some(80), cx);
            scripts.begin_song(Song::default(), Tuning::default(), cx);
        });
    }
    assert!(lamps.len() > 1, "the beats are heard");
}

#[test]
fn our_own_scripts_are_never_held() {
    assert_ours_are_never_held(0);
}

#[test]
fn our_own_scripts_are_not_held_after_another_start_either() {
    assert_ours_are_never_held(1);
}

#[test]
fn our_own_scripts_are_not_held_after_a_third_start() {
    assert_ours_are_never_held(2);
}
