//! Every script here runs in both ways.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use gpui::Rgba;
use serde_json::json;

use super::{
    engine::{ANSWER, Failure},
    flash::{Guard, Layer, light},
    picture::{Form, MOST_SHAPES, Picture},
    script::MISSES,
    *,
};

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Goes on by this much with each look of a script, and stands still for everybody else.
fn fake_clock(step: Duration) -> Clock {
    let start = Instant::now();
    let looks = AtomicU64::new(0);
    Arc::new(move || {
        let is_script = thread::current()
            .name()
            .is_some_and(|name| name.starts_with("script "));
        let looks = looks.fetch_add(is_script.into(), Ordering::Relaxed);
        start + step * looks as u32
    })
}

/// So slow that nothing here is late by accident.
fn patient() -> Clock {
    fake_clock(Duration::from_nanos(1))
}

fn start(way: Way, script: &str, clock: Clock) -> Script {
    let package = Package {
        name: "test".to_owned(),
        script: script.to_owned(),
        images: Vec::new(),
    };
    Script::start(way, package, clock)
}

/// Waits in real time, and fails when nothing happens for a very long one.
fn wait(what: &str, is_done: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_done() {
        assert!(start.elapsed() < ms(60_000), "{what}");
        thread::sleep(ms(1));
    }
}

/// What the script says about itself, as the text of a shape.
fn say(way: Way, expression: &str) -> String {
    let script = format!(
        "let said; try {{ said = String({expression}); }} catch (error) {{ said = 'threw ' + error; }}
         function hear() {{ return {{shapes: [{{text: said, at: [0, 0]}}]}}; }}"
    );
    let script = start(way, &script, patient());
    script.tell(json!({"what": "start"}));
    wait(expression, || script.is_idle());
    assert_eq!(script.end(), None, "{expression}");
    let picture = script.picture().expect("it answered");
    match picture.at(Duration::ZERO)[..] {
        [
            Drawn {
                form: Form::Text { text, .. },
                ..
            },
        ] => text.clone(),
        _ => panic!("one text"),
    }
}
use super::picture::Drawn;

#[test]
fn a_script_has_the_language_and_nothing_of_the_computer() {
    for way in Way::ALL {
        assert_eq!(say(way, "[3, 1, 2].sort().map((x) => x * 2)"), "2,4,6");
        assert_eq!(
            say(way, "/น้ำ/.test('มีน้ำใส') && new Map([[1, 2]]).get(1)"),
            "2"
        );
        // Files, the network, other programs, the clock, and ways to wait.
        for name in [
            "require",
            "process",
            "std",
            "os",
            "fetch",
            "XMLHttpRequest",
            "WebSocket",
            "Date",
            "performance",
            "setTimeout",
            "setInterval",
            "console",
            "print",
            "navigator",
            "Worker",
            "WeakRef",
            "Deno",
            "Bun",
            "load",
            "scriptArgs",
        ] {
            assert_eq!(
                say(way, &format!("typeof {name}")),
                "undefined",
                "{way:?} {name}"
            );
            assert_eq!(say(way, &format!("'{name}' in globalThis")), "false");
        }
        assert_eq!(
            say(way, "typeof Function('return this')().Date"),
            "undefined"
        );
        // Exactly these are there. A later engine that brings more has to be looked at.
        let names = say(way, "Object.getOwnPropertyNames(globalThis).sort().length");
        assert_eq!(
            names,
            say(
                Way::Box,
                "Object.getOwnPropertyNames(globalThis).sort().length"
            )
        );
    }
}

#[test]
fn no_module_is_found_and_no_file_is_opened() {
    for way in Way::ALL {
        for name in [
            "std",
            "os",
            "qjs:std",
            "/etc/passwd",
            "./script.js",
            "https://example.com",
        ] {
            let script = format!(
                "let said = 'waits';
                 import('{name}').then(() => {{ said = 'loaded'; }}, () => {{ said = 'refused'; }});
                 function hear() {{ return {{shapes: [{{text: said, at: [0, 0]}}]}}; }}"
            );
            let script = start(way, &script, patient());
            (0..3).for_each(|_| script.tell(json!({})));
            wait(name, || script.is_idle());
            if let Some(picture) = script.picture() {
                let shapes = picture.at(Duration::ZERO);
                assert!(
                    matches!(shapes[0].form, Form::Text { text, .. } if text != "loaded"),
                    "{way:?} {name}"
                );
            }
        }
        // The usual way to write it does not even run.
        let script = start(
            way,
            "import * as std from 'std'; function hear() {}",
            patient(),
        );
        wait("import", || script.end().is_some());
    }
}

