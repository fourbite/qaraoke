//! Time comes from a clock of the test, except where a real script has to be quick enough.

mod asks;
mod bad;
mod drawing;
mod pictures;

use std::{
    sync::atomic::{AtomicU64, AtomicUsize},
    time::Instant,
};

use serde_json::{Value, json};

use super::*;
use bad::{BAD, Expected};

pub const TRUCK: &str = include_str!("../../examples/scripts/truck/script.js");
pub const TEAMS: &str = include_str!("../../examples/scripts/teams/script.js");
pub const PAPER: &str = include_str!("../../examples/scripts/paper/script.js");

pub const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// With each look, so much time goes by on the wall, and the thread has worked so much.
fn fake_clock(wall: Duration, worked: Duration) -> Clock {
    let start = Instant::now();
    let looks = [(); 2].map(|()| AtomicU64::new(0));
    let looks = Arc::new(looks);
    let of_wall = looks.clone();
    Clock {
        wall: Arc::new(move || start + wall * of_wall[0].fetch_add(1, Ordering::Relaxed) as u32),
        worked: Arc::new(move || worked * looks[1].fetch_add(1, Ordering::Relaxed) as u32),
    }
}

/// Nothing is ever late.
pub fn patient() -> Clock {
    fake_clock(Duration::ZERO, Duration::ZERO)
}

/// Time goes by so quickly that what goes on for long is late.
fn quick() -> Clock {
    let step = Duration::from_micros(200);
    fake_clock(step, step)
}

/// The same for a loop that has only a few looks at the time in it.
fn hasty() -> Clock {
    fake_clock(ms(3), ms(3))
}

fn source(text: &str) -> Source {
    Source {
        text: text.to_owned(),
        images: vec!["cat.png".to_owned()],
        sounds: ["cat.wav", "horn.wav"].map(str::to_owned).to_vec(),
    }
}

pub fn start(text: &str, clock: Clock) -> Script {
    Script::start(source(text), clock, || {})
}

pub fn begin(is_new_song: bool) -> Event {
    let what = What::Start {
        width: 160.,
        title: "เพลง".to_owned(),
        artist: "วง".to_owned(),
        length: ms(200_000),
        tuning: Tuning::default(),
        number: 2,
        singer: "แนน".to_owned(),
        settings: Default::default(),
        remembered: Value::Null,
        is_new_song,
    };
    happens(0, what)
}

/// At this place in the song, which is on from the start of the app on here.
fn happens(at: u64, what: What) -> Event {
    let at = ms(at);
    Event { at, now: at, what }
}

pub fn beat(at: u64) -> Event {
    let what = What::Beat {
        beat: (at / 500 % 4) as u32,
        bar: (at / 2000) as u32,
        every: ms(500),
    };
    happens(at, what)
}

fn line(line: usize) -> Event {
    let text = format!("line {line}");
    let at = line as u64 * 1000;
    let times = vec![
        Piece(ms(at), "line ".to_owned()),
        Piece(ms(at + 400), line.to_string()),
    ];
    happens(at, What::Line { line, text, times })
}

fn ends(points: impl Into<Option<u8>>, number: u32) -> Event {
    let points = points.into();
    happens(9000, What::End { points, number })
}

/// The start of the song with this number.
fn song(number: u32) -> Event {
    let mut event = begin(true);
    if let What::Start { number: it, .. } = &mut event.what {
        *it = number;
    }
    event
}

fn key(key: &str) -> Event {
    let key = key.to_owned();
    happens(0, What::Key { key })
}

/// Long enough for a busy computer. Only a broken test waits for all of it.
const PATIENCE: Duration = ms(60_000);

/// How long the other tests wait once one waited in vain. The run has failed by then, and what is broken often
/// breaks many tests: a minute for each of them takes longer than a mutant may.
const PATIENCE_AFTER_THAT: Duration = ms(1000);

/// Whether a test of this run waited in vain.
static WAITED_IN_VAIN: AtomicBool = AtomicBool::new(false);

/// Waits in real time, and fails when nothing happens for a very long one.
#[track_caller]
pub fn wait(what: &str, is_done: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_done() {
        let waited = start.elapsed();
        if waited >= PATIENCE {
            WAITED_IN_VAIN.store(true, Ordering::Relaxed);
            panic!("{what}");
        }
        let is_short = WAITED_IN_VAIN.load(Ordering::Relaxed);
        assert!(
            !is_short || waited < PATIENCE_AFTER_THAT,
            "{what}, in the short time after another test waited in vain"
        );
        thread::sleep(ms(1));
    }
}

/// Tells it one thing after the other, each when the one before is answered.
#[track_caller]
pub fn tell(script: &Script, events: impl IntoIterator<Item = Event>) {
    for event in events {
        script.tell(event);
        wait("an answer", || script.is_idle());
    }
}

