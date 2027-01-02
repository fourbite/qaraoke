//! What a script asks for besides a picture.

use super::*;

fn asked(answer: &Value) -> Result<Asks, String> {
    Asks::read(answer, &source("").sounds)
}

/// The one thing that this wants to do.
fn act(act: Value) -> Result<Act, String> {
    asked(&json!({"do": [act]})).map(|mut asks| {
        assert_eq!(asks.acts.len(), 1);
        asks.acts.remove(0)
    })
}

#[track_caller]
fn why<T: std::fmt::Debug>(read: Result<T, String>, expected: &str) {
    let error = read.unwrap_err();
    assert!(error.contains(expected), "{error}");
}

#[test]
fn each_thing_to_do_is_read_and_has_its_name() {
    let all = [
        (json!({"search": "รัก"}), Act::Search("รัก".to_owned())),
        (json!({"say": "Team 1"}), Act::Say("Team 1".to_owned())),
        (json!({"sound": "horn.wav"}), Act::Sound(1)),
        (json!({"add": 7.0}), Act::Queue(QueueAct::Add(7))),
        (
            json!({"move": 7, "to": 2}),
            Act::Queue(QueueAct::Move { id: 7, to: 2 }),
        ),
        (json!({"remove": 0}), Act::Queue(QueueAct::Remove(0))),
        (json!({"pause": true}), Act::Song(SongAct::Pause(true))),
        (json!({"pause": false}), Act::Song(SongAct::Pause(false))),
        (json!({"next": true}), Act::Song(SongAct::Next)),
        (
            json!({"key": -2}),
            Act::Song(SongAct::Tune(TuneAct::Key(-2))),
        ),
        (
            json!({"speed": 90.4}),
            Act::Song(SongAct::Tune(TuneAct::Speed(90))),
        ),
        (
            json!({"place": 30500}),
            Act::Song(SongAct::Place(ms(30_500))),
        ),
        (
            json!({"guide": false}),
            Act::Song(SongAct::Tune(TuneAct::Guide(false))),
        ),
        (
            json!({"load": "https://a.com/b?c=d"}),
            Act::Load(loads("https://a.com/b?c=d", None)),
        ),
    ];
    for (from, expected) in all {
        let names: Vec<_> = from.as_object().unwrap().keys().cloned().collect();
        let read = act(from).unwrap();
        assert_eq!(read, expected);
        assert!(names.iter().any(|name| name == read.name()), "{names:?}");
    }
}

fn loads(address: &str, sends: Option<(Method, &str)>) -> Load {
    Load {
        address: address.to_owned(),
        sends: sends.map(|(method, text)| (method, text.to_owned())),
    }
}

#[test]
fn what_is_sent_goes_with_a_method() {
    let at = "http://lamp.local/on";
    for (from, sends) in [
        (json!({"load": at, "send": "{}"}), (Method::Post, "{}")),
        (
            json!({"load": at, "send": "", "method": "POST"}),
            (Method::Post, ""),
        ),
        (
            json!({"load": at, "send": "ไฟ", "method": "PUT"}),
            (Method::Put, "ไฟ"),
        ),
    ] {
        assert_eq!(act(from), Ok(Act::Load(loads(at, Some(sends)))));
    }
    let longest = "a".repeat(65_536);
    assert!(act(json!({"load": at, "send": longest})).is_ok());
    let address = |length: usize| json!({"load": format!("http://{}", "a".repeat(length - 7))});
    assert!(act(address(2000)).is_ok());
    for (from, expected) in [
        (address(2001), "load is not an address"),
        (
            json!({"load": "http://a.com/a b"}),
            "load is not an address",
        ),
        (json!({"load": "http://a.com/ไฟ"}), "load is not an address"),
        (json!({"load": 1}), "load is not an address"),
        (json!({"load": ""}), "load is not an address"),
        (
            json!({"load": at, "send": format!("{longest}a")}),
            "send is not a text of up to 64 KB",
        ),
        (
            json!({"load": at, "send": {"on": true}}),
            "send is not a text",
        ),
        (
            json!({"load": at, "send": "", "method": "DELETE"}),
            "method is POST or PUT",
        ),
        (
            json!({"load": at, "method": "PUT"}),
            "a method needs something to send",
        ),
    ] {
        why(act(from), expected);
    }
}

