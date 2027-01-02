//! What helps somebody who makes a script: where a mistake is, what a script hears again, the check, and the list of words.

use qaraoke_song::{LyricLine, Music};
use serde_json::Map;

use super::{
    words::{
        ACTS, EVENTS, FOUND, Kind, LYRICS, MOVE, PART, PHONES, PICTURE, SHAPE, SHAPES, Thing,
        WAITING,
    },
    *,
};
use crate::script::asks as limits;

fn mistake_of(text: &str) -> Mistake {
    let script = start(text, patient());
    script.tell(begin(true));
    wait("a mistake", || script.mistake().is_some());
    script.mistake().unwrap()
}

#[test]
fn what_a_script_throws_has_its_line() {
    let thrown = |text: &str| {
        let mistake = mistake_of(text);
        assert_eq!(mistake.shape, None);
        (mistake.miss, mistake.lines)
    };
    let (miss, lines) =
        thrown("function draw() {\n  return moon.x;\n}\nfunction hear() { draw(); }");
    assert_eq!(
        miss,
        Miss::Threw("ReferenceError: moon is not defined".into())
    );
    assert_eq!(lines, [2]);
    let (miss, lines) = thrown("let a = 1;\nlet b = ;\nfunction hear() {}");
    assert!(matches!(miss, Miss::Threw(text) if text.starts_with("SyntaxError")));
    assert_eq!(lines, [2]);
    // Nobody says where a text was thrown, and an error can lose its place.
    assert_eq!(
        thrown("function hear() { throw 'no'; }"),
        (Miss::Threw("no".into()), vec![])
    );
    let lost = "function hear() { const error = new Error('no'); Object.defineProperty(error, 'stack', { value: 7 }); throw error; }";
    assert_eq!(thrown(lost), (Miss::Threw("Error: no".into()), vec![]));
    let long = "function hear() { const error = new Error('no'); error.stack = 'script:1'.repeat(9999); throw error; }";
    assert_eq!(thrown(long), (Miss::Threw("Error: no".into()), vec![]));
}

#[test]
fn one_that_is_late_says_where_it_was() {
    let text = "function hear() {\n  let i = 0;\n  for (;;) {\n    i = Math.max(i, 1);\n  }\n}";
    let script = start(text, quick());
    script.tell(begin(true));
    wait("a mistake", || script.mistake().is_some());
    let mistake = script.mistake().unwrap();
    assert_eq!((mistake.miss, mistake.lines), (Miss::Late, vec![4]));
}

#[test]
fn an_answer_that_is_not_taken_says_which_shape_it_was() {
    let mistake = mistake_of(
        "const lamp = { circle: [1, 2, 3], color: 'red' };
         function hear() {
             return { parts: [{ name: 'sky', shapes: [] }, { name: 'lamps', shapes: [
                 { circle: [1, 2, 3], color: '#ffffff' },
                 { group: [{ circle: [1, 1, 1] }, lamp] },
             ] }] };
         }",
    );
    assert_eq!(
        mistake.miss,
        Miss::Wrong("a color is not like #1a2b3c".into())
    );
    assert_eq!(
        mistake.shape,
        Some(("shapes[1].group[1]".into(), "lamps".into()))
    );
    assert_eq!(mistake.lines, [1]);
    let twice =
        "function hear() { return { parts: [\n{ name: 'a', shapes: [] },\n{ name: 'b' }] }; }";
    let mistake = mistake_of(twice);
    assert_eq!((mistake.shape, mistake.lines), (None, vec![3]));
}

#[test]
fn a_mistake_that_is_forgiven_is_told() {
    let text = LISTENS.to_owned() + "globalThis.fails = (event) => event.key === 'bad';";
    let count = Arc::new(AtomicUsize::new(0));
    let news = count.clone();
    let count_up = move || _ = news.fetch_add(1, Ordering::Relaxed);
    let script = Script::start(source(&text), patient(), count_up);
    tell(&script, [begin(true)]);
    assert_eq!(script.mistake(), None);
    tell(&script, [key("bad")]);
    assert_eq!(script.end(), None);
    assert_eq!(script.mistake().unwrap().lines, [7]);
    // The first picture, the mistake, and the start that is told again.
    assert_eq!(count.load(Ordering::Relaxed), 3);
}