/// The texts in its picture.
#[track_caller]
fn texts(script: &Script) -> Vec<String> {
    let picture = script.picture().expect("it has a picture");
    let shapes = picture.at(Moment::default());
    let texts = shapes.iter().filter_map(|shape| match shape.form {
        Form::Text { text, .. } => Some(text.clone()),
        _ => None,
    });
    texts.collect()
}

/// What an expression gives in a script, as a text.
fn say(expression: &str) -> String {
    let script = format!(
        "let said; try {{ said = String({expression}); }} catch (error) {{ said = 'threw ' + error; }}
         function hear() {{ return {{parts: [{{name: 'a', shapes: [{{text: said, at: [0, 0]}}]}}]}}; }}"
    );
    let script = start(&script, patient());
    tell(&script, [begin(true)]);
    assert_eq!(script.end(), None, "{expression}");
    texts(&script).remove(0)
}

/// A script that says all that it has heard.
const LISTENS: &str = "const heard = [];
    function say(event) {
        return event.what + (event.line ?? (event.what === 'key' ? event.key : event.points) ?? (event.what === 'beat' ? event.at : ''));
    }
    function hear(event) {
        heard.push(say(event));
        if (globalThis.fails && fails(event)) throw new Error('no ' + say(event));
        return {parts: [{name: 'a', shapes: [{text: heard.slice(-8).join(' '), at: [0, 0]}]}]};
    }
";

#[test]
fn the_engine_is_the_one_that_was_built() {
    let sum = include_str!("engine/quickjs.wasm.sha256").trim();
    assert_eq!(crate::hash_of(include_bytes!("engine/quickjs.wasm")), sum);
}

#[test]
fn the_box_asks_for_nothing() {
    assert_eq!(engine::module().imports().len(), 0);
}

#[test]
fn a_script_has_the_language_and_nothing_of_the_computer() {
    assert_eq!(say("[3, 1, 2].sort().map((x) => x * 2)"), "2,4,6");
    assert_eq!(say("/น้ำ/.test('มีน้ำใส') && new Map([[1, 2]]).get(1)"), "2");
    // Files, the network, other programs, the clock, and ways to wait.
    let names = "require process std os fetch XMLHttpRequest WebSocket Date performance setTimeout setInterval console
        print navigator Worker WeakRef Atomics SharedArrayBuffer Deno Bun load scriptArgs";
    let list = names.split_whitespace().collect::<Vec<_>>().join("','");
    let there = format!("['{list}'].filter((name) => name in globalThis).join()");
    assert_eq!(say(&there), "");
    assert_eq!(say("typeof Function('return this')().Date"), "undefined");
    // A later engine that brings more has to be looked at.
    assert_eq!(say(GLOBALS), "", "new names");
}

/// Every name that the engine has today.
const GLOBALS: &str = "Object.getOwnPropertyNames(globalThis).filter((name) => !(
    /^(Object|Function|Error|Iterator|Array|Number|Boolean|String|Math|Reflect|Symbol|BigInt|globalThis|undefined|NaN)$/.test(name)
    || /^(Infinity|eval|RegExp|JSON|Proxy|Map|Set|WeakMap|WeakSet|ArrayBuffer|DataView|Promise|said)$/.test(name)
    || /^(parse(Int|Float)|is(NaN|Finite)|(de|en)codeURI(Component)?|(un)?escape|hear|queueMicrotask|DOMException)$/.test(name)
    || /^(Eval|Range|Reference|Syntax|Type|URI|Internal|Aggregate|Suppressed)Error$/.test(name)
    || /^(Generator|Async\\w*|DisposableStack)$/.test(name)
    || /^(Big)?(Ui|I)nt\\d+(Clamped)?Array$|^Float\\d+Array$/.test(name))).join()";

#[test]
fn no_module_is_found() {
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
             function hear() {{ return {{parts: [{{name: 'a', shapes: [{{text: said, at: [0, 0]}}]}}]}}; }}"
        );
        let script = start(&script, patient());
        tell(&script, [begin(true), beat(0), beat(500)]);
        if script.end().is_none() {
            assert_ne!(texts(&script), ["loaded"], "{name}");
        }
    }
    // The usual way to write it does not even run.
    let script = start("import * as std from 'std'; function hear() {}", patient());
    wait("import", || script.end().is_some());
}

#[test]
fn chance_is_the_same_each_time() {
    let chance = say("[Math.random(), Math.random()]");
    assert_eq!(say("[Math.random(), Math.random()]"), chance);
    assert_eq!(
        say("Array.from({length: 1000}, Math.random).every((it) => it >= 0 && it < 1)"),
        "true"
    );
}