/// Each thing in the table of the page is taken as it stands there, and none is missing.
#[test]
fn the_page_has_every_thing_to_do() {
    let page = include_str!("../../../../../docs/plugins.md");
    let rows = page.lines().filter(|row| row.starts_with("| `{"));
    let things = rows.flat_map(|row| {
        let (cell, _) = row[2..].split_once(" |").unwrap();
        cell.split(", `{")
            .map(|one| one.trim_matches(['`', '{', '}']))
    });
    let things: Vec<_> = things.map(|one| format!("{{{one}}}")).collect();
    let text = answers(&format!(
        "if (event.what !== 'start') return {{do: [{}].slice(8 * event.line, 8 * event.line + 8)}};",
        things.join(", ")
    ));
    let script = start(&text, patient());
    tell(&script, [begin(true), line(0)]);
    let mut names = wanted(&script);
    tell(&script, [line(1)]);
    names.extend(wanted(&script));
    assert_eq!(script.end(), None);
    names.dedup();
    let all = "search add move remove pause next key speed place guide say sound load";
    assert_eq!(names.join(" "), all);
}

#[test]
fn a_number_that_goes_too_far_is_cut() {
    let song = |from| match act(from) {
        Ok(Act::Song(act)) => act,
        other => panic!("{other:?}"),
    };
    assert_eq!(song(json!({"key": 1e9})), SongAct::Tune(TuneAct::Key(100)));
    assert_eq!(
        song(json!({"key": -1e9})),
        SongAct::Tune(TuneAct::Key(-100))
    );
    assert_eq!(
        song(json!({"speed": 1e9})),
        SongAct::Tune(TuneAct::Speed(255))
    );
    assert_eq!(song(json!({"speed": -5})), SongAct::Tune(TuneAct::Speed(0)));
    assert_eq!(song(json!({"place": -5})), SongAct::Place(ms(0)));
    assert_eq!(
        song(json!({"place": 1e99})),
        SongAct::Place(ms(100_000_000))
    );
}

#[test]
fn what_cannot_be_done_is_said() {
    for (from, expected) in [
        (json!({"dance": true}), "one of search, add"),
        (json!({"next": true, "key": 1}), "one of search, add"),
        (json!("next"), "a thing to do is not an object"),
        (json!({"next": false}), "next is only true"),
        (json!({"next": 1}), "next is not true or false"),
        (json!({"pause": null}), "pause is not true or false"),
        (json!({"key": "high"}), "key is not a number"),
        (json!({"add": -1}), "add is not a whole number"),
        (json!({"remove": 1.5}), "remove is not a whole number"),
        (json!({"move": 1}), "a move has no to"),
        (json!({"move": 1, "to": "up"}), "to is not a whole number"),
        (
            json!({"sound": "dog.wav"}),
            "the package has no sound dog.wav",
        ),
        (json!({"search": "a\nb"}), "search is not one line"),
        (json!({"search": "a".repeat(101)}), "search is not one line"),
    ] {
        why(act(from), expected);
    }
    why(asked(&json!({"do": {}})), "do is not a list");
    let many = |count| asked(&json!({"do": vec![json!({"next": true}); count]}));
    assert_eq!(many(8).unwrap().acts.len(), 8);
    why(many(9), "more than 8 things to do");
}

#[test]
fn what_is_said_hides_nothing_and_has_an_end() {
    let said = |text: &str| act(json!({"say": text}));
    assert_eq!(said("a\u{202e}b"), Ok(Act::Say("ab".to_owned())));
    assert_eq!(said(&"ก".repeat(90)), Ok(Act::Say("ก".repeat(60))));
}