#[test]
fn one_that_takes_over_remembers_what_the_one_before_heard() {
    let past = vec![song(0), ends(80, 0), song(1), ends(60, 1)];
    let script = Script::start_after(past, source(LISTENS), patient(), || {});
    wait("it listens", || script.is_idle());
    assert!(script.picture().is_none(), "nobody asked for that one");
    tell(&script, [song(2)]);
    assert_eq!(texts(&script), ["start end80 start end60 start"]);
}

#[test]
fn a_fresh_box_hears_the_past_again_and_a_mistake_in_it_ends_nothing() {
    let text = LISTENS.to_owned()
        + "globalThis.fails = (event) => {
            if (event.key === 'loop') Array.prototype.reverse.call({length: 2 ** 53 - 1});
            return event.what === 'end';
        };";
    let past = vec![song(0), ends(80, 0)];
    let script = Script::start_after(past, source(&text), hasty(), || {});
    tell(&script, [song(1), key("loop"), key("a")]);
    assert_eq!(texts(&script), ["start end80 start keya"]);
    // One that never ends with the past never ends at all.
    let loops = "function hear() { Array.prototype.reverse.call({length: 2 ** 53 - 1}); }";
    let script = Script::start_after(vec![song(0)], source(loops), hasty(), || {});
    wait("the end", || script.end().is_some());
    assert_eq!(script.end(), Some(Miss::Stuck));
}

#[test]
fn a_script_can_be_tried_before_anybody_sees_it() {
    let try_out = |text: &str, events: &[Event]| try_out(&source(text), &patient(), events);
    assert_eq!(
        try_out(TEAMS, &[song(0), ends(80, 0), song(1), line(0)]),
        Ok(())
    );
    assert_eq!(try_out("function hear( {", &[]).unwrap_err().lines, [1]);
    // What stays from the answer before is there, and nothing from the song before.
    let keeps = "function hear(event) {
        return {parts: [event.number === 0 ? {name: 'a', shapes: []} : {name: 'a'}]};
    }";
    assert_eq!(try_out(keeps, &[song(0), line(0), beat(0)]), Ok(()));
    let error = try_out(keeps, &[song(0), song(1)]).unwrap_err();
    assert_eq!(
        error.miss,
        Miss::Wrong("there is no part a from before".into())
    );
}

/// What the one before waited for, the one after it waits for too. What was done is done.
#[test]
fn one_that_takes_over_waits_for_the_same_and_does_nothing_twice() {
    let text = "function hear(event) {
        if (event.number === 0) return { do: [{ say: 'hello' }], keys: ['F2'], phones: { write: true }, wake: 5000, remember: 1 };
        if (event.number === 1) return { remember: 2, do: [{ say: 'again' }] };
    }";
    let count = Arc::new(AtomicUsize::new(0));
    let news = count.clone();
    let count_up = move || _ = news.fetch_add(1, Ordering::Relaxed);
    let script = Script::start_after(vec![song(0)], source(text), patient(), count_up);
    wait("it listens", || script.is_idle());
    let expected = Asks {
        keys: FreeKey::named("F2").map(|key| vec![key]),
        phones: Some(OnPhones {
            buttons: Vec::new(),
            write: true,
        }),
        wake: Some(ms(5000)),
        ..Asks::default()
    };
    assert_eq!(script.take_asks(), expected);
    assert_eq!(count.load(Ordering::Relaxed), 1);
    // With the song that is on, it does all that it wants.
    tell(&script, [song(1)]);
    let asks = script.take_asks();
    assert_eq!(asks.acts, [Act::Say("again".to_owned())]);
    assert_eq!(asks.remember, Some(json!(2.0)));
    // Without anything to wait for, nobody hears of it.
    let count = Arc::new(AtomicUsize::new(0));
    let news = count.clone();
    let count_up = move || _ = news.fetch_add(1, Ordering::Relaxed);
    let quiet = "function hear() { return { do: [{ say: 'hello' }] }; }";
    let script = Script::start_after(vec![song(0)], source(quiet), patient(), count_up);
    wait("it listens", || script.is_idle());
    assert_eq!(count.load(Ordering::Relaxed), 0);
}

#[test]
fn something_wrong_to_do_has_its_line() {
    for (answer, lines) in [
        ("do: [{ sing: 1 }]", [3]),
        ("keys: ['F9']", [3]),
        ("phones: {buttons: 'A'}", [3]),
        ("wake: 'soon'", [3]),
        ("remember: 'a'.repeat(70000)", [3]),
    ] {
        let text = format!("function hear() {{\n  return {{ parts: [],\n{answer}\n}}; }}");
        let mistake = mistake_of(&text);
        assert!(matches!(mistake.miss, Miss::Wrong(_)), "{mistake:?}");
        assert_eq!(mistake.lines, lines, "{answer}");
    }
}