#[test]
fn a_script_hears_each_thing_with_its_words() {
    let script = start(
        "function hear(event) {
            const said = JSON.stringify(event, Object.keys(event).sort());
            // One text has up to 100 letters.
            const shapes = said.match(/.{1,100}/gu).map((text) => ({text, at: [0, 0]}));
            return {parts: [{name: 'a', shapes}]};
        }",
        patient(),
    );
    let said = [
        (
            begin(true),
            json!({
                "what": "start", "at": 0, "now": 0, "width": 160.0, "title": "เพลง", "artist": "วง", "length": 200000,
                "key": 0, "speed": 100, "guide": true, "number": 2, "singer": "แนน", "settings": {}, "remembered": null,
            }),
        ),
        (
            line(3),
            json!({
                "what": "line", "at": 3000, "now": 3000, "line": 3, "text": "line 3",
                "times": [[3000, "line "], [3400, "3"]],
            }),
        ),
        (
            beat(2500),
            json!({"what": "beat", "at": 2500, "now": 2500, "beat": 1, "bar": 1, "every": 500}),
        ),
        (
            ends(87, 2),
            json!({"what": "end", "at": 9000, "now": 9000, "points": 87, "number": 2}),
        ),
        (
            ends(None, 3),
            json!({"what": "end", "at": 9000, "now": 9000, "points": null, "number": 3}),
        ),
        (
            key("F1"),
            json!({"what": "key", "at": 0, "now": 0, "key": "F1"}),
        ),
    ];
    for (event, expected) in said {
        tell(&script, [event]);
        let heard: Value = serde_json::from_str(&texts(&script).concat()).unwrap();
        // A whole number is the same with and without a point.
        let number = |value: &Value| value["width"].as_f64();
        assert_eq!(number(&heard), number(&expected));
        for (name, value) in expected.as_object().unwrap() {
            assert!(name == "width" || heard[name] == *value, "{heard}");
        }
        let count = |value: &Value| value.as_object().unwrap().len();
        assert_eq!(count(&heard), count(&expected), "{heard}");
    }
}

#[test]
fn a_script_hears_the_answers_with_each_start() {
    let text = "function hear(event) {
        return {parts: [{name: 'a', shapes: [{text: JSON.stringify(event.settings), at: [0, 0]}]}]};
    }";
    let script = start(text, patient());
    for is_new_song in [true, false] {
        let mut answered = begin(is_new_song);
        if let What::Start { settings, .. } = &mut answered.what {
            settings.extend([("side".into(), json!("left")), ("lamps".into(), json!(3))]);
        }
        tell(&script, [answered]);
        let heard: Value = serde_json::from_str(&texts(&script)[0]).unwrap();
        assert_eq!(heard, json!({"side": "left", "lamps": 3}));
    }
}

/// Tells it beats until it is stopped.
#[track_caller]
fn end_of(what: &str, script: &Script) -> Miss {
    script.tell(begin(true));
    wait(what, || {
        script.tell(beat(0));
        script.end().is_some()
    });
    assert!(script.picture().is_none());
    script.end().unwrap()
}

#[test]
fn a_script_that_misbehaves_is_stopped_with_a_reason() {
    for (name, text, expected) in BAD {
        // Those that take too long are late by a clock that runs quickly, and the others are never late.
        let clock = match expected {
            Expected::Is(Miss::Stuck) => hasty(),
            Expected::Is(_) => quick(),
            _ => patient(),
        };
        let end = end_of(name, &start(text, clock));
        match (&end, expected) {
            (_, Expected::Is(miss)) => assert_eq!(end, miss, "{name}"),
            (Miss::Threw(text), Expected::Threw(words))
            | (Miss::Wrong(text), Expected::Wrong(words)) => {
                assert!(text.contains(words), "{name}: {text}");
            }
            _ => panic!("{name}: {end:?}"),
        }
    }
}

/// The same in real time.
#[test]
fn a_script_that_never_ends_is_stopped_soon() {
    for (name, text, _) in &BAD[..2] {
        let begin = Instant::now();
        let end = end_of(name, &start(text, Clock::default()));
        assert_eq!(end, Miss::Late, "{name}");
        // Half a second for the first answer and twice a twentieth, on a computer that may be busy.
        assert!(
            begin.elapsed() < ms(20_000),
            "{name}: {:?}",
            begin.elapsed()
        );
    }
}

#[test]
fn a_full_memory_is_named_even_when_nothing_is_late() {
    let text = "const all = []; function hear() { for (;;) all.push(new Uint8Array(100000)); }";
    assert_eq!(end_of("full", &start(text, patient())), Miss::TooMuchMemory);
    let at_once = "function hear() { return new Uint8Array(2 ** 28).length; }";
    let end = end_of("at once", &start(at_once, patient()));
    assert_eq!(end, Miss::TooMuchMemory);
}

#[test]
fn a_slow_script_that_keeps_a_little_is_only_late() {
    let text = "const all = [];
        function hear() { all.push('x'.repeat(1000) + all.length); for (;;); }";
    let end = end_of("a little", &start(text, quick()));
    assert_eq!(end, Miss::Late);
}