#[test]
fn it_wakes_ten_times_in_a_second_at_most() {
    let wake = |time: Value| asked(&json!({"wake": time})).map(|asks| asks.wake);
    assert_eq!(wake(json!(2500)), Ok(Some(ms(2500))));
    assert_eq!(wake(json!(99)), Ok(Some(ms(100))));
    assert_eq!(wake(json!(-1)), Ok(Some(ms(100))));
    assert_eq!(wake(json!(1e99)), Ok(Some(ms(86_400_000))));
    why(wake(Value::Null), "wake is not a number");
}

#[test]
fn only_the_eight_free_keys_can_be_asked_for() {
    let keys = |names: &[&str]| {
        asked(&json!({"keys": names})).map(|asks| {
            let keys = asks.keys.unwrap().into_iter();
            keys.map(FreeKey::name).collect::<Vec<_>>()
        })
    };
    let all = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8"];
    assert_eq!(keys(&all).unwrap(), all);
    assert_eq!(keys(&["f3"]).unwrap(), ["F3"]);
    assert_eq!(keys(&[]).unwrap(), Vec::<String>::new());
    for other in ["F0", "F9", "F11", "F", "1", "right", "enter", "cmd-f1", ""] {
        why(keys(&[other]), "some of F1 to F8");
    }
    why(keys(&["F1", "f1"]), "some of F1 to F8");
    why(asked(&json!({"keys": "F1"})), "keys is not a list");
}

#[test]
fn it_remembers_64_kb() {
    // With the two marks around the text.
    let of = |length: usize| json!({"remember": "x".repeat(length - 2)});
    let fits = of(65_536);
    assert_eq!(
        asked(&fits).unwrap().remember.as_ref(),
        fits.get("remember")
    );
    why(asked(&of(65_537)), "more than 64 KB");
    let nothing = asked(&json!({"remember": null})).unwrap();
    assert_eq!(nothing.remember, Some(Value::Null));
    assert!(!nothing.is_empty() && asked(&json!({})).unwrap().is_empty());
}

#[test]
fn a_later_answer_keeps_what_it_does_not_say() {
    let mut asks = asked(&json!({
        "do": [{"next": true}], "wake": 500, "keys": ["F1"], "remember": 1,
    }))
    .unwrap();
    let before = asks.clone();
    asks.add(Asks::default());
    assert_eq!(asks, before);
    let later = json!({"do": [{"add": 1}], "wake": 900, "keys": [], "remember": 2});
    asks.add(asked(&later).unwrap());
    let names: Vec<_> = asks.acts.iter().map(Act::name).collect();
    assert_eq!(names, ["next", "add"]);
    assert_eq!(asks.wake, Some(ms(900)));
    assert_eq!(asks.keys, Some(Vec::new()));
    assert_eq!(asks.remember, Some(json!(2)));
    // Nobody takes them.
    (0..100).for_each(|_| asks.add(asked(&later).unwrap()));
    assert_eq!(asks.acts.len(), 32);
}

/// Says all that it hears with this, as it does for each event.
fn answers(answer: &str) -> String {
    format!("function hear(event) {{ {answer} }}")
}

/// The names of what it wants to do since the last look.
fn wanted(script: &Script) -> Vec<&'static str> {
    script.take_asks().acts.iter().map(Act::name).collect()
}

#[test]
fn the_app_takes_what_it_asks_for_once() {
    let text = answers(
        "if (event.what === 'start') return {do: [{search: 'a'}], keys: ['F2'], wake: 300, remember: {a: 1}};",
    );
    let script = start(&text, patient());
    tell(&script, [begin(true), beat(0)]);
    let asks = script.take_asks();
    assert_eq!(asks.acts, [Act::Search("a".to_owned())]);
    assert_eq!(asks.keys, Some(vec![FreeKey::named("F2").unwrap()]));
    assert_eq!(asks.wake, Some(ms(300)));
    assert_eq!(asks.remember, Some(json!({"a": 1.0})));
    assert!(script.take_asks().is_empty());
}

