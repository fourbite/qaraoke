//! What scripts draw around the lyrics, read from the drawn picture.

use std::sync::Arc;

use qaraoke_plugins::{DrawsOn, Line, linear, luminance, script::Source};
use serde_json::{Value, json};

use super::*;
use crate::{plugins::tests::ready_script, scripts::Ready, theme::Theme};

struct Drawn {
    screen: Screen,
    scripts: Entity<Scripts>,
}

fn source(script: &str) -> Ready {
    Ready {
        hash: String::new(),
        id: script.to_owned(),
        name: Line {
            thai: "ทดสอบ".to_owned(),
            english: "Test".to_owned(),
        },
        on: DrawsOn::Stage,
        source: Source {
            text: script.to_owned(),
            images: Vec::new(),
        },
        images: Vec::new(),
        light: Arc::new([]),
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
        let mut screen = Screen::new(window, lyrics);
        // No answer is late on a busy computer.
        let clock = qaraoke_plugins::script::Clock {
            worked: Arc::new(|| Duration::ZERO),
            ..Default::default()
        };
        screen.cx.executor().allow_parking();
        let scripts = screen.cx.new(|cx| Scripts::new(clock, cx));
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
            scripts.begin_song("เพลง".to_owned(), None, cx);
        });
        let mut drawn = Self { screen, scripts };
        drawn.settle(Duration::ZERO);
        drawn
    }

    /// Lets the scripts hear all of it, and shows what they answer.
    fn settle(&mut self, at: Duration) -> Picture {
        let begin = std::time::Instant::now();
        loop {
            let picture = self.screen.picture_at(at);
            if self
                .scripts
                .read_with(&*self.screen.cx, |it, _| it.are_idle())
            {
                self.screen.cx.run_until_parked();
                drop(picture);
                return self.screen.picture_at(at);
            }
            assert!(begin.elapsed() < secs(60), "a script does not answer");
            std::thread::sleep(Duration::from_millis(2));
        }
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

    /// The mean light of each place in a grid of 16 x 9.
    fn places(&self) -> Vec<f32> {
        let mut sums = vec![(0., 0.); 16 * 9];
        for (index, pixel) in self.pixels.iter().enumerate().step_by(3) {
            let (x, y) = (index % self.width, index / self.width);
            let place = y * 9 / self.height() * 16 + x * 16 / self.width;
            sums[place].0 += light(*pixel);
            sums[place].1 += 1.;
        }
        sums.into_iter().map(|(sum, count)| sum / count).collect()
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
        // At the edge there is still room for the next line.
        for y in [15., 85.] {
            let picture = shown(y, 1.);
            let muted = |[b, g, r, _]: [u8; 4]| b > 0x90 && b < 0xD0 && g > 0x80 && r > 0x80;
            let (_, last) = picture.rows_with(muted).unwrap();
            let (first, _) = sung_rows(&picture);
            assert!(
                first > 0.02 && last < 0.98,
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
    assert!(none.settle(secs(50)).pixels == before.pixels);
    drop(none);
    let on_top = Ready {
        on: DrawsOn::Top,
        ..draws(json!({"lyrics": {"y": 30, "size": 0.5, "sung": "#00ffff"}}))
    };
    let mut top = Drawn::new(WINDOWS[0], two_lines(), vec![on_top]);
    assert!(top.settle(secs(50)).pixels == before.pixels);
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
        let picture = drawn.after(secs(1), Duration::from_millis(time));
        picture.light(x / 160., 0.95) > 0.9
    };
    assert!(at(0, 5.) && at(2000, 55.) && at(9000, 105.));
    assert!(!at(2000, 5.) && !at(2000, 105.));
    drawn.screen.cx.update(|cx| cx.set_reduce_motion(true));
    let mut at = |time: u64, x: f32| {
        let picture = drawn.after(secs(1), Duration::from_millis(time));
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

/// The most that a quarter of the places gets brighter in one second of ten, measured on the drawn picture.
#[test]
fn nothing_large_flashes_on_the_screen() {
    let mut tiles = Vec::new();
    for x in 0..20 {
        for y in 0..20 {
            // Between the middles of the places that the guard looks at.
            tiles.push(json!({"rect": [x * 8 + 1, y * 5, 6.5, 4.8]}));
        }
    }
    let rows: Vec<_> = (0..8)
        .map(|row| json!({"text": "█".repeat(20), "at": [80, row * 12 + 6], "size": 12}))
        .collect();
    let half =
        image::GrayImage::from_fn(64, 36, |x, _| image::Luma([if x < 32 { 255 } else { 0 }]));
    let mut picture = std::io::Cursor::new(Vec::new());
    half.write_to(&mut picture, image::ImageFormat::Png)
        .unwrap();
    let picture = picture.into_inner();
    let image = |x: i32| json!([{"image": "half.png", "at": [x, 0, 160, 100]}]);
    let none = json!([]);
    for (name, one, other) in [
        ("one large", &none, json!([whole("#ffffff")])),
        ("400 small", &none, json!(tiles)),
        ("letters", &none, json!(rows)),
        ("an image that jumps", &image(0), image(80)),
        (
            "something that grows",
            &none,
            json!([
                {"rect": [70, 40, 20, 20], "move": {"grow": 9, "over": 60, "again": true}},
            ]),
        ),
    ] {
        let script = flashing(one, &other);
        let ready = ready_script("flash", "stage", &script, &[("half.png", &picture)]);
        let mut drawn = Drawn::new((480., 300.), Vec::new(), vec![ready]);
        // Each frame is a beat.
        let beat = Rc::new(Cell::new(0));
        let of_song = beat.clone();
        let window = drawn.screen.window;
        window
            .update(&mut *drawn.screen.cx, |stage, _, _| {
                let with = stage.scripts.as_mut().unwrap();
                with.beat = Box::new(move |_| {
                    let start = Duration::from_millis(of_song.get());
                    Some(Beat {
                        start,
                        end: start + Duration::from_millis(40),
                        beat: (of_song.get() / 40 % 4) as u32,
                        bar: 0,
                    })
                });
            })
            .unwrap();
        let mut rises: Vec<Vec<u64>> = vec![Vec::new(); 16 * 9];
        let mut turns: Vec<f32> = vec![1.; 16 * 9];
        for at in (0..4000).step_by(40) {
            beat.set(at);
            let time = Duration::from_millis(at);
            drawn.settle(time);
            let picture = drawn.after(Duration::from_millis(40), time);
            for ((light, turn), rises) in picture.places().iter().zip(&mut turns).zip(&mut rises) {
                // Brighter by a tenth than it was at its darkest since the last time.
                if *light > *turn + 0.1 {
                    rises.push(at);
                    *turn = 1.;
                } else {
                    *turn = turn.min(*light);
                }
            }
        }
        for second in (0..3000).step_by(100) {
            let flashes = rises.iter().filter(|rises| {
                let inside = rises
                    .iter()
                    .filter(|at| (second..second + 1000).contains(*at));
                inside.count() > 2
            });
            let count = flashes.count();
            assert!(
                count <= 16 * 9 / 4 + 4,
                "{name}: {count} places after {second} ms"
            );
        }
        assert!(
            rises.iter().any(|rises| rises.len() > 1),
            "{name}: nothing is seen"
        );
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
    drawn.settle(secs(50));
    drawn.screen.with_layout(|layout| {
        let bounds = |middle: f32| {
            let (rows, next) = layout.place_at(0, middle);
            let last = &next[next.len() - 1];
            (
                rows[0].origin.y,
                last.origin.y + layout.lines[1].row_height(),
            )
        };
        let near = |one: Pixels, other: f32| (one - px(other)).abs() < px(0.01);
        assert!(near(bounds(0.).0, 30.));
        assert!(near(bounds(1.).1, 570.));
        let (top, _) = bounds(0.4);
        let middle = top + layout.lines[0].row_height() / 2.;
        assert!(near(middle, 240.), "{middle:?}");
    });
}