/// What a script does before it goes on for ever, when it is asked for the nth time.
fn end_after(loads: &str, does: &str) -> Miss {
    let text = format!(
        "const all = []; let count = 0;
         function take(bytes) {{ all.push('x'.repeat(bytes) + all.length); }}
         {loads}
         function hear() {{ count++; {does}; for (;;); }}"
    );
    end_of(does, &start(&text, quick()))
}

#[test]
fn only_one_that_takes_much_each_time_wants_all_memory() {
    let much = "for (let i = 0; i < 25; i++) take(100000)";
    assert_eq!(end_after("", much), Miss::TooMuchMemory);
    assert_eq!(end_after("", "take(200000)"), Miss::Late);
    let once = format!("if (count === 1) {much}");
    assert_eq!(end_after("", &once), Miss::Late);
    let later = format!("if (count > 1) {much}");
    assert_eq!(end_after("", &later), Miss::Late);
    // Already while it is loaded.
    assert_eq!(end_after("for (;;);", ""), Miss::Late);
    let loads = format!("{much}; for (;;);");
    assert_eq!(end_after(&loads, ""), Miss::TooMuchMemory);
    // Nothing is full when it throws nothing.
    let nothing = start("function hear() { throw null; }", patient());
    assert_eq!(end_of("null", &nothing), Miss::Threw("null".to_owned()));
}

#[test]
fn a_busy_computer_stops_nobody() {
    // An hour goes by on the wall with each look, and the thread worked for a moment only.
    let clock = fake_clock(ms(3_600_000), Duration::from_nanos(1));
    let script = start(TRUCK, clock);
    tell(&script, [begin(true)]);
    tell(&script, (0..20).map(|number| beat(number * 500)));
    assert_eq!(script.end(), None);
    assert!(script.picture().is_some());
}

#[test]
fn a_loop_inside_of_the_engine_gets_one_fresh_box_in_a_song() {
    let text = LISTENS.to_owned()
        + "globalThis.fails = (event) => {
            if (event.key === 'loop') Array.prototype.reverse.call({length: 2 ** 53 - 1});
        };";
    let script = start(&text, hasty());
    tell(&script, [begin(true), line(1), key("a"), line(2)]);
    assert_eq!(texts(&script), ["start line1 keya line2"]);
    tell(&script, [key("loop")]);
    assert_eq!(script.end(), None);
    // The new one knows where the song is, and nothing from before.
    tell(&script, [key("b")]);
    assert_eq!(texts(&script), ["start line2 keyb"]);
    // The next song has one more.
    tell(&script, [begin(true), key("loop"), key("c")]);
    assert_eq!(texts(&script), ["start keyc"]);
    tell(&script, [key("loop")]);
    assert_eq!(script.end(), Some(Miss::Stuck));
}

#[test]
fn two_misses_are_forgiven_and_the_third_in_a_row_is_not() {
    let text = LISTENS.to_owned() + "globalThis.fails = (event) => event.key === 'bad';";
    let script = start(&text, patient());
    tell(&script, [begin(true)]);
    for _ in 0..4 {
        tell(&script, [key("bad"), key("bad"), key("good")]);
    }
    assert_eq!(script.end(), None);
    tell(&script, [key("bad"), key("bad"), key("bad")]);
    assert_eq!(
        script.end(),
        Some(Miss::Threw("Error: no keybad".to_owned()))
    );
    // Nobody is there any more.
    script.tell(key("good"));
    assert!(script.picture().is_none() && script.is_idle());
}

/// How many answers it takes until one is stopped that misses every third one, when ten misses are so far apart.
fn end_of_every_third(ten: Duration) -> Option<usize> {
    let start_of_all = Instant::now();
    let now = Arc::new(Mutex::new(start_of_all));
    let of_clock = now.clone();
    let clock = Clock {
        wall: Arc::new(move || *of_clock.lock().unwrap()),
        worked: Arc::new(|| Duration::ZERO),
    };
    let text = LISTENS.to_owned() + "globalThis.fails = (event) => event.key === 'bad';";
    let script = start(&text, clock);
    tell(&script, [begin(true)]);
    (1..=60).find(|number| {
        // From the first one to the tenth there are 27 answers.
        *now.lock().unwrap() = start_of_all + ten * *number as u32 / 27;
        tell(&script, [key(if number % 3 == 0 { "bad" } else { "good" })]);
        script.end().is_some()
    })
}

#[test]
fn one_that_misses_now_and_then_is_stopped_when_it_does_so_often() {
    assert_eq!(end_of_every_third(ms(15_000)), Some(30));
    assert_eq!(end_of_every_third(MINUTE - ms(1)), Some(30));
    assert_eq!(end_of_every_third(MINUTE), None);
}