#[test]
fn a_start_that_comes_again_does_nothing_twice() {
    let text = answers(
        "if (event.key === 'bad') throw new Error();
         return {do: [{say: event.what}], wake: 200};",
    );
    let script = start(&text, patient());
    tell(&script, [begin(true), line(0)]);
    assert_eq!(wanted(&script), ["say", "say"]);
    // The window has another shape, and then both are told again after a miss.
    for event in [begin(false), key("bad")] {
        tell(&script, [event]);
        let asks = script.take_asks();
        assert_eq!(asks.acts, []);
        assert_eq!(asks.wake, Some(ms(200)));
    }
    tell(&script, [line(1)]);
    assert_eq!(wanted(&script), ["say"]);
}

#[test]
fn what_got_lost_with_a_miss_is_done_once_when_it_is_told_again() {
    let text = "let count = {};
        function hear(event) {
            count[event.what] = (count[event.what] ?? 0) + 1;
            if (count[event.what] === 1) throw new Error();
            return {do: [{say: event.what}]};
        }";
    let script = start(text, patient());
    tell(&script, [begin(true)]);
    assert_eq!(script.take_asks().acts, [Act::Say("start".to_owned())]);
    // The start is told again too, and has acted already.
    tell(&script, [line(0)]);
    assert_eq!(script.take_asks().acts, [Act::Say("line".to_owned())]);
    // One without an answer has nothing left to do either.
    let quiet = answers("if (event.now > 0) return {do: [{say: event.what}]};");
    let script = start(&quiet, patient());
    tell(&script, [begin(true), beat(500)]);
    assert_eq!(wanted(&script), ["say"]);
    tell(
        &script,
        [Event {
            now: ms(500),
            ..begin(false)
        }],
    );
    assert!(wanted(&script).is_empty());
}

#[test]
fn nothing_is_done_to_the_song_after_the_one_it_was_for() {
    let text = answers(
        "if (event.what === 'key') return {do: [{next: true}, {key: 1}, {say: 'a'}, {add: 1}]};",
    );
    let hold = Hold::default();
    let count = Arc::new(AtomicUsize::new(0));
    let news = count.clone();
    let count_up = move || _ = news.fetch_add(1, Ordering::Relaxed);
    let script = Script::start(source(&text), hold.clock(), count_up);
    tell(&script, [begin(true), key("c")]);
    assert_eq!(wanted(&script), ["next", "key", "say", "add"]);
    // The next song begins while it still answers.
    hold.while_it_works_on(&script, key("a"), || script.tell(begin(true)));
    assert_eq!(wanted(&script), ["say", "add"]);
    // What is for the party is news also without a picture.
    assert_eq!(count.load(Ordering::Relaxed), 2);
    // And here it has answered, and nobody has looked yet.
    tell(&script, [key("a")]);
    script.tell(begin(true));
    assert_eq!(wanted(&script), ["say", "add"]);
}

#[test]
fn what_it_remembers_comes_again_after_a_miss() {
    let text = "let said = [];
        function hear(event) {
            if (event.key === 'bad') throw new Error();
            if (event.what === 'start') said.push(event.remembered + ' ' + event.now);
            const parts = [{name: 'a', shapes: [{text: said.join(','), at: [0, 0]}]}];
            return event.key === 'keep' ? {parts, remember: 5} : {parts};
        }";
    let script = start(text, patient());
    tell(&script, [begin(true), beat(700), key("keep"), beat(900)]);
    tell(
        &script,
        [Event {
            now: ms(900),
            ..key("bad")
        }],
    );
    // The clock never goes back.
    assert_eq!(texts(&script), ["null 0,5 900"]);
}