#[test]
fn chance_is_the_same_each_time_so_it_says_nothing_about_the_clock() {
    let chance = say(Way::Box, "[Math.random(), Math.random()]");
    for way in Way::ALL {
        assert_eq!(say(way, "[Math.random(), Math.random()]"), chance);
    }
}

#[test]
fn the_box_asks_for_nothing() {
    assert_eq!(in_box::module().imports().len(), 0);
}

#[test]
fn a_script_that_misbehaves_is_stopped_with_a_reason() {
    for way in Way::ALL {
        for (name, source, reason) in bad::BAD {
            // The app cannot get its thread back from this one, so it does not try it here.
            if way == Way::App && reason == "Stuck" {
                continue;
            }
            // Those that take too long are late by a clock that runs quickly, and the others are never late.
            let clock = match reason {
                // The engine asks whether it should end only after 10,000 rounds of a loop.
                "Late" => fake_clock(Duration::from_micros(100)),
                "Stuck" => fake_clock(ms(1)),
                _ => patient(),
            };
            let script = start(way, source, clock);
            let lyrics = party::lyrics(ms(4000));
            let mut screen = None;
            wait(name, || {
                script.tell(json!({"what": "beat"}));
                script.end().is_some()
            });
            let end = script.end().expect("it was stopped");
            assert!(
                format!("{end:?}").contains(reason),
                "{way:?} {name}: {end:?}"
            );
            assert!(script.picture().is_none());
            // The words go on, to the letter.
            let show = Show::new(lyrics, vec![(script, Default::default())]);
            let screen = screen.get_or_insert_with(|| Screen::new(640., 360., show));
            screen.draw(ms(2000));
            let before = screen.picture().pixels().to_vec();
            screen.draw(ms(2700));
            assert!(before != screen.picture().pixels(), "{way:?} {name}");
        }
    }
}

#[test]
fn drawing_does_not_wait_for_a_script() {
    for way in Way::ALL {
        let script = start(way, "function hear() { for (;;); }", Arc::new(Instant::now));
        let show = Show::new(party::lyrics(ms(4000)), vec![(script, Default::default())]);
        let mut screen = Screen::new(640., 360., show);
        screen.show(|show| show.tell(&json!({"what": "beat"})));
        let before = screen.draw(ms(2000));
        let first = screen.picture().pixels().to_vec();
        screen.draw(ms(2700));
        assert!(first != screen.picture().pixels(), "{before:?}");
    }
}

#[test]
fn two_misses_are_forgiven_and_the_third_in_a_row_is_not() {
    let source = "let count = 0;
        function hear(event) {
            if (event.good) return {shapes: [{circle: [1, 1, 1]}]};
            throw new Error('no ' + ++count);
        }";
    for way in Way::ALL {
        let script = start(way, source, patient());
        for _ in 0..4 {
            (1..MISSES).for_each(|_| script.tell(json!({})));
            script.tell(json!({"good": true}));
        }
        wait("the good ones", || script.is_idle());
        assert_eq!(script.end(), None);
        assert_eq!(script.report().misses, 4 * (MISSES - 1));
        assert!(script.picture().is_some());
        (0..MISSES).for_each(|_| script.tell(json!({})));
        wait("the end", || script.end().is_some());
        let end = script.end();
        assert!(
            matches!(&end, Some(Failure::Threw(text)) if text.contains("no 11")),
            "{end:?}"
        );
    }
}