/// Holds the thread of a script at its next look at the clock.
#[derive(Clone, Default)]
struct Hold {
    holds: Arc<AtomicBool>,
    is_held: Arc<AtomicBool>,
}

impl Hold {
    fn clock(&self) -> Clock {
        let hold = self.clone();
        Clock {
            wall: Arc::new(Instant::now),
            worked: Arc::new(move || {
                while hold.holds.load(Ordering::Relaxed) {
                    hold.is_held.store(true, Ordering::Relaxed);
                    thread::sleep(ms(1));
                }
                hold.is_held.store(false, Ordering::Relaxed);
                Duration::ZERO
            }),
        }
    }

    fn while_it_works_on(&self, script: &Script, event: Event, then: impl FnOnce()) {
        self.holds.store(true, Ordering::Relaxed);
        script.tell(event);
        wait("it is held", || self.is_held.load(Ordering::Relaxed));
        then();
        self.holds.store(false, Ordering::Relaxed);
        wait("all of it", || script.is_idle());
    }
}

#[test]
fn a_miss_in_the_song_before_takes_nothing_from_the_new_one() {
    let text = LISTENS.to_owned() + "globalThis.fails = (event) => event.key === 'bad';";
    let hold = Hold::default();
    let script = start(&text, hold.clock());
    tell(&script, [begin(true), line(1)]);
    hold.while_it_works_on(&script, key("bad"), || script.tell(begin(true)));
    // Nothing of the song before is told again.
    assert_eq!(texts(&script), ["start line1 keybad start"]);
    // The third in a row would have been the end of it.
    tell(&script, [key("bad"), key("bad")]);
    hold.while_it_works_on(&script, key("bad"), || script.tell(begin(true)));
    assert_eq!(script.end(), None);
    assert_eq!(texts(&script), ["start"]);
    // It has all three again.
    tell(&script, [key("bad"), key("bad")]);
    assert_eq!(script.end(), None);
    tell(&script, [key("bad")]);
    assert!(script.end().is_some());
}

#[test]
fn a_new_song_begins_with_an_empty_picture() {
    let text = "let count = 0;
        function hear(event) {
            count++;
            if (event.what !== 'start') return {lyrics: {y: 70}};
            return count === 1
                ? {lyrics: {y: 40}, parts: [{name: 'a', shapes: [{circle: [1, 1, 1]}]}]}
                : {};
        }";
    let script = start(text, patient());
    tell(&script, [begin(true), begin(false)]);
    let picture = script.picture().unwrap();
    assert_eq!((picture.parts.len(), picture.lyrics.y), (1, 40.));
    // Only a start and a line move the words.
    tell(&script, [beat(0), key("a")]);
    assert_eq!(script.picture().unwrap().lyrics.y, 40.);
    tell(&script, [line(1)]);
    assert_eq!(script.picture().unwrap().lyrics.y, 70.);
    tell(&script, [begin(true)]);
    assert_eq!(*script.picture().unwrap(), Picture::default());
}

#[test]
fn after_a_miss_it_can_draw_everything_again() {
    // Its hills are in the answer that gets lost.
    let text = "let count = 0;
        function hear(event) {
            count++;
            if (count === 1) return {nonsense: 1, parts: 'lost'};
            const hills = event.what === 'start' ? {name: 'hills', shapes: [{circle: [1, 1, 1]}]} : {name: 'hills'};
            return {parts: [hills, {name: 'count', shapes: [{text: event.what, at: [0, 0]}]}]};
        }";
    let script = start(text, patient());
    tell(&script, [begin(true), line(1), beat(0), beat(500)]);
    assert_eq!(script.end(), None);
    assert_eq!(texts(&script), ["beat"]);
    assert_eq!(script.picture().unwrap().parts.len(), 2);
}

#[test]
fn a_script_that_hides_that_its_memory_is_full_gets_no_more_of_it() {
    let text = "const all = [];
        function hear() {
            try { for (;;) all.push(new Uint8Array(100000)); } catch (error) {}
            const count = all.length;
            all.length -= 10;
            return {parts: [{name: 'a', shapes: [{text: String(count), at: [0, 0]}]}]};
        }";
    let script = start(text, patient());
    tell(&script, [begin(true), beat(0), beat(500)]);
    // What is left may be too little for the next event. Then it is stopped for that.
    if script.end().is_some() {
        assert_eq!(script.end(), Some(Miss::TooMuchMemory));
        return;
    }
    let count: usize = texts(&script)[0].parse().unwrap();
    assert!((200..=335).contains(&count), "{count}");
}

#[test]
fn only_the_last_of_the_beats_and_the_lines_waits() {
    let script = start(LISTENS, patient());
    // It takes much longer to start than this.
    let told = [
        begin(true),
        beat(500),
        line(1),
        key("a"),
        beat(1000),
        line(2),
        key("b"),
    ];
    told.into_iter().for_each(|event| script.tell(event));
    wait("all", || script.is_idle());
    assert_eq!(texts(&script), ["start keya beat1000 line2 keyb"]);
}