/// Nobody has taken what it remembers when the next song is told.
#[test]
fn the_next_song_has_what_it_has_just_remembered() {
    let text = "let points = 0;
        function hear(event) {
            if (event.what === 'start') points = event.remembered ?? 0;
            if (event.what === 'key' || event.what === 'end') points += 1;
            const parts = [{name: 'a', shapes: [{text: 'has ' + points, at: [0, 0]}]}];
            return {parts, remember: points};
        }";
    for before in [key("a"), ends(None, 0)] {
        let hold = Hold::default();
        let script = start(text, hold.clock());
        tell(&script, [begin(true)]);
        hold.while_it_works_on(&script, before, || script.tell(begin(true)));
        assert_eq!(texts(&script), ["has 1"]);
        assert_eq!(script.take_asks().remember, Some(json!(1.0)));
    }
}

#[test]
fn only_the_last_of_these_waits_and_none_gets_lost() {
    let hold = Hold::default();
    let script = start(LISTENS, hold.clock());
    tell(&script, [begin(true)]);
    let queue = |count| What::Queue {
        songs: Vec::new(),
        count,
    };
    let voice = What::Voice {
        loud: 0.5,
        high: Some(60.),
    };
    hold.while_it_works_on(&script, key("a"), || {
        // So many that there is no room for more.
        (0..MOST_WAITING).for_each(|_| script.tell(key("")));
        let party = [queue(1), What::Wake, What::Pause, What::Play];
        let again = [What::Tune(Tuning::default()), queue(2), What::Wake];
        for what in party.into_iter().chain(again) {
            script.tell(happens(0, what));
        }
        script.tell(ends(None, 2));
        // These can go.
        script.tell(happens(0, voice.clone()));
        script.tell(beat(0));
    });
    assert_eq!(texts(&script), ["key key key play tune queue wake end"]);
    hold.while_it_works_on(&script, key("b"), || {
        script.tell(happens(0, voice.clone()));
        script.tell(happens(0, What::Play));
        script.tell(happens(0, What::Pause));
        script.tell(happens(0, voice.clone()));
    });
    let heard = texts(&script).remove(0);
    assert!(heard.ends_with("end keyb pause voice"), "{heard}");
}

#[test]
fn the_party_is_told_in_plain_words() {
    let song = |own| Waiting {
        id: 4,
        title: "เพลง".to_owned(),
        artist: String::new(),
        singer: "นก".to_owned(),
        own,
    };
    let found = Found {
        song: 9,
        title: "รัก".to_owned(),
        artist: "วง".to_owned(),
    };
    for (what, expected) in [
        (What::Pause, json!({"what": "pause"})),
        (What::Play, json!({"what": "play"})),
        (What::Wake, json!({"what": "wake"})),
        (
            What::Tune(Tuning {
                key: -3,
                speed: 90,
                guide: false,
            }),
            json!({"what": "tune", "key": -3, "speed": 90, "guide": false}),
        ),
        (
            What::Queue {
                songs: vec![song(true)],
                count: 70,
            },
            json!({"what": "queue", "count": 70, "songs": [
                {"id": 4, "title": "เพลง", "artist": "", "singer": "นก", "own": true},
            ]}),
        ),
        (
            What::Found {
                search: "รัก".to_owned(),
                songs: vec![found],
            },
            json!({"what": "found", "search": "รัก", "songs": [{"song": 9, "title": "รัก", "artist": "วง"}]}),
        ),
        (
            What::Voice {
                loud: 0.5,
                high: Some(60.5),
            },
            json!({"what": "voice", "loud": 0.5, "high": 60.5}),
        ),
        (
            What::Voice {
                loud: 0.,
                high: None,
            },
            json!({"what": "voice", "loud": 0.0, "high": null}),
        ),
        (
            What::Loaded {
                load: "https://a.com".to_owned(),
                status: 404,
                text: "ไม่มี".to_owned(),
            },
            json!({"what": "loaded", "load": "https://a.com", "status": 404, "text": "ไม่มี"}),
        ),
        (
            What::Refused {
                act: "load",
                why: Why::Failed,
                load: Some("https://a.com".to_owned()),
            },
            json!({"what": "refused", "do": "load", "why": "failed", "load": "https://a.com"}),
        ),
        (
            What::Refused {
                act: "key",
                why: Why::Person,
                load: None,
            },
            json!({"what": "refused", "do": "key", "why": "person"}),
        ),
    ] {
        let mut heard: Value = serde_json::from_str(&happens(1, what).to_json()).unwrap();
        let common = ["at", "now"].map(|name| heard.as_object_mut().unwrap().remove(name));
        assert_eq!(common, [Some(json!(1)), Some(json!(1))]);
        assert_eq!(heard, expected);
    }
    for (why, code) in [
        (Why::Person, "person"),
        (Why::Many, "many"),
        (Why::Full, "full"),
        (Why::Gone, "gone"),
        (Why::Now, "now"),
        (Why::Place, "place"),
        (Why::Failed, "failed"),
    ] {
        let what = What::Refused {
            act: "key",
            why,
            load: None,
        };
        let heard: Value = serde_json::from_str(&happens(0, what).to_json()).unwrap();
        assert_eq!((&heard["do"], &heard["why"]), (&json!("key"), &json!(code)));
    }
}