/// Four seconds with a beat each half a second, and two lines.
fn short_song() -> Song {
    song_of(4000, &[(1000, "la"), (2100, "lala")])
}

/// So many milliseconds with a beat each half a second, and these lines.
fn song_of(length: u16, lines: &[(u64, &str)]) -> Song {
    // A tick is a millisecond.
    let [high, low] = [0x80 | (length >> 7) as u8, (length & 0x7F) as u8];
    let track = [
        &[0, 0x90, 60, 100][..],
        &[high, low, 0x80, 60, 0],
        &[0, 0xFF, 0x2F, 0],
    ]
    .concat();
    let head = b"MThd\0\0\0\x06\0\0\0\x01\x01\xF4MTrk";
    let file = [&head[..], &(track.len() as u32).to_be_bytes(), &track].concat();
    let line = |&(at, text): &(u64, &str)| LyricLine::new([(ms(at), text)]).unwrap();
    Song {
        title: "A song".to_owned(),
        lyrics: lines.iter().map(line).collect(),
        music: Music::from_midi(&file).unwrap(),
    }
}

fn checked(text: &str) -> Checked {
    Checked {
        source: source(text),
        images: Arc::new([]),
        has_lyrics: true,
        settings: Map::new(),
        bearable: 0.035,
        below: [0.; 3],
    }
}

fn check_of(text: &str) -> Result<Measured, Failed> {
    check(&checked(text), &short_song(), &patient())
}

fn used(measured: &Measured, limit: Limit) -> f32 {
    let one = measured.used.iter().find(|one| one.limit == limit);
    one.unwrap().used
}

#[test]
fn the_check_plays_the_whole_song() {
    // It answers with an error that has all that it heard of the last song.
    let text = "let all = [];
        function hear(event) {
            if (event.what === 'start') all = [Math.round(event.width)];
            else all.push(event.at + event.what[0] + (event.beat ?? event.line ?? event.points ?? event.count));
            if (event.what === 'end') throw all.join(' ');
        }";
    // Each width begins with a song of its own, and the points end it.
    let failed = check_of(text).unwrap_err();
    let Miss::Threw(heard) = &failed.mistake.miss else {
        panic!("{failed:?}");
    };
    assert_eq!(
        heard,
        "160 0q0 0b0 500b1 1000l0 1000b2 1500b3 2000b0 2100l1 2500b1 "
    );
    assert_eq!(failed.at.unwrap().at, ms(4000));
    // That was cut off. No beat begins when the song is over.
    let last = text.replace("all.join", "all.slice(-3).join");
    assert_eq!(
        check_of(&last).unwrap_err().mistake.miss,
        Miss::Threw("3000b2 3500b3 4000e100".into())
    );
    let every = "function hear(event) { if (event.bar === 1) throw event.every; }";
    assert_eq!(
        check_of(every).unwrap_err().mistake.miss,
        Miss::Threw("500".into())
    );
    let width = |width: u32| {
        let fails = format!(
            "function hear(event) {{ if (Math.round(event.width) === {width}) throw 'here'; }}"
        );
        check_of(&fails).is_err()
    };
    assert_eq!([178, 160, 233, 150].map(width), [true, true, true, false]);
}

/// A script says at the end of the song on a television what it heard of its keys and its time, each with when that was.
fn heard_while_it_waits(answer: &str) -> String {
    let text = format!(
        "let all = [], songs = 0;
        function hear(event) {{
            if (event.what === 'start') {{ all = []; songs++; }}
            if (event.what === 'key' || event.what === 'wake') all.push(event.at + (event.key ?? 'w'));
            if (event.what === 'end' && songs === 3) throw all.join(' ');
            {answer}
        }}"
    );
    match check_of(&text).unwrap_err().mistake.miss {
        Miss::Threw(heard) => heard,
        other => panic!("{other:?}"),
    }
}