#[test]
fn what_waits_has_an_end() {
    let is_asked = Arc::new(AtomicBool::new(false));
    let may_go = is_asked.clone();
    let clock = Clock {
        wall: Arc::new(Instant::now),
        // Holds the thread until all of it was told.
        worked: Arc::new(move || {
            while !may_go.load(Ordering::Relaxed) {
                thread::sleep(ms(1));
            }
            Duration::ZERO
        }),
    };
    let count = "let count = 0; function hear() {
        count++; return {parts: [{name: 'a', shapes: [{text: String(count), at: [0, 0]}]}]}; }";
    let script = start(count, clock);
    (0..10_000).for_each(|_| script.tell(key("a")));
    // The shape of the screen is always heard.
    script.tell(begin(false));
    is_asked.store(true, Ordering::Relaxed);
    wait("all", || script.is_idle());
    assert_eq!(texts(&script), [(MOST_WAITING + 1).to_string()]);
}

#[test]
fn a_new_song_takes_the_picture_and_leaves_what_is_about_the_party() {
    let hold = Hold::default();
    let script = start(LISTENS, hold.clock());
    tell(&script, [begin(true)]);
    assert!(script.picture().is_some());
    hold.while_it_works_on(&script, key("a"), || {
        for event in [line(1), beat(0), ends(80, 2), key("b"), begin(true)] {
            script.tell(event);
        }
        assert!(script.picture().is_none());
    });
    // Nobody needs the line and the beat of the song before any more.
    assert_eq!(texts(&script), ["start keya end80 keyb start"]);
}

#[test]
fn an_answer_about_the_song_before_comes_too_late() {
    let hold = Hold::default();
    let count = Arc::new(AtomicUsize::new(0));
    let news = count.clone();
    let count_up = move || _ = news.fetch_add(1, Ordering::Relaxed);
    let script = Script::start(source(LISTENS), hold.clock(), count_up);
    tell(&script, [begin(true)]);
    hold.while_it_works_on(&script, key("a"), || script.tell(begin(true)));
    assert_eq!(texts(&script), ["start keya start"]);
    assert_eq!(count.load(Ordering::Relaxed), 2, "one for each song");
}

#[test]
fn each_picture_and_the_end_are_news() {
    let count = Arc::new(AtomicUsize::new(0));
    let news = count.clone();
    let count_up = move || _ = news.fetch_add(1, Ordering::Relaxed);
    let text = LISTENS.to_owned()
        + "globalThis.fails = (event) => { if (event.key === 'x') throw new Error(); };
           const all = hear; globalThis.hear = (event) => event.key === 'quiet' ? undefined : all(event);";
    let script = Script::start(source(&text), patient(), count_up);
    tell(&script, [begin(true), key("quiet"), key("a")]);
    assert_eq!(count.load(Ordering::Relaxed), 2);
    drop(script);

    let count = Arc::new(AtomicUsize::new(0));
    let news = count.clone();
    let count_up = move || _ = news.fetch_add(1, Ordering::Relaxed);
    let _script = Script::start(source("no script"), patient(), count_up);
    wait("the end", || count.load(Ordering::Relaxed) == 1);
}

#[test]
fn a_script_that_nobody_needs_ends_by_itself() {
    let loops = "function hear() { Array.prototype.reverse.call({length: 2 ** 53 - 1}); }";
    for text in ["function hear() {}", loops] {
        let script = start(text, patient());
        script.tell(begin(true));
        if text != loops {
            wait("it waits", || script.is_idle());
        }
        let shared = Arc::downgrade(&script.shared);
        let begin = Instant::now();
        drop(script);
        assert!(begin.elapsed() < ms(1000), "nothing waits for it");
        wait("the thread is gone", || shared.upgrade().is_none());
    }
}

/// In real time, on whatever computer this runs.
#[test]
fn our_scripts_are_quick_enough() {
    for (name, text) in [("truck", TRUCK), ("teams", TEAMS), ("paper", PAPER)] {
        let script = start(text, Clock::default());
        tell(&script, [begin(true)]);
        tell(&script, (0..40).map(|number| beat(number * 500)));
        assert_eq!(script.end(), None, "{name}");
        assert!(script.picture().is_some(), "{name}");
    }
}

#[test]
fn the_truck_keeps_its_night_and_draws_the_rest_again() {
    let script = start(TRUCK, patient());
    tell(&script, [begin(true), beat(0)]);
    let before = script.picture().unwrap();
    tell(&script, [beat(500)]);
    let after = script.picture().unwrap();
    let stays: Vec<_> = before
        .parts
        .iter()
        .zip(&after.parts)
        .map(|(one, other)| (one.name.as_str(), Arc::ptr_eq(one, other)))
        .collect();
    let expected = [
        ("night", true),
        ("truck", true),
        ("lights", false),
        ("people", false),
    ];
    assert_eq!(stays, expected);
}