fn loaded(now: u64, text: &str) -> Event {
    let (load, text) = ("https://a.com".to_owned(), text.to_owned());
    happens(
        now,
        What::Loaded {
            load,
            status: 200,
            text,
        },
    )
}

#[test]
fn what_was_loaded_waits_for_everything_else_and_never_gets_lost() {
    let listens = "const heard = [];
        function hear(event) {
            heard.push((event.text ?? event.why ?? event.what) + event.now);
            return {parts: [{name: 'a', shapes: [{text: heard.slice(-6).join(' '), at: [0, 0]}]}]};
        }";
    let hold = Hold::default();
    let script = start(listens, hold.clock());
    tell(&script, [begin(true)]);
    let refused = What::Refused {
        act: "load",
        why: Why::Failed,
        load: Some("https://a.com".to_owned()),
    };
    hold.while_it_works_on(&script, key("a"), || {
        script.tell(loaded(100, "one"));
        script.tell(loaded(200, "two"));
        script.tell(happens(300, What::Wake));
    });
    // And the clock never goes back.
    assert_eq!(texts(&script), ["start0 key0 wake300 one300 two300"]);
    // The next song begins before it is heard, and it belongs to that one then.
    hold.while_it_works_on(&script, key("a"), || {
        script.tell(loaded(0, "three"));
        script.tell(begin(true));
    });
    let heard = texts(&script).remove(0);
    assert!(heard.ends_with(" key0 start0 three0"), "{heard}");
    let hold = Hold::default();
    let script = start(listens, hold.clock());
    tell(&script, [begin(true)]);
    hold.while_it_works_on(&script, key("a"), || {
        (0..MOST_WAITING).for_each(|_| script.tell(happens(0, What::Wake)));
        (0..MOST_WAITING).for_each(|_| script.tell(key("")));
        script.tell(loaded(0, "last"));
        script.tell(happens(0, refused.clone()));
    });
    let heard = texts(&script).remove(0);
    assert!(heard.ends_with(" failed0 last0"), "{heard}");
}

#[test]
fn what_was_loaded_has_the_time_of_a_start() {
    for event in [begin(true), begin(false), loaded(0, "")] {
        assert_eq!(time_for(&event.what), ms(500));
    }
    for event in [line(0), beat(0), key("a")] {
        assert_eq!(time_for(&event.what), ms(50));
    }
}

/// In real time, on the slowest computer that runs the tests.
#[test]
fn the_longest_answer_from_the_network_arrives() {
    let reads = answers("if (event.text) return {do: [{say: 'read ' + event.text.length}]};");
    let script = start(&reads, Clock::default());
    tell(&script, [begin(true), loaded(0, &"a".repeat(1024 * 1024))]);
    let read = Act::Say("read 1048576".to_owned());
    assert_eq!(script.take_asks().acts, [read], "{:?}", script.end());
}
