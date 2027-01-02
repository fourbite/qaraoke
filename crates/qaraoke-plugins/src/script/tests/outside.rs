//! A script that runs somewhere else: what it hears, and what it may ask for.

use std::sync::mpsc;

use super::*;

/// Both ends, and how many times there was news.
fn both() -> (Script, Outside, Arc<AtomicUsize>) {
    let news = Arc::new(AtomicUsize::new(0));
    let count = news.clone();
    let tell = move || _ = count.fetch_add(1, Ordering::Relaxed);
    let (script, outside) = Script::outside(tell);
    (script, outside, news)
}

fn next(outside: &Outside) -> Value {
    serde_json::from_str(&outside.next().unwrap()).unwrap()
}

fn acts(script: &Script) -> Vec<Act> {
    script.take_asks().acts
}

const SKIPS: Act = Act::Song(SongAct::Next);

#[test]
fn a_program_hears_the_words_of_a_script() {
    let (script, outside, news) = both();
    script.tell(song(4));
    script.tell(line(1));
    script.tell(beat(1000));
    script.tell(beat(1500));
    let start = next(&outside);
    assert_eq!(
        (&start["what"], &start["number"]),
        (&json!("start"), &json!(4))
    );
    assert_eq!(
        next(&outside),
        json!({"what": "line", "line": 1, "text": "line 1", "at": 1000, "now": 1000,
               "times": [[1000, "line "], [1400, "1"]]})
    );
    // Only the last one of two beats.
    assert!(!script.is_idle());
    assert_eq!(next(&outside)["at"], 1500);
    assert!(script.picture().is_none());
    assert_eq!(news.load(Ordering::Relaxed), 0);
}

#[test]
fn a_program_that_hears_nothing_loses_what_is_too_much() {
    let (script, outside, _) = both();
    for number in 0..40 {
        script.tell(key(&format!("F{number}")));
    }
    script.tell(song(1));
    let heard: Vec<_> = (0..33).map(|_| next(&outside)).collect();
    assert_eq!(heard[31]["key"], "F31");
    assert_eq!(heard[32]["what"], "start");
    // Nothing else was waiting.
    script.tell(beat(500));
    assert_eq!(next(&outside)["what"], "beat");
}

#[test]
fn a_program_asks_for_things_but_not_for_a_picture_or_to_remember() {
    let (script, outside, news) = both();
    let all = json!({
        "do": [{"next": true}, {"say": "hey"}], "keys": ["F1"], "wake": 200,
        "remember": 1, "parts": "no picture", "other": null,
    });
    assert_eq!(outside.take(&all.to_string()), Ok(()));
    assert_eq!(news.load(Ordering::Relaxed), 1);
    let asks = script.take_asks();
    assert_eq!(asks.acts, [SKIPS, Act::Say("hey".to_owned())]);
    assert_eq!((asks.keys.unwrap().len(), asks.wake), (1, Some(ms(200))));
    assert_eq!(asks.remember, None);

    // Nothing to do is no news.
    for text in ["{}", r#"{"remember": 1}"#] {
        assert_eq!(outside.take(text), Ok(()));
    }
    assert_eq!(news.load(Ordering::Relaxed), 1);
    for (text, why) in [
        ("", "this is not JSON"),
        ("{", "this is not JSON"),
        ("[]", "this is not an object"),
        (r#""do""#, "this is not an object"),
        (
            r#"{"do": [{"sound": "horn.wav"}]}"#,
            "the package has no sound horn.wav",
        ),
        (
            r#"{"do": [{"next": true}, {"next": 1}]}"#,
            "next is not true or false",
        ),
    ] {
        assert_eq!(outside.take(text), Err(why.to_owned()), "{text}");
    }
    assert!(script.take_asks().is_empty());
}

#[test]
fn what_a_program_wants_is_never_done_to_the_next_song() {
    let (script, outside, _) = both();
    let skip = r#"{"do": [{"next": true}]}"#;
    script.tell(song(0));
    // It has not heard of the song yet.
    outside.take(skip).unwrap();
    assert_eq!(acts(&script), []);
    next(&outside);
    outside.take(skip).unwrap();
    assert_eq!(acts(&script), [SKIPS]);
    // The app did not take this in time.
    outside.take(skip).unwrap();
    script.tell(song(1));
    assert_eq!(acts(&script), []);

    // This was on its way when the next one came.
    next(&outside);
    let of = |number: Value| {
        let text = json!({"do": [{"next": true}, {"remove": 1}], "number": number});
        outside.take(&text.to_string()).unwrap();
        acts(&script)
    };
    let remove = Act::Queue(QueueAct::Remove(1));
    for other in [json!(0), json!(2), json!("1"), Value::Null] {
        assert_eq!(of(other), std::slice::from_ref(&remove));
    }
    assert_eq!(of(json!(1)), [SKIPS, remove]);
}

#[test]
fn when_one_end_goes_the_other_one_knows() {
    let over = || {
        let (sender, is_over) = mpsc::channel();
        (move || sender.send(()).unwrap(), is_over)
    };
    // The app lets go while the program waits for something to hear.
    let (script, outside, _) = both();
    let (act, is_over) = over();
    outside.when_over(act);
    assert!(is_over.try_recv().is_err());
    let waiting = thread::spawn(move || outside.next().is_none());
    thread::sleep(ms(20));
    drop(script);
    is_over.recv_timeout(PATIENCE).unwrap();
    assert!(waiting.join().unwrap());

    // The program goes.
    for leaves in [Outside::leave, |_: &Outside| ()] {
        let (script, outside, news) = both();
        let (act, is_over) = over();
        outside.when_over(act);
        script.tell(beat(0));
        assert!(!script.is_gone());
        leaves(&outside);
        drop(outside);
        assert!(script.is_gone() && news.load(Ordering::Relaxed) > 0);
        is_over.recv_timeout(PATIENCE).unwrap();
    }

    // It was over before somebody asked.
    let (script, outside, _) = both();
    drop(script);
    let (act, is_over) = over();
    outside.when_over(act);
    is_over.recv_timeout(PATIENCE).unwrap();
    assert!(outside.next().is_none());
}