#[test]
fn the_songs_of_the_two_teams_take_turns() {
    let script = start(TEAMS, patient());
    let means = |script: &Script| {
        let all = texts(script);
        [all[1].clone(), all[3].clone()]
    };
    tell(&script, [song(0)]);
    assert_eq!(means(&script), ["0", "0"]);
    tell(&script, [ends(80, 0), song(1)]);
    assert_eq!(means(&script), ["80", "0"]);
    // The stage was on no screen during song 2, so nobody heard its start.
    tell(&script, [ends(60, 1), ends(40, 2), song(3)]);
    assert_eq!(means(&script), ["60", "60"]);
    // The bars go on from where they were, also when the window gets another shape.
    let picture = script.picture();
    let mut again = song(3);
    if let What::Start { is_new_song, .. } = &mut again.what {
        *is_new_song = false;
    }
    tell(&script, [again]);
    assert_eq!(script.picture(), picture);
    // The sign of the team that sings has its colour.
    let color_of = |script: &Script, sign: usize| {
        let picture = script.picture().unwrap();
        picture.at(Moment::default())[sign].color
    };
    let colors = [color_of(&script, 0), color_of(&script, 5)];
    tell(&script, [song(4)]);
    assert_ne!(color_of(&script, 0), colors[0]);
    assert_ne!(color_of(&script, 5), colors[1]);
}

/// A later version can say more, and a script for that one still draws in this one.
#[test]
fn what_nobody_knows_is_left_out() {
    let more = "function hear() { return {later: 1, lyrics: {y: 40, later: 1}, parts: [{name: 'a', later: 1, shapes: [
        {text: 'there', at: [0, 0], later: 1, move: {by: [1, 1], later: 1}}]}]}; }";
    let script = start(more, patient());
    tell(&script, [begin(true)]);
    assert_eq!(script.end(), None);
    assert_eq!(texts(&script), ["there"]);
}

/// Every example on the page is taken, with each event of the page and after another one.
#[test]
fn the_examples_on_the_page_work() {
    let page = include_str!("../../../../docs/plugins.md");
    let page = page.replace("\r\n", "\n");
    let mut count = 0;
    for example in page.split("```js\n").skip(1) {
        let (example, _) = example.split_once("```").unwrap();
        let script = start(example, patient());
        let [button, name] = ["", &"n".repeat(40)].map(str::to_owned);
        let text = "t".repeat(80);
        let written = happens(0, What::Phone { button, text, name });
        tell(
            &script,
            [begin(true), line(0), beat(0), beat(500), written],
        );
        assert_eq!(script.end(), None, "{example}");
        let picture = script.picture().unwrap_or_else(|| panic!("{example}"));
        assert!(!picture.at(Moment::default()).is_empty(), "{example}");
        count += 1;
    }
    assert_eq!(count, 9);
}

/// The numbers of the limits are on the page too.
#[test]
fn the_page_has_these_limits() {
    let page = include_str!("../../../../docs/plugins.md");
    let row = |name: &str| {
        let row = page
            .lines()
            .find(|row| row.starts_with(&format!("| {name} |")));
        row.unwrap_or_else(|| panic!("{name}"))
    };
    assert!(row("One answer").contains(&format!("{} ms", ANSWER.as_millis())));
    assert!(row("The answer to `start`").contains(&format!("{} ms", START.as_millis())));
    assert!(row("Shapes").contains("500 in a picture, in up to 16 parts"));
    assert!(row("Paths and texts").contains("5,000 points and 2,000 letters"));
    assert!(page.contains(&format!("{MISSES_IN_A_MINUTE} times in a minute")));
}

/// The word that a script draws for its first event, or why it was stopped.
fn first_of(text: &str) -> Result<Vec<String>, Miss> {
    let draws = "({parts: [{name: 'a', shapes: [{text: 'there', at: [0, 0]}]}]})";
    let script = start(&text.replace("DRAWS", draws), patient());
    tell(&script, [begin(true), beat(0), beat(500)]);
    script.end().map_or_else(|| Ok(texts(&script)), Err)
}

#[test]
fn hear_can_be_written_in_every_usual_way() {
    for text in [
        "function hear() { return DRAWS; }",
        "const hear = () => DRAWS;",
        "let hear; hear = function () { return DRAWS; };",
        "globalThis.hear = () => DRAWS;",
        "class Stage { static hear() { return DRAWS; } } const { hear } = Stage;",
    ] {
        assert_eq!(first_of(text), Ok(vec!["there".to_owned()]), "{text}");
    }
    for (text, reason) in [
        (
            "function heard() { return DRAWS; }",
            "there is no function called hear",
        ),
        ("const hear = 7;", "there is no function called hear"),
        ("async function hear() { return DRAWS; }", "without async"),
        (
            "const hear = () => Promise.resolve(DRAWS);",
            "without async",
        ),
    ] {
        let Err(Miss::Threw(error)) = first_of(text) else {
            panic!("{text}");
        };
        assert!(error.contains(reason), "{text}: {error}");
    }
}