#[test]
fn a_script_that_hides_that_its_memory_is_full_gets_no_more_of_it() {
    let source = "const all = [];
        function hear() {
            try { for (;;) all.push(new Uint8Array(100000)); } catch (error) {}
            const count = all.length;
            all.length -= 10;
            return {shapes: [{text: String(count), at: [0, 0]}]};
        }";
    for way in Way::ALL {
        let script = start(way, source, patient());
        (0..5).for_each(|_| script.tell(json!({})));
        wait("full", || script.is_idle());
        // What is left may be too little for the next event. Then it is stopped for that.
        let Some(picture) = script.picture() else {
            assert_eq!(script.end(), Some(Failure::TooMuchMemory), "{way:?}");
            continue;
        };
        let shapes = picture.at(Duration::ZERO);
        let Form::Text { text, .. } = shapes[0].form else {
            panic!("a text");
        };
        assert!(
            (200..=335).contains(&text.parse().unwrap()),
            "{way:?}: {text}"
        );
    }
}

#[test]
fn what_the_box_gives_back_is_read_with_care() {
    let good = [
        6, 4, 1, 0, 0, 0, b'a', 5, 3, 0, 0, 0, 0, 0, 0, 0xF8, 0x3F, 2, 0, 7, 7,
    ];
    assert_eq!(values::read(&good), Some(json!({"a": [1.5, true, null]})));
    for end in 0..good.len() {
        assert_eq!(values::read(&good[..end]), None, "{end} bytes");
    }
    assert_eq!(values::read(&[good.as_slice(), &[0]].concat()), None);
    assert_eq!(values::read(&[4, 255, 255, 255, 255]), None);
    assert_eq!(values::read(&[9]), None);
    assert_eq!(values::read(&[5; 100_000]), None);
}

#[test]
fn a_beat_that_nobody_heard_yet_is_replaced() {
    let source = "const heard = [];
        function hear(event) {
            heard.push(event.n);
            return {shapes: [{text: heard.join(' '), at: [0, 0]}]};
        }";
    let script = start(Way::App, source, patient());
    // The thread takes much longer to start than this.
    for (what, n) in [
        ("beat", 1),
        ("points", 2),
        ("beat", 3),
        ("next", 4),
        ("beat", 5),
    ] {
        script.tell(json!({"what": what, "n": n}));
    }
    wait("all", || script.is_idle());
    let picture = script.picture().unwrap();
    let shapes = picture.at(Duration::ZERO);
    assert!(
        matches!(shapes[0].form, Form::Text { text, .. } if text.ends_with("2 4 5")),
        "{:?}",
        shapes[0].form
    );
}

#[test]
fn our_scripts_draw_the_same_in_both_ways_without_a_miss() {
    let lyrics = party::lyrics(ms(40_000));
    let pictures = Way::ALL.map(|way| {
        let scripts = party::scripts(way, 3, &patient());
        let mut last = Vec::new();
        for (script, _) in &scripts {
            script.tell(party::start(178.));
            for event in party::events(0..40_000, &lyrics) {
                script.tell(event);
                wait("an answer", || script.is_idle());
            }
            assert_eq!(script.end(), None, "{}", script.name);
            assert_eq!(script.report().misses, 0, "{}", script.name);
            last.push(script.picture().expect("it draws"));
        }
        last
    });
    assert_eq!(pictures[0], pictures[1]);
    assert_eq!(pictures[0][2].at(ms(0)).len(), MOST_SHAPES);
}

fn read(answer: serde_json::Value) -> Result<Picture, String> {
    Picture::read(&answer, &["cat.png".to_owned()])
}