/// The app looks each 33 milliseconds.
#[test]
fn the_check_presses_each_key_once_and_wakes_the_script() {
    let keys = heard_while_it_waits("return { keys: ['F1', 'F3'] };");
    assert_eq!(keys, "0F1 1023F3");
    // Only what it wants last counts.
    let other = "if (event.what === 'start') return { keys: ['F1'] };
        if (event.what === 'line') return { keys: ['F2'] };";
    assert_eq!(heard_while_it_waits(other), "0F1 1023F2");
    let wakes = heard_while_it_waits(
        "if (event.what === 'start' || event.what === 'wake') return { wake: 1500 };",
    );
    assert_eq!(wakes, "1518w 3036w");
    assert_eq!(heard_while_it_waits(""), "");
}

/// What guests send is as long as it can be, so that a script that does not cut it is found.
#[test]
fn the_check_sends_what_guests_can_send_once() {
    let text = |ends: &str| {
        format!(
            "let all = [], songs = 0;
            function hear(event) {{
                if (event.what === 'start') {{ all = []; songs++; }}
                if (event.what === 'key') all.push(event.at + event.key);
                if (event.what === 'phone') all.push([event.at, event.button, event.text.length, event.name.length].join());
                if (event.what === 'end' && songs === 3) throw all.join(' ');
                {ends}
            }}"
        )
    };
    let heard = |ends: &str| check_of(&text(ends)).unwrap_err().mistake.miss;
    let all = "return { keys: ['F1'], phones: { buttons: ['A', 'B'], write: true } };";
    let expected = "0F1 1023,A,0,40 2046,B,0,40 3069,,80,40";
    assert_eq!(heard(all), Miss::Threw(expected.into()));
    let buttons = "if (event.what === 'start') return { phones: { buttons: ['A'] } };";
    assert_eq!(heard(buttons), Miss::Threw("0,A,0,40".into()));
    let draws = "function hear(event) {
        const text = event.what === 'phone' ? event.name + event.text : 'a';
        return { parts: [{ name: 'a', shapes: [{ text, at: [0, 0] }] }], phones: { write: true } };
    }";
    let failed = check_of(draws).unwrap_err();
    assert!(matches!(failed.at.unwrap().what, What::Phone { .. }));
}

/// The clock of the app goes on from one song to the next.
#[test]
fn the_time_of_the_app_never_goes_back_in_the_check() {
    let text = "let last = 0, songs = 0;
        function hear(event) {
            if (event.what === 'start') songs++;
            if (event.now < last) throw 'back';
            last = event.now;
            if (event.what === 'end' && songs === 3) throw String(event.now);
        }";
    let miss = check_of(text).unwrap_err().mistake.miss;
    assert_eq!(miss, Miss::Threw("12000".into()));
}

#[test]
fn a_line_in_the_check_has_the_time_of_each_piece() {
    let text =
        "function hear(event) { if (event.what === 'line') throw JSON.stringify(event.times); }";
    let mut song = song_of(4000, &[]);
    song.lyrics = vec![LyricLine::new([(ms(1000), "la "), (ms(1400), "lala")]).unwrap()];
    let failed = check(&checked(text), &song, &patient()).unwrap_err();
    let times = r#"[[1000,"la "],[1400,"lala"]]"#;
    assert_eq!(failed.mistake.miss, Miss::Threw(times.to_owned()));
}

#[test]
fn the_check_measures_the_screen_while_the_song_plays() {
    let only_on_a_television = "let width;
        function hear(event) {
            width = event.width ?? width;
            const shapes = Math.round(width) === 178 ? [{ rect: [0, 0, 1000, 100] }] : [];
            return { parts: [{ name: 'a', shapes }] };
        }";
    let measured = check_of(only_on_a_television).unwrap();
    assert!(used(&measured, Limit::Covered) >= 1.);
}

#[test]
fn the_check_measures_how_far_each_limit_is() {
    let text = "function hear(event) {
        if (event.what === 'line') return { parts: [{ name: 'a' }] };
        return { part: 1, parts: [
            { name: 'a', shapes: [{ rect: [0, 0, 1000, 100] }, { path: [[0, 0], [9, 0], [0, 9]] }] },
            { name: 'b', shapes: [{ text: 'four', at: [50, 50] }] },
        ] };
    }";
    let measured = check_of(text).unwrap();
    for (limit, most) in [
        (Limit::Parts, 2.),
        (Limit::Shapes, 3.),
        (Limit::Points, 3.),
        (Limit::Letters, 4.),
        (Limit::Start, 0.),
        (Limit::Answer, 0.),
    ] {
        assert_eq!(used(&measured, limit), most, "{limit:?}");
    }
    let covered = used(&measured, Limit::Covered);
    assert!((1.0..1.1).contains(&covered), "{covered}");
    let size = used(&measured, Limit::AnswerSize);
    assert!((0.2..0.5).contains(&size), "{size} KB");
    let memory = used(&measured, Limit::Memory);
    assert!((1. ..10.).contains(&memory), "{memory} MB");
    assert!(measured.fits());
    let unknown: Vec<_> = measured.unknown.iter().map(|one| &*one.word).collect();
    assert_eq!(unknown, ["part"]);
}