#[test]
fn null_and_nothing_change_nothing() {
    for nothing in ["null", "undefined"] {
        let text = format!(
            "function hear(event) {{ return event.what === 'start' ? DRAWS : {nothing}; }}"
        );
        assert_eq!(first_of(&text), Ok(vec!["there".to_owned()]), "{nothing}");
    }
}

#[test]
fn every_start_has_as_much_time_as_the_first() {
    // Each look at the clock is a moment, once the script is loaded.
    let (looks, counts) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicBool::new(false)),
    );
    let (of_clock, is_counting) = (looks.clone(), counts.clone());
    let clock = Clock {
        wall: Arc::new(Instant::now),
        worked: Arc::new(move || {
            let step = u64::from(is_counting.load(Ordering::Relaxed));
            Duration::from_micros(200) * of_clock.fetch_add(step, Ordering::Relaxed) as u32
        }),
    };
    let text = "function hear(event) {
        if (event.what === 'start' || event.key === 'slow') for (let i = 0; i < 1e4; i++);
        return {parts: [{name: 'a', shapes: [{text: event.what, at: [0, 0]}]}]};
    }";
    let script = start(text, clock);
    tell(&script, [begin(true)]);
    counts.store(true, Ordering::Relaxed);
    for _ in 0..4 {
        tell(&script, [begin(true)]);
        assert_eq!(texts(&script), ["start"]);
    }
    // It is far more than 50 ms and less than 500.
    let each = looks.load(Ordering::Relaxed) / 4 / 5;
    assert!((80..400).contains(&each), "{each} ms");
    tell(&script, [key("slow"), key("slow"), key("slow")]);
    assert_eq!(script.end(), Some(Miss::Late));
}

#[test]
fn a_song_whose_start_was_replaced_is_still_a_new_one() {
    let hold = Hold::default();
    let script = start(LISTENS, hold.clock());
    tell(&script, [begin(true), line(1)]);
    hold.while_it_works_on(&script, key("a"), || {
        // The window changes before anybody heard of the new song.
        script.tell(begin(true));
        script.tell(begin(false));
    });
    // Nothing is left of the song before: after a miss, its line would come again.
    let shared = script.shared.lock();
    assert_eq!(shared.song, 2);
    drop(shared);
    assert_eq!(texts(&script), ["start line1 keya start"]);
}

#[test]
fn after_a_miss_no_line_of_the_song_before_comes_again() {
    let text = LISTENS.to_owned() + "globalThis.fails = (event) => event.key === 'bad';";
    let hold = Hold::default();
    let script = start(&text, hold.clock());
    tell(&script, [begin(true), line(1)]);
    hold.while_it_works_on(&script, key("a"), || {
        script.tell(begin(true));
        script.tell(begin(false));
    });
    tell(&script, [key("bad")]);
    assert_eq!(texts(&script), ["start line1 keya start keybad start"]);
}

#[test]
fn a_thread_that_panics_is_a_script_that_is_stopped() {
    let is_broken = Arc::new(AtomicBool::new(false));
    let of_clock = is_broken.clone();
    let clock = Clock {
        wall: Arc::new(Instant::now),
        worked: Arc::new(move || {
            assert!(!of_clock.load(Ordering::Relaxed), "made by the test");
            Duration::ZERO
        }),
    };
    let count = Arc::new(AtomicUsize::new(0));
    let news = count.clone();
    let count_up = move || _ = news.fetch_add(1, Ordering::Relaxed);
    let script = Script::start(source(LISTENS), clock, count_up);
    tell(&script, [begin(true)]);
    is_broken.store(true, Ordering::Relaxed);
    script.tell(key("a"));
    wait("the end", || script.end().is_some());
    assert_eq!(script.end(), Some(Miss::Broken));
    assert!(script.picture().is_none() && script.is_idle());
    wait("the news", || count.load(Ordering::Relaxed) == 2);
}

#[test]
fn a_log_gets_nothing_that_a_script_said() {
    let words = || "คำร้อง".to_owned();
    let all = [
        Miss::Late,
        Miss::Stuck,
        Miss::TooMuchMemory,
        Miss::Threw(words()),
        Miss::Wrong(words()),
        Miss::Broken,
    ];
    let mut kinds = all.map(|miss| miss.kind()).to_vec();
    kinds.dedup();
    assert_eq!(kinds.len(), 6);
    assert!(kinds.iter().all(|kind| kind.is_ascii() && !kind.is_empty()));
}