#[test]
fn a_picture_with_something_wrong_is_not_taken() {
    let circles = |count: usize| vec![json!({"circle": [1, 2, 3]}); count];
    assert!(read(json!({"shapes": circles(MOST_SHAPES)})).is_ok());
    let mut deep = json!({"group": []});
    for _ in 0..10 {
        deep = json!({"group": [deep]});
    }
    for wrong in [
        json!([]),
        json!("text"),
        json!({"shapes": {}}),
        json!({"shapes": circles(MOST_SHAPES + 1)}),
        json!({"shapes": [{"group": circles(MOST_SHAPES)}]}),
        json!({"shapes": [deep]}),
        json!({"shapes": [{}]}),
        json!({"shapes": [{"rect": [1, 2, 3]}]}),
        json!({"shapes": [{"rect": [1, 2, 3, 1e30]}]}),
        json!({"shapes": [{"circle": [1, 2, null]}]}),
        json!({"shapes": [{"circle": [1, 2, 3], "color": "red"}]}),
        json!({"shapes": [{"circle": [1, 2, 3], "color": "#ก12"}]}),
        json!({"shapes": [{"circle": [1, 2, 3], "alpha": 2}]}),
        json!({"shapes": [{"circle": [1, 2, 3], "move": {"over": 0}}]}),
        json!({"shapes": [{"path": [[1, 2], [3, 4]]}]}),
        json!({"shapes": [{"text": "a\nb", "at": [1, 2]}]}),
        json!({"shapes": [{"text": "a".repeat(101), "at": [1, 2]}]}),
        json!({"shapes": [{"image": "../cat.png", "at": [1, 2, 3, 4]}]}),
        json!({"lyrics": {"y": 99}}),
        json!({"lyrics": {"size": 5}}),
    ] {
        assert!(read(wrong.clone()).is_err(), "{wrong}");
    }
    assert!(read(json!({"shapes": [{"image": "cat.png", "at": [1, 2, 3, 4]}]})).is_ok());
}

#[test]
fn a_movement_counts_from_a_place_in_the_song() {
    let place = |again: serde_json::Value, at: u64| {
        let shape = json!({
            "circle": [0, 0, 1], "alpha": 0.5,
            "move": {"by": [10, 0], "from": 1000, "over": 1000, "alpha": 0, "again": again},
        });
        let picture = read(json!({"shapes": [{"group": [shape], "alpha": 0.5}]})).unwrap();
        let shape = &picture.at(ms(at))[0];
        (shape.by[0], shape.color.alpha)
    };
    assert_eq!(place(json!(false), 0), (0., 0.25));
    assert_eq!(place(json!(false), 1500), (5., 0.125));
    assert_eq!(place(json!(false), 9000), (10., 0.));
    assert_eq!(place(json!(true), 2500), (5., 0.125));
    assert_eq!(place(json!(true), 3000), (0., 0.25));
    assert_eq!(place(json!("back"), 2000), (10., 0.));
    assert_eq!(place(json!("back"), 2500), (5., 0.125));
}

const NIGHT: Rgba = Rgba {
    r: 0.04,
    g: 0.04,
    b: 0.07,
    a: 1.,
};

/// How often the whole screen gets brighter in ten seconds, when it wants to be white in every second one of these times.
fn flashes(every: u64, shapes: serde_json::Value) -> usize {
    let white = read(json!({"shapes": shapes})).unwrap();
    let dark = read(json!({})).unwrap();
    let mut guard = Guard::new();
    let (mut was_bright, mut count) = (false, 0);
    for at in (0..10_000).step_by(10) {
        let is_bright = at / every % 2 == 1;
        let picture = if is_bright { &white } else { &dark };
        let layer = Layer {
            shapes: picture.at(ms(at)),
            images: &[],
        };
        if guard.allows(&light(NIGHT, &[layer], 160.), ms(at)) {
            count += usize::from(is_bright && !was_bright);
            was_bright = is_bright;
        }
    }
    count
}

#[test]
fn a_large_shape_gets_brighter_twice_in_a_second_at_most() {
    let whole = json!([{"rect": [0, 0, 160, 100]}]);
    assert_eq!(flashes(1000, whole.clone()), 5);
    assert_eq!(flashes(250, whole.clone()), 20);
    for every in [100, 50, 30, 10] {
        let count = flashes(every, whole.clone());
        assert!((10..=21).contains(&count), "{every}: {count}");
    }
}

#[test]
fn many_small_shapes_that_flash_together_count_as_a_large_one() {
    let mut tiles = Vec::new();
    for x in 0..20 {
        for y in 0..20 {
            tiles.push(json!({"rect": [x * 8, y * 5, 8, 5]}));
        }
    }
    assert!(flashes(50, json!(tiles)) <= 21);
}

#[test]
fn a_small_shape_may_flash() {
    assert_eq!(flashes(50, json!([{"rect": [0, 0, 40, 40]}])), 100);
}

#[test]
fn an_answer_has_a_twentieth_of_a_second() {
    // The page for developers will say this number.
    assert_eq!(ANSWER, ms(50));
}