#[test]
fn the_check_sees_what_takes_too_much_time() {
    // Each look at the clock is a fifth of a millisecond.
    let slow = |what: &str| {
        let text = format!(
            "function hear(event) {{ if (event.what === '{what}') for (let i = 0; i < 8e3; i++); }}"
        );
        check(&checked(&text), &short_song(), &quick())
    };
    let measured = slow("nothing").unwrap();
    assert!(used(&measured, Limit::Start) > 0. && used(&measured, Limit::Answer) > 0.);
    // Each has the time of its own kind, in milliseconds.
    let measured = slow("start").unwrap();
    let [start, answer] = [Limit::Start, Limit::Answer].map(|limit| used(&measured, limit));
    assert!(
        (50.0..500.).contains(&start) && answer < 50.,
        "{start} {answer}"
    );
    let failed = slow("beat").unwrap_err();
    assert_eq!(failed.mistake.miss, Miss::Late);
    assert!(matches!(failed.at.unwrap().what, What::Beat { .. }));
}

/// One over each limit that an answer has.
#[test]
fn the_check_fails_with_an_answer_that_has_too_much() {
    let shapes = |shapes: &str| {
        format!("function hear() {{ return {{ parts: [{{ name: 'a', shapes: {shapes} }}] }}; }}")
    };
    let many = |count: usize, what: &str| {
        shapes(&format!(
            "Array.from({{ length: {count} }}, () => ({what}))"
        ))
    };
    let circle = "{ circle: [1, 1, 0.1] }";
    let text = |letters: usize| format!("{{ text: 'a'.repeat({letters}), at: [1, 1], size: 1 }}");
    let path =
        "{ path: Array.from({ length: 100 }, (_, i) => [i < 50 ? i : 99 - i, i < 50 ? 0 : 1]) }";
    for (fits, over, words) in [
        (many(500, circle), many(501, circle), "500 shapes"),
        (many(50, path), many(51, path), "5000 points"),
        (many(20, &text(100)), many(21, &text(100)), "2000 letters"),
        (
            shapes(&format!("[{}]", text(100))),
            shapes(&format!("[{}]", text(101))),
            "100 letters",
        ),
    ] {
        check_of(&fits).unwrap_or_else(|failed| panic!("{words}: {failed:?}"));
        let failed = check_of(&over).unwrap_err();
        let Miss::Wrong(error) = failed.mistake.miss else {
            panic!("{words}");
        };
        assert!(error.contains(words), "{error}");
    }
    let long = "function hear() { return { more: 'a'.repeat(262144) }; }";
    let Miss::Threw(error) = check_of(long).unwrap_err().mistake.miss else {
        panic!("it is taken");
    };
    assert!(error.contains("too long"), "{error}");
}

#[test]
fn the_check_finds_what_would_not_be_drawn() {
    let covers = |times: usize| {
        let text = format!(
            "function hear() {{ return {{ parts: [{{ name: 'a', shapes: Array.from({{ length: {times} }},
                () => ({{ rect: [0, 0, 1000, 100], color: '#000000' }})) }}] }}; }}"
        );
        check_of(&text).unwrap().fits()
    };
    assert!(covers(10));
    assert!(!covers(11));
}

#[test]
fn the_check_finds_a_flash() {
    let pulse = |size: u32| {
        let text = format!(
            "function hear(event) {{ return {{ parts: [{{ name: 'a', shapes: [{{ rect: [0, 0, {size}, {size}],
                move: {{ alpha: 0, over: 120, again: 'back' }} }}] }}] }}; }}"
        );
        check_of(&text).unwrap()
    };
    let flashes = pulse(200);
    assert!(!flashes.fits());
    // Each that is told is another one for a person.
    assert!((1..=4).contains(&flashes.held.len()), "{:?}", flashes.held);
    let apart = flashes
        .held
        .windows(2)
        .all(|two| two[1] - two[0] > ms(1000));
    assert!(apart && flashes.held[0] < ms(1000), "{:?}", flashes.held);
    assert!(pulse(10).fits());
    // The same inside of a group, and one that only changes with the events.
    let hidden = "function hear() { return { parts: [{ name: 'a', shapes: [{ group: [{ rect: [0, 0, 200, 200],
        move: { alpha: 0, over: 120, again: 'back' } }] }] }] }; }";
    assert!(!check_of(hidden).unwrap().fits());
}

#[test]
fn the_check_says_how_dark_it_gets_behind_the_words() {
    let shade_of = |rect: [u32; 4], color: &str| {
        let text = format!(
            "function hear() {{ return {{ lyrics: {{ y: 42, size: 0.8 }}, parts: [{{ name: 'a',
                shapes: [{{ rect: {rect:?}, color: '{color}' }}] }}] }}; }}"
        );
        let measured = check_of(&text).unwrap();
        assert!(measured.fits());
        measured.shade
    };
    let shade = |y: u32, color: &str| shade_of([0, y, 500, 5], color);
    let bright = shade(60, "#e8dcb0");
    assert!((0.7..1.).contains(&bright), "{bright}");
    // The colour that the page for an AI helper gives for this place.
    assert_eq!(shade(60, "#2c3050"), 0.);
    // The line that is sung, and the one before it.
    assert_eq!([shade(34, "#e8dcb0"), shade(42, "#e8dcb0")], [bright; 2]);
    // Above and below the words.
    assert_eq!([shade(20, "#e8dcb0"), shade(76, "#e8dcb0")], [0., 0.]);
    // At their left and right.
    let beside = [[0, 60, 12, 5], [166, 60, 12, 5]];
    assert_eq!(beside.map(|rect| shade_of(rect, "#e8dcb0")), [0., 0.]);
}

#[test]
fn the_check_looks_at_each_picture_of_a_song() {
    let colors = |lines: &[(u64, &str)]| {
        let text = "function hear(event) {
            if (event.what === 'line')
                return { parts: [{ name: 'a', shapes: [{ rect: [0, 0, 500, 100], color: event.text }] }] };
        }";
        check(&checked(text), &song_of(4000, lines), &patient()).unwrap()
    };
    let only_gray = colors(&[(1000, "#808080")]);
    assert!(only_gray.fits() && only_gray.shade > 0.5, "{only_gray:?}");
    // The white one comes too soon after the gray one. It has to wait, and then it is there.
    let quick = colors(&[(1000, "#808080"), (1100, "#000000"), (1200, "#ffffff")]);
    assert_eq!(quick.held.len(), 1, "{quick:?}");
    assert!(quick.shade > only_gray.shade + 0.1, "{quick:?}");
}

/// The app makes it dark behind the title. What flashes there is only seen when the title is gone.
#[test]
fn the_check_knows_when_the_title_is_there() {
    let text = "function hear() { return { parts: [{ name: 'a', shapes: [{ rect: [20, 0, 138, 20],
        move: { alpha: 0, over: 120, again: 'back' } }] }] }; }";
    let held = |length| {
        let measured = check(&checked(text), &song_of(length, &[]), &patient());
        measured.unwrap().held
    };
    assert_eq!(held(4000), []);
    let later = held(8000);
    assert!(
        later.first().is_some_and(|first| *first > ms(5000)),
        "{later:?}"
    );
}

#[test]
fn a_picture_moves_when_one_of_its_shapes_does() {
    let moves = |shape: Value| {
        let picture = json!({"parts": [{"name": "a", "shapes": [{"circle": [1, 1, 1]}, shape]}]});
        pictures::read(&picture).unwrap().moves()
    };
    let moving = json!({"circle": [1, 1, 1], "move": {"alpha": 0, "over": 120, "again": true}});
    assert!(moves(moving.clone()));
    assert!(moves(json!({"group": [moving]})));
    assert!(!moves(json!({"circle": [1, 1, 1]})));
    assert!(!moves(json!({"group": [{"circle": [1, 1, 1]}]})));
}

fn waiting() -> Waiting {
    Waiting {
        id: 7,
        title: "Moon".to_owned(),
        artist: String::new(),
        singer: "Nan".to_owned(),
        own: true,
    }
}

fn found() -> Found {
    Found {
        song: 3,
        title: "Moon".to_owned(),
        artist: String::new(),
    }
}

/// What an event says is on the list, and nothing else is.
#[test]
fn the_list_has_the_words_of_each_event() {
    let all = [
        begin(true),
        line(0),
        beat(0),
        happens(0, What::Tune(Tuning::default())),
        happens(0, What::Pause),
        happens(0, What::Play),
        ends(1, 0),
        happens(
            0,
            What::Queue {
                songs: vec![waiting()],
                count: 1,
            },
        ),
        happens(
            0,
            What::Found {
                search: "a".to_owned(),
                songs: vec![found()],
            },
        ),
        key("F1"),
        happens(
            0,
            What::Phone {
                button: "A".to_owned(),
                text: String::new(),
                name: "Nan".to_owned(),
            },
        ),
        happens(0, What::Wake),
        happens(
            0,
            What::Voice {
                loud: 0.5,
                high: None,
            },
        ),
        happens(
            0,
            What::Refused {
                act: "add",
                why: Why::Full,
            },
        ),
    ];
    assert_eq!(all.len(), EVENTS.len());
    for (event, thing) in all.iter().zip(EVENTS) {
        let mut said: Value = serde_json::from_str(&event.to_json()).unwrap();
        let what = said.as_object_mut().unwrap().remove("what").unwrap();
        assert_eq!(what, thing.name);
        assert_eq!(event.what.name(), thing.name);
        has_the_words_of(&said, thing);
    }
    has_the_words_of(&json!(waiting()), &WAITING);
    has_the_words_of(&json!(found()), &FOUND);
    // Each reason is among those that the list names.
    let names: Vec<_> = [Why::Person, Why::Many, Why::Full, Why::Gone, Why::Now]
        .map(|why| json!(why))
        .to_vec();
    let refused = EVENTS.last().unwrap().words.last().unwrap();
    let Kind::OneOf(listed) = refused.kind else {
        panic!("it is one of some");
    };
    assert_eq!(names, listed);
}

fn has_the_words_of(said: &Value, thing: &Thing) {
    let mut names: Vec<_> = thing.words.iter().map(|word| word.name).collect();
    names.sort_unstable();
    // With all crates in one build, an object keeps the order of its text.
    let mut all: Vec<_> = said.as_object().unwrap().keys().collect();
    all.sort_unstable();
    assert_eq!(all, names, "{}", thing.name);
    for word in thing.words {
        let value = &said[word.name];
        let fits = match word.kind {
            Kind::Text | Kind::OneOf(_) => value.is_string(),
            Kind::Settings => value.is_object(),
            Kind::Switch => value.is_boolean(),
            Kind::Pieces | Kind::Waiting | Kind::Found => value.is_array(),
            Kind::ToldOrNull => value.is_number() || value.is_null(),
            Kind::Any => true,
            _ => value.is_number(),
        };
        assert!(fits, "{} of {}", word.name, thing.name);
    }
}

/// An answer that says every word of a thing, each with something that fits.
fn example(thing: &Thing) -> Value {
    let words = thing.words.iter().map(|word| {
        let value = match &word.kind {
            Kind::Number(number) => json!(number.to),
            Kind::Text if word.name == "image" => json!("cat.png"),
            Kind::Text if word.name == "sound" => json!("cat.wav"),
            Kind::Text => json!("a"),
            Kind::Place(numbers) => json!(vec![1; numbers.len()]),
            Kind::Path => json!([[0, 0], [1, 0], [0, 1]]),
            Kind::Color => json!("#ffffff"),
            Kind::Again => json!("back"),
            Kind::One(thing) => example(thing),
            Kind::Shapes => json!([{"circle": [1, 1, 1]}]),
            Kind::Parts => json!([example(&PART)]),
            Kind::Told => json!(1000),
            Kind::Switch => json!(true),
            Kind::Any => json!({"a": 1}),
            Kind::Keys => json!(["F1", "F8"]),
            Kind::Buttons => json!(["A", "B"]),
            Kind::Acts => ACTS.iter().take(8).map(example).collect(),
            Kind::ToldOrNull
            | Kind::OneOf(_)
            | Kind::Settings
            | Kind::Pieces
            | Kind::Waiting
            | Kind::Found => unreachable!("only events have these"),
        };
        (word.name.to_owned(), value)
    });
    Value::Object(words.collect())
}

/// As the app reads a whole answer.
fn reads(answer: &Value) -> bool {
    let sounds = source("").sounds;
    pictures::read(answer).is_ok() && Asks::read(answer, &sounds).is_ok()
}

/// Every word of the list is one that the app looks at, because something else there is refused.
#[test]
fn the_app_reads_every_word_on_the_list() {
    let in_shape = |shape: Value| json!({"parts": [{"name": "a", "shapes": [shape]}]});
    let with_form = |shape: Value| {
        let mut all = shape;
        all["circle"] = json!([1, 1, 1]);
        in_shape(all)
    };
    type Wrap<'a> = &'a dyn Fn(Value) -> Value;
    let mut all: Vec<(&Thing, Wrap)> = vec![
        (&PICTURE, &|it| it),
        (&PHONES, &|it| json!({"phones": it})),
        (&LYRICS, &|it| json!({"lyrics": it})),
        (&PART, &|it| json!({"parts": [it]})),
        (&SHAPE, &with_form),
        (
            &MOVE,
            &|it| json!({"parts": [{"name": "a", "shapes": [{"circle": [1, 1, 1], "move": it}]}]}),
        ),
    ];
    all.extend(SHAPES.iter().map(|shape| (shape, &in_shape as Wrap)));
    let in_do = |act: Value| json!({"do": [act]});
    all.extend(ACTS.iter().map(|act| (act, &in_do as Wrap)));
    for (thing, wrap) in all {
        let good = example(thing);
        assert!(reads(&wrap(good.clone())), "{}: {good}", thing.name);
        assert_eq!(words::unknown(&wrap(good.clone())), [], "{}", thing.name);
        for word in thing.words {
            let mut bad = good.clone();
            // An object with a word that nobody knows is fine where one belongs.
            let is_object = matches!(word.kind, Kind::One(_));
            bad[word.name] = if is_object {
                json!(1)
            } else {
                json!({"no": 1})
            };
            let name = word.name;
            // Everything can be remembered.
            let is_any = matches!(word.kind, Kind::Any);
            assert_eq!(reads(&wrap(bad)), is_any, "{name} of {}", thing.name);
            if name == "shapes" {
                // Without them, the part has to be there from before.
                continue;
            }
            let mut without = good.clone();
            without.as_object_mut().unwrap().remove(name);
            let is_taken = reads(&wrap(without));
            assert_eq!(is_taken, !word.is_needed, "{name} of {}", thing.name);
        }
    }
}

/// The other way round: the reader asks for no word that is not on the list.
#[test]
fn the_list_has_every_word_that_the_app_reads() {
    let all = [&PICTURE, &PHONES, &LYRICS, &PART, &SHAPE, &MOVE];
    let all = all.into_iter().chain(SHAPES).chain(ACTS);
    let words = all.flat_map(|thing| thing.words);
    let list: Vec<_> = words.map(|word| word.name).collect();
    let code = [include_str!("../reading.rs"), include_str!("../asks.rs")].concat();
    let asked = code.split("get(\"").skip(1);
    let asked: Vec<_> = asked.filter_map(|rest| rest.split('"').next()).collect();
    assert!(asked.len() >= 8, "{asked:?}");
    for name in asked {
        assert!(list.contains(&name), "{name}");
    }
}

/// The sentences name some limits too.
#[test]
fn the_sentences_of_the_list_have_the_limits() {
    let says = |thing: &Thing, name: &str| {
        let word = thing.words.iter().find(|word| word.name == name);
        word.unwrap().says
    };
    let [_, _, path, text, _, group] = SHAPES else {
        panic!("there are six");
    };
    assert!(says(path, "path").contains(&format!("3 to {} points", reading::MOST_POINTS)));
    assert!(says(text, "text").contains(&format!("{} letters", reading::MOST_LETTERS)));
    assert_eq!(reading::MOST_GROUPS, 4);
    assert!(says(group, "group").contains("four deep"));
    assert!(says(&PICTURE, "do").contains(&format!("Up to {} things", limits::MOST_THINGS)));
    let [count, letters] = [limits::MOST_BUTTONS, limits::MOST_ON_BUTTON];
    let buttons = format!("Up to {count} different names of up to {letters} characters");
    assert!(says(&PHONES, "buttons").contains(&buttons));
    let kilobytes = limits::MOST_REMEMBERED / 1024;
    assert!(says(&PICTURE, "remember").contains(&format!("Up to {kilobytes} KB")));
    assert!(says(&PICTURE, "wake").contains(&format!("from {} to a day", limits::WAKES.start())));
}
