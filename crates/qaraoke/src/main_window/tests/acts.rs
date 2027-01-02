//! What scripts hear of the party and do there, in the whole app. Time is the one of the test.

use qaraoke_plugins::script::Act;
use serde_json::{Value, json};

use super::{new_year::at, offers::idle_at, own_songs::with_saved_song, score::tunes, *};
use crate::{
    plugins::tests::{ready_script, wav},
    scripts::{Ready, Scripts},
};

/// Does this for each of the free keys, as a script writes it, and writes down all that it hears but the beats. `F8` forgets that.
fn helper(answers: &str) -> String {
    format!(
        "let heard = [];
         const answers = {{{answers}}};
         const keys = ['F1', 'F2', 'F3', 'F4', 'F5', 'F6', 'F7', 'F8'];
         function hear(event) {{
             if (event.what === 'beat') return;
             const {{now, at, ...rest}} = event;
             if (event.key === 'F8') heard = [];
             else heard.push(JSON.stringify(rest));
             const text = heard.join('\\n').slice(-1900);
             const shapes = (text.match(/[^]{{1,90}}/gu) ?? []).map((text) =>
                 ({{text: text.replaceAll('\\n', '|'), at: [0, -50]}}));
             const answer = event.what === 'key' ? answers[event.key] : answers[event.what];
             const more = typeof answer === 'function' ? answer(event) : answer;
             return {{keys, parts: [{{name: 'heard', shapes}}], ...more}};
         }}"
    )
}

impl Party {
    /// Turns on a script that does this for its keys. It has one sound.
    fn with_helper(folder: Folder, answers: &str) -> Self {
        let mut party = Self::new(folder);
        party.add_helper("a", answers);
        party
    }

    fn add_helper(&mut self, name: &str, answers: &str) {
        self.add_ready(ready_helper(name, answers));
    }

    fn add_ready(&mut self, ready: Ready) {
        self.on_scripts(|scripts, cx| scripts.turn_on(ready, cx));
        self.settle_scripts();
    }

    fn on_scripts<T>(&mut self, act: impl FnOnce(&mut Scripts, &mut Context<Scripts>) -> T) -> T {
        let scripts = self.scripts();
        self.cx.update(|_, cx| scripts.update(cx, act))
    }

    /// Everything that it has heard since it forgot that.
    fn told_to(&mut self, name: &str) -> Vec<Value> {
        let heard = self.heard(name);
        let lines = heard.split('|').filter(|line| !line.is_empty());
        let lines = lines.map(|line| serde_json::from_str(line).unwrap_or(Value::Null));
        lines.collect()
    }

    fn told(&mut self) -> Vec<Value> {
        self.told_to("a")
    }

    /// The last thing of this kind that it has heard.
    fn last(&mut self, what: &str) -> Option<Value> {
        let mut told = self.told();
        told.retain(|event| event["what"] == what);
        told.pop()
    }

    /// Presses a free key, and waits until the script has answered and the app has done what it can.
    fn press_free(&mut self, key: &str) {
        self.press(key);
        self.settle_scripts();
    }

    /// Why the last thing was not done, and forgets all before the next one.
    fn refusal(&mut self) -> Option<String> {
        let refused = self.last("refused");
        self.press_free("f8");
        refused.map(|it| it["why"].as_str().unwrap().to_owned())
    }

    fn tuning(&mut self) -> (i8, u8, bool) {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let settings = window.read(cx).host.read(cx).song_settings().unwrap();
            (settings.key, settings.speed, settings.has_guide_melody)
        })
    }

    /// What the library has for the song that is on.
    fn kept_tuning(&mut self) -> (i8, u8, bool) {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            let path = &host.entry_on().unwrap().path;
            let settings = host.library().unwrap().song_settings(path);
            (settings.key, settings.speed, settings.has_guide_melody)
        })
    }

    /// It looks for these songs, and has them in `found`.
    fn find_all(&mut self) {
        self.press_free("f1");
        self.wait_until(|party| {
            party.cx.run_until_parked_with_frame();
            party.last("found").is_some()
        });
        self.leave_alone(ms(5000));
    }
}

fn ready_helper(name: &str, answers: &str) -> Ready {
    let horn = wav(300, 0.5);
    ready_script(name, "top", &helper(answers), &[("horn.wav", &horn)])
}

/// Looks for all songs with `F1`, and then adds the first ones of them.
const FINDS: &str = "F1: {do: [{search: ''}]},
    found: (event) => { globalThis.songs = event.songs.map((it) => it.song); },
    queue: (event) => { globalThis.own = event.songs.filter((it) => it.own).map((it) => it.id); },";

#[test]
fn a_script_hears_all_about_a_song() {
    let folder = two_songs();
    folder.add_song_with("Stars", "Nok", 60_000, &["la la", "na na"]);
    let mut party = Party::with_helper(folder, "");
    // Also before the first song, so that it can begin something.
    assert_eq!(
        party.told(),
        [json!({"what": "queue", "songs": [], "count": 0})]
    );
    party.press_free("f8");
    party.sing("Stars");
    let start = party.last("start").unwrap();
    for (name, value) in [
        ("title", json!("Stars")),
        ("artist", json!("Nok")),
        ("length", json!(60_000)),
        ("key", json!(0)),
        ("speed", json!(100)),
        ("number", json!(0)),
        ("singer", json!("")),
        ("remembered", Value::Null),
    ] {
        assert_eq!(start[name], value, "{name}");
    }
    let line = json!({"what": "line", "line": 0, "text": "la la", "times": [[500, "la la"]]});
    assert_eq!(party.last("line"), Some(line));
    party.press_free("f8");
    party.press("space");
    party.press("space");
    party.press("up");
    let tune = json!({"what": "tune", "key": 1, "speed": 100, "guide": start["guide"]});
    let told = party.told();
    assert_eq!(told.last(), Some(&tune), "{told:?}");
    let names: Vec<_> = told.iter().map(|it| it["what"].as_str().unwrap()).collect();
    assert!(names.contains(&"play"), "{names:?}");
    party.press("space");
    assert_eq!(party.told().last(), Some(&json!({"what": "pause"})));
    party.press_free("f8");
    // The next one takes its place, and nobody has sung into a microphone.
    party.sing("Moon");
    let told = party.told();
    assert_eq!(told[0], json!({"what": "end", "points": null, "number": 0}));
    assert_eq!(told[1]["number"], 1);
    let ends = |told: &[Value]| told.iter().filter(|it| it["what"] == "end").count();
    party.press_free("f8");
    let player = party.player();
    party
        .cx
        .update(|_, cx| player.update(cx, |player, cx| player.stop(cx)));
    let told = party.told();
    assert_eq!(ends(&told), 1, "{told:?}");
}

#[test]
fn a_script_hears_the_party_while_the_picker_is_there() {
    let mut party = Party::with_helper(four_songs(), "F2: {wake: 1000}");
    party.sing("Moon");
    party.press("escape");
    assert!(!party.is_on_stage());
    party.press_free("f8");
    party.add_to_queue(&["Sun"]);
    let queue = party.last("queue").unwrap();
    assert_eq!(queue["count"], 1);
    let song = &queue["songs"][0];
    assert_eq!(
        (&song["title"], &song["own"]),
        (&json!("Sun"), &json!(false))
    );
    party.press_free("f8");
    party.press_free("f2");
    party.leave_alone(ms(999));
    assert_eq!(party.last("wake"), None);
    party.leave_alone(ms(1));
    assert_eq!(party.last("wake"), Some(json!({"what": "wake"})));
    // The next song starts under the picker too.
    party.press(&command("right"));
    party.wait_for("Sun");
    assert_eq!(party.last("start").unwrap()["title"], "Sun");
}

#[test]
fn a_script_wakes_ten_times_in_a_second_at_most() {
    let wakes = "const times = [];
        function hear(event) {
            if (event.what === 'wake') times.push(event.now);
            const gaps = times.slice(1).map((it, number) => it - times[number]);
            const text = JSON.stringify([times.length, Math.min(...gaps, 1000)]);
            return {wake: 0, parts: [{name: 'a', shapes: [{text, at: [0, 0]}]}]};
        }";
    let mut party = Party::new(two_songs());
    let ready = ready_script("w", "top", wakes, &[]);
    party.add_ready(ready.clone());
    for _ in 0..40 {
        party.leave_alone(ms(25));
        party.settle_scripts();
    }
    let heard: [u64; 2] = serde_json::from_str(&party.heard("w")).unwrap();
    assert!(heard[0] >= 8 && heard[1] >= 100, "{heard:?}");
    // One that is off never wakes again.
    party.on_scripts(|scripts, cx| scripts.turn_off(&ready.hash, cx));
    party.leave_alone(ms(1000));
}

#[test]
fn a_script_finds_a_song_and_looks_after_it_in_the_queue() {
    let answers = format!(
        "{FINDS} F2: () => ({{do: [{{add: songs[0]}}, {{add: songs[1]}}]}}),
         F3: () => ({{do: [{{move: own[1], to: 0}}]}}), F4: () => ({{do: [{{remove: own[0]}}]}}),
         F5: () => ({{do: [{{move: 1e6, to: 0}}]}}), F6: () => ({{do: [{{add: 999}}]}})"
    );
    let folder = four_songs();
    folder.add_song("Aah", "Nok", 60_000);
    let mut party = Party::with_helper(folder, &answers);
    party.sing("Moon");
    party.find_all();
    let found = party.last("found").unwrap();
    assert_eq!(found["search"], "");
    let songs = found["songs"].as_array().unwrap().clone();
    assert_eq!(songs.len(), 5);
    let title = |at: usize| songs[at]["title"].as_str().unwrap().to_owned();
    assert_eq!(songs[0]["artist"], "Nok");
    let path_is_no_secret = party.heard("a").contains(".kar");
    assert!(!path_is_no_secret, "a path is for nobody");
    party.press_free("f2");
    assert_eq!(party.queue(), [title(0), title(1)]);
    let queue = party.last("queue").unwrap();
    assert_eq!(
        (&queue["count"], &queue["songs"][1]["own"]),
        (&json!(2), &json!(true))
    );
    // Nobody sings them so far, whoever was named last.
    assert_eq!(queue["songs"][0]["singer"], "");
    assert_eq!(queue["songs"][0]["artist"], "Nok");
    party.press_free("f3");
    assert_eq!(party.queue(), [title(1), title(0)]);
    party.press_free("f4");
    assert_eq!(party.queue(), [title(0)]);
    assert_eq!(party.refusal(), None);
    for key in ["f5", "f6"] {
        party.press_free(key);
        assert_eq!(party.refusal().as_deref(), Some("gone"), "{key}");
    }
    // The song of somebody else is none of its business.
    let other = "queue: (event) => { globalThis.all = event.songs.map((it) => it.id); },
        F7: () => ({do: [{remove: all[0]}]})";
    party.add_helper("b", other);
    party.press_free("f7");
    let refused = party.told_to("b").pop().unwrap();
    assert_eq!(
        refused,
        json!({"what": "refused", "do": "remove", "why": "gone"})
    );
    assert_eq!(party.queue(), [title(0)]);
}

#[test]
fn three_songs_of_a_script_wait_at_most() {
    let answers = format!(
        "{FINDS} F2: () => ({{do: songs.slice(0, 4).map((song) => ({{add: song}}))}}),
         F3: () => ({{do: [{{add: songs[3]}}]}}), F4: () => ({{do: [{{remove: own[0]}}]}})"
    );
    let mut party = Party::with_helper(four_songs(), &answers);
    party.sing("Moon");
    party.find_all();
    party.press_free("f2");
    assert_eq!(party.queue().len(), 3);
    let refused = json!({"what": "refused", "do": "add", "why": "full"});
    assert_eq!(party.last("refused"), Some(refused));
    party.press_free("f8");
    party.press_free("f4");
    party.press_free("f3");
    assert_eq!(party.refusal(), None);
    assert_eq!(party.queue().len(), 3);
    party.press_free("f3");
    assert_eq!(party.refusal().as_deref(), Some("full"));
}

#[test]
fn a_script_plays_the_song_as_the_keys_do() {
    let answers =
        "F1: {do: [{pause: true}]}, F2: {do: [{pause: false}]}, F3: {do: [{place: 30000}]},
        F4: {do: [{key: 2}, {speed: 90}]}, F5: {do: [{next: true}]}, F6: {do: [{guide: false}]},
        F7: {do: [{key: 99}, {speed: 1}]}";
    let mut party = Party::with_helper(tunes(), answers);
    party.press_free("f8");
    // Without a song there is nothing to change.
    for key in ["f1", "f3", "f4", "f5"] {
        party.press_free(key);
        assert_eq!(party.refusal().as_deref(), Some("gone"), "{key}");
    }
    party.sing("Tune");
    party.leave_alone(ms(5000));
    party.press_free("f1");
    assert!(!party.is_playing());
    party.press_free("f2");
    assert!(party.is_playing());
    party.press_free("f4");
    assert_eq!(party.tuning(), (2, 90, true));
    assert_eq!(party.last("tune").unwrap()["key"], 2);
    // People see what happened, as after a key.
    assert_eq!(party.value_there(), Some(words::speed(90).thai));
    party.press_free("f6");
    assert_eq!(party.tuning(), (2, 90, false));
    assert_eq!(party.last("tune").unwrap()["guide"], false);
    party.press_free("f7");
    let most = (Key::new(99).semitones(), Speed::new(1).percent());
    let (key, speed, _) = party.tuning();
    assert_eq!((key, speed), most);
    assert_eq!(party.refusal(), None);
    // The library never heard of any of it.
    assert_eq!(party.kept_tuning(), (0, 100, true));
    // This song has no melody that somebody could turn off.
    party.sing("Rest");
    party.leave_alone(ms(5000));
    assert_eq!(party.tuning(), (0, 100, true));
    party.press_free("f8");
    party.press_free("f6");
    assert_eq!(party.refusal().as_deref(), Some("gone"));
    party.press_free("f3");
    assert_eq!(party.position(), ms(30_000));
    party.press_free("f5");
    assert_eq!(party.song_on(), None);
}

#[test]
fn a_person_goes_on_from_what_is_heard_and_keeps_only_their_own() {
    let answers = "F1: {do: [{key: 3}, {speed: 80}]}, F2: {do: [{guide: false}]}";
    let mut party = Party::with_helper(tunes(), answers);
    party.sing("Tune");
    party.leave_alone(ms(5000));
    party.press_free("f1");
    party.press("up");
    assert_eq!(party.tuning(), (4, 80, true));
    assert_eq!(party.kept_tuning(), (4, 100, true));
    party.press("tab");
    assert_eq!(party.tuning(), (4, 80, false));
    assert_eq!(party.kept_tuning(), (4, 100, false));
    party.press("shift-right");
    assert_eq!(party.kept_tuning(), (4, 85, false));
    // The same song once more is as people left it.
    party.press("shift-left");
    party.leave_alone(ms(5000));
    party.press_free("f1");
    assert_eq!(party.tuning(), (3, 80, false));
    party.sing("Rest");
    party.sing("Tune");
    assert_eq!(party.tuning(), (4, 80, false));
    party.press("tab");
    party.leave_alone(ms(5000));
    party.press_free("f2");
    party.press("up");
    assert_eq!(party.tuning(), (5, 80, false));
    assert_eq!(party.kept_tuning(), (5, 80, true));
    party.leave_alone(ms(5000));
    party.press_free("f1");
    party.press("tab");
    assert_eq!(party.tuning(), (3, 80, true));
    assert_eq!(party.kept_tuning(), (5, 80, true));
}

#[test]
fn a_person_wins_for_five_seconds() {
    let answers = "F1: {do: [{pause: false}]}, F2: {do: [{key: 2}]}, F3: {do: [{speed: 90}]},
        F4: {do: [{place: 1000}]}, F5: {do: [{guide: false}]}, F6: {do: [{next: true}]}";
    let mut party = Party::with_helper(tunes(), answers);
    party.sing("Tune");
    party.press_free("f8");
    // Enter has started the song just now.
    party.press_free("f6");
    assert_eq!(party.refusal().as_deref(), Some("person"));
    for (by_hand, asked, others) in [
        ("space", "f1", ["f2", "f3"]),
        ("space", "f6", ["f2", "f4"]),
        ("up", "f2", ["f3", "f5"]),
        ("shift-left", "f3", ["f4", "f2"]),
        ("right", "f4", ["f5", "f3"]),
        ("tab", "f5", ["f2", "f3"]),
    ] {
        // So that no script has done much, and no key is from before.
        party.leave_alone(MINUTE);
        party.press(by_hand);
        for other in others {
            party.press_free(other);
            assert_eq!(party.refusal(), None, "{other} after {by_hand}");
        }
        party.leave_alone(ms(4900));
        party.press_free(asked);
        let refused = party.refusal();
        assert_eq!(
            refused.as_deref(),
            Some("person"),
            "{asked} after {by_hand}"
        );
        party.leave_alone(ms(100));
        if asked != "f6" {
            party.press_free(asked);
            assert_eq!(party.refusal(), None, "{asked} long after {by_hand}");
        }
    }
}

const MINUTE: Duration = ms(60_000);

/// It is on its way again while it is still on, and somebody changes the speed just then.
#[test]
fn the_same_song_once_more_starts_as_people_left_it() {
    let mut party = Party::with_helper(tunes(), "F1: {do: [{key: 3}]}");
    party.sing("Tune");
    party.leave_alone(ms(5000));
    party.press_free("f1");
    let player = party.player();
    let key = |party: &mut Party| {
        let (_, _, key) = party.cx.read(|cx| player.read(cx).melody()).unwrap();
        key.semitones()
    };
    assert_eq!(key(&mut party), 3);
    party.on_host(|host, cx| {
        let path = host.entry_on().unwrap().path.clone();
        host.sing(&path, cx);
        host.change_song(|song| song.speed = 95, cx);
    });
    party.wait_until(|party| party.tuning() == (0, 95, true));
    assert_eq!(key(&mut party), 0);
}

#[test]
fn a_person_at_the_queue_wins_too() {
    let answers = format!("{FINDS} F2: () => ({{do: [{{add: songs[0]}}]}})");
    let mut party = Party::with_helper(four_songs(), &answers);
    party.sing("Moon");
    party.press("escape");
    party.find_all();
    party.add_to_queue(&["Sun", "Moon"]);
    party.press_free("f8");
    party.press_free("f2");
    assert_eq!(party.refusal().as_deref(), Some("person"));
    party.press("tab");
    for key in [&command("down"), &command("backspace"), &command("shift-n")] {
        party.leave_alone(MINUTE);
        party.press(key);
        party.press_free("f2");
        assert_eq!(party.refusal().as_deref(), Some("person"), "{key}");
    }
    party.leave_alone(ms(5000));
    party.cx.run_until_parked_with_frame();
    let corner = gpui::point(px(5.), px(300.));
    party.cx.simulate_click(corner, Modifiers::none());
    party.press_free("f2");
    assert_eq!(party.refusal().as_deref(), Some("person"), "a click");
    party.leave_alone(ms(5000));
    party.press_free("f2");
    assert_eq!(party.refusal(), None);
}

/// Asks for something of each kind. Without a song and an entry of its own, only a person is a reason before that.
const ASKS: &str = "F1: {do: [{pause: true}]}, F2: {do: [{move: 1e6, to: 0}]}";

#[test]
fn a_person_in_the_break_wins_too() {
    for by_hand in ["space", "enter"] {
        let mut party = Party::with_helper(four_songs(), ASKS);
        party.end_song_before(&["Star"]);
        party.leave_alone(ms(5000));
        party.press_free("f1");
        assert_eq!(party.refusal().as_deref(), Some("gone"));
        party.press(by_hand);
        party.press_free("f1");
        assert_eq!(party.refusal().as_deref(), Some("person"), "{by_hand}");
    }
}

#[test]
fn a_person_who_takes_what_is_offered_wins_too() {
    let mut party = idle_at(four_songs(), "20:15:00");
    party.add_helper("a", ASKS);
    party.press("enter");
    party.press_free("f1");
    assert_eq!(party.refusal().as_deref(), Some("person"));

    // And a song that was made here.
    let mut party = with_saved_song();
    party.add_helper("a", ASKS);
    party.leave_alone(ms(5000));
    party.press("enter");
    party.press_free("f1");
    assert_eq!(party.refusal().as_deref(), Some("person"));
}

#[test]
fn a_person_who_gives_a_name_wins_too() {
    let mut party = Party::with_helper(four_songs(), ASKS);
    party.sing("Moon");
    party.press("escape");
    party.add_to_queue(&["Sun"]);
    party.press("tab");
    party.leave_alone(ms(5000));
    party.press_free("f2");
    assert_eq!(party.refusal().as_deref(), Some("gone"));
    party.name("Nok");
    party.press_free("f2");
    assert_eq!(party.refusal().as_deref(), Some("person"));
}

#[test]
fn a_guest_with_a_phone_holds_nothing_back() {
    let mut party = Party::with_helper(four_songs(), ASKS);
    party.sing("Moon");
    party.leave_alone(ms(5000));
    party.add_at_once("Sun", "Nok");
    party.press_free("f2");
    assert_eq!(party.refusal().as_deref(), Some("gone"));
    party.press_free("f1");
    assert_eq!(party.refusal(), None);
    assert!(!party.is_playing());
}

#[test]
fn a_place_that_is_too_far_is_the_last_one() {
    let answers = format!(
        "{FINDS} F2: () => ({{do: songs.slice(0, 3).map((song) => ({{add: song}}))}}),
         F3: () => ({{do: [{{move: own[0], to: 1e30}}]}})"
    );
    let mut party = Party::with_helper(four_songs(), &answers);
    party.sing("Moon");
    party.find_all();
    party.press_free("f2");
    let mut queue = party.queue();
    party.press_free("f3");
    queue.rotate_left(1);
    assert_eq!(party.queue(), queue);
}

#[test]
fn what_is_too_much_for_a_minute_is_not_done_and_told_once() {
    let eight = ["{say: 'a'}"; 8].join(",");
    let mut party = Party::with_helper(two_songs(), &format!("F1: {{do: [{eight}]}}"));
    party.sing("Moon");
    party.press_free("f8");
    let refused = |party: &mut Party| {
        let told = party.told();
        told.iter().filter(|it| it["what"] == "refused").count()
    };
    party.press_free("f1");
    party.press_free("f1");
    assert_eq!(refused(&mut party), 0);
    party.press_free("f1");
    party.press_free("f1");
    assert_eq!(refused(&mut party), 1);
    assert_eq!(party.last("refused").unwrap()["why"], "many");
    let too_busy = crate::log::Event::ScriptTooBusy("say");
    assert!(party.logged().contains(&too_busy));
    // Another one has done nothing yet.
    party.add_helper("b", "F2: {do: [{say: 'b'}]}");
    party.press_free("f2");
    assert_eq!(party.value_there().as_deref(), Some("ไทย b: b"));
    party.press_free("f8");
    party.leave_alone(MINUTE);
    party.press_free("f1");
    assert_eq!(refused(&mut party), 0);
}

#[test]
fn a_script_says_something_with_its_name_and_plays_its_sound() {
    let answers = "F1: {do: [{say: 'ทีมส้มนำ'}]}, F2: {do: [{sound: 'horn.wav'}]}";
    let mut party = Party::with_helper(two_songs(), answers);
    party.press_free("f8");
    party.press_free("f1");
    assert_eq!(
        party.refusal().as_deref(),
        Some("gone"),
        "there is no stage"
    );
    let loudest = |heard: Vec<f32>| heard.iter().fold(0_f32, |most, it| most.max(it.abs()));
    party.press_free("f2");
    assert!(loudest(party.listen(ms(200))) > 0.001);
    assert!(loudest(party.listen(ms(400)).split_off(8000)) < 0.001);
    party.sing("Moon");
    party.press_free("f1");
    assert_eq!(party.value_there().as_deref(), Some("ไทย a: ทีมส้มนำ"));
    party.leave_alone(ms(7000));
    assert_eq!(party.value_there(), None);
}

#[test]
fn the_sound_of_a_script_ends_with_it_and_no_other_one_does() {
    let mut party = Party::new(two_songs());
    let long = wav(9000, 0.5);
    let plays = helper("F1: {do: [{sound: 'long.wav'}]}");
    let [a, b] = ["a", "b"].map(|name| ready_script(name, "top", &plays, &[("long.wav", &long)]));
    let is_loud = |party: &mut Party| {
        // What fades is gone by then.
        let heard = party.listen(ms(600)).split_off(RATE as usize / 2);
        heard.iter().any(|it| it.abs() > 0.001)
    };
    party.add_ready(a.clone());
    party.press_free("f1");
    assert!(is_loud(&mut party));
    party.on_scripts(|scripts, cx| scripts.turn_off(&a.hash, cx));
    assert!(!is_loud(&mut party));
    party.add_ready(b.clone());
    party.press_free("f1");
    party.add_ready(a.clone());
    party.on_scripts(|scripts, cx| scripts.turn_off(&a.hash, cx));
    assert!(is_loud(&mut party));
    party.on_scripts(Scripts::turn_all_off);
    assert!(!is_loud(&mut party));
}

#[test]
fn a_script_starts_nothing_while_nobody_is_there() {
    let answers = format!(
        "{FINDS} F2: () => ({{do: [{{add: songs[0]}}]}}), F3: {{do: [{{sound: 'horn.wav'}}]}},
         F4: {{do: [{{next: true}}]}}, wake: () => ({{do: [{{add: songs[0]}}, {{sound: 'horn.wav'}}]}}),
         F5: {{wake: 1200000}}"
    );
    let mut party = Party::with_helper(four_songs(), &answers);
    party.find_all();
    party.press_free("f5");
    party.press_free("f8");
    party.leave_alone(ms(1_200_000));
    party.settle_scripts();
    let told = party.told();
    let refused: Vec<_> = told.iter().filter(|it| it["what"] == "refused").collect();
    let whys: Vec<_> = refused.iter().map(|it| (&it["do"], &it["why"])).collect();
    let now = json!("now");
    assert_eq!(whys, [(&json!("add"), &now), (&json!("sound"), &now)]);
    assert!(party.queue().is_empty() && party.song_on().is_none());
    // Somebody is back, and then it goes as for a phone.
    party.press("f2");
    party.settle_scripts();
    party.wait_until(|party| party.song_on().is_some());
}

/// Guests sing from their phones all evening, and nobody touches the computer.
#[test]
fn a_song_that_has_just_ended_is_somebody_there() {
    let answers =
        format!("{FINDS} end: () => ({{do: [{{sound: 'horn.wav'}}, {{add: songs[0]}}]}})");
    let mut party = Party::with_helper(four_songs(), &answers);
    party.find_all();
    party.sing("Sun");
    party.leave_alone(ms(16 * 60_000));
    party.play(ms(2500));
    party.settle_scripts();
    let told = party.told();
    assert!(told.iter().any(|it| it["what"] == "end"), "{told:?}");
    assert_eq!(party.last("refused"), None);
    party.wait_until(|party| party.song_on().is_some());
}

#[test]
fn a_song_that_a_script_starts_takes_nobody_from_the_picker() {
    let answers = format!(
        "{FINDS} F2: () => ({{do: [{{add: songs[0]}}, {{add: songs[1]}}]}}), F3: {{do: [{{next: true}}]}}"
    );
    let mut party = Party::with_helper(four_songs(), &answers);
    party.find_all();
    party.press_free("f2");
    party.wait_until(|party| party.song_on().is_some());
    assert!(!party.is_on_stage(), "somebody has just pressed a key");
    party.cx.simulate_input("s");
    party.leave_alone(ms(5000));
    let before = party.song_on();
    party.press_free("f3");
    party.wait_until(|party| party.song_on().is_some_and(|it| Some(it) != before));
    assert!(!party.is_on_stage());
    assert_eq!(party.searched(), "s");
}

#[test]
fn a_song_does_not_start_right_after_somebody_ended_one() {
    let answers = format!("{FINDS} F2: () => ({{do: [{{add: songs[0]}}]}})");
    let mut party = Party::with_helper(four_songs(), &answers);
    party.sing("Moon");
    party.find_all();
    party.press(&command("right"));
    assert_eq!(party.song_on(), None);
    party.press_free("f8");
    party.press_free("f2");
    assert_eq!(party.refusal().as_deref(), Some("person"));
    assert!(party.queue().is_empty());
}

#[test]
fn nothing_happens_to_the_song_under_the_countdown() {
    let answers = "start: {wake: 8000}, wake: {do: [{key: 2}, {sound: 'horn.wav'}]}, F1: {}";
    let mut party = Party::with_helper(two_songs(), answers);
    party.set_time(at("2026-12-27T20:00:00.300"));
    party.sing("Moon");
    party.press_free("f8");
    party.press(&command("t"));
    party.leave_alone(ms(8000));
    party.settle_scripts();
    let told = party.told();
    let refused: Vec<_> = told.iter().filter(|it| it["what"] == "refused").collect();
    assert_eq!(refused.len(), 2, "{told:?}");
    assert!(refused.iter().all(|it| it["why"] == "now"));
    assert_eq!(party.tuning().0, 0);
    // The song waits, and the keys are for the party.
    assert!(told.iter().any(|it| it["what"] == "pause"), "{told:?}");
    party.press("f1");
    let told = party.told();
    assert!(!told.iter().any(|it| it["what"] == "key"), "{told:?}");
}

#[test]
fn nothing_changes_for_good() {
    let answers = format!(
        "{FINDS} F2: () => ({{do: [{{add: songs[1]}}, {{key: 3}}, {{speed: 80}}, {{guide: false}}, {{place: 20000}}, {{say: 'a'}}]}}),
         F3: () => ({{do: [{{move: own[0], to: 3}}, {{remove: own[0]}}]}})"
    );
    let mut party = Party::with_helper(four_songs(), &answers);
    party.sing("Moon");
    let window = party.window.clone();
    let kept = |party: &mut Party| {
        party.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            let library = host.library().unwrap();
            let songs = host.search("");
            let tuned: Vec<_> = songs
                .iter()
                .map(|song| library.song_settings(&song.path))
                .collect();
            let singers: Vec<_> = host.singers("").into_iter().map(str::to_owned).collect();
            let lists = (host.has_favourites(), host.has_history());
            let all = (host.folders().to_vec(), library.settings().clone());
            (tuned, singers, lists, all)
        })
    };
    let before = kept(&mut party);
    party.find_all();
    party.press_free("f2");
    assert_eq!(party.queue().len(), 1);
    party.press_free("f3");
    assert!(party.queue().is_empty());
    assert!(before == kept(&mut party));
}

#[test]
fn the_free_keys_do_nothing_in_the_app_itself() {
    let mut party = Party::with_helper(two_songs(), "");
    party.sing("Moon");
    for page in ["", "escape", &command(",")] {
        party.press(page);
        party.press_free("f8");
        let window = party.window.clone();
        let state = |party: &mut Party| {
            let keys = party.cx.read(|cx| window.read(cx).keys());
            (keys, party.searched(), party.is_playing(), party.tuning())
        };
        let before = state(&mut party);
        for key in ["f1", "f2", "f3", "f4", "f5", "f6", "f7"] {
            party.press_free(key);
            let heard = party.last("key").unwrap();
            assert_eq!(heard["key"], key.to_uppercase());
        }
        assert!(state(&mut party) == before, "{page}");
    }
    // With another key it is for somebody else, and held down it is pressed once.
    party.press_free("f8");
    party.press_free("shift-f1");
    assert_eq!(party.last("key"), None);
    party.changes_while_held("f1", true, |_| 0);
    let told = party.told();
    assert_eq!(told.len(), 1, "{told:?}");
}

#[test]
fn a_script_hears_only_the_keys_that_it_asked_for() {
    let mut party = Party::with_helper(two_songs(), "F1: {keys: ['F2']}, F2: {keys: ['F2']}");
    party.press_free("f8");
    party.press_free("f1");
    party.press_free("f3");
    party.press_free("f2");
    let told = party.told();
    let keys: Vec<_> = told.iter().map(|it| it["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["F1", "F2"]);
}

#[test]
fn one_that_was_stopped_hears_its_keys_again_with_the_next_song() {
    let mut party = Party::with_helper(two_songs(), "F1: () => null.x");
    party.sing("Moon");
    for _ in 0..3 {
        party.press_free("f1");
    }
    let scripts = party.scripts();
    assert_eq!(party.cx.read(|cx| scripts.read(cx).stopped()), 1);
    party.sing("Sun");
    party.settle_scripts();
    party.press_free("f2");
    assert_eq!(party.last("key").unwrap()["key"], "F2");
}

#[test]
fn the_acts_of_one_answer_come_in_their_order() {
    let mut party = Party::with_helper(two_songs(), "F1: {do: [{say: 'a'}, {say: 'b'}]}");
    party.sing("Moon");
    party.press_free("f1");
    assert_eq!(party.value_there().as_deref(), Some("ไทย a: b"));
    let hash = ready_helper("a", "F1: {do: [{say: 'a'}, {say: 'b'}]}").hash;
    // One that went in the meantime says nothing any more.
    party.on_scripts(|scripts, cx| scripts.turn_off(&hash, cx));
    party.leave_alone(ms(7000));
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        window.update(cx, |window, cx| {
            window.act_for(&hash, &[Act::Say("c".to_owned()), Act::Sound(0)], cx);
        });
    });
    assert_eq!(party.value_there(), None);
}

#[test]
fn searches_are_answered_one_after_the_other() {
    let answers = "F1: {do: [{search: 'moon'}, {search: 'nobody has this'}, {search: 'sun'}]}";
    let mut party = Party::with_helper(two_songs(), answers);
    party.press_free("f8");
    party.press_free("f1");
    let found = |party: &mut Party| {
        let mut told = party.told();
        told.retain(|event| event["what"] == "found");
        told
    };
    party.wait_until(|party| found(party).len() == 3);
    let found: Vec<_> = found(&mut party)
        .iter()
        .map(|it| (it["search"].clone(), it["songs"].as_array().unwrap().len()))
        .collect();
    let expected = [("moon", 1), ("nobody has this", 0), ("sun", 1)];
    assert_eq!(found, expected.map(|(text, count)| (json!(text), count)));
}

#[test]
fn a_script_leaves_a_break_alone() {
    let answers = "F1: {do: [{next: true}]}";
    let mut party = Party::with_helper(four_songs(), answers);
    party.sing("Moon");
    party.press("escape");
    party.add_to_queue(&["Star"]);
    let player = party.player();
    party
        .cx
        .update(|_, cx| player.update(cx, |player, cx| player.stop(cx)));
    while !party.is_on_stage() {
        party.press("escape");
    }
    party.leave_alone(ms(5000));
    party.press_free("f1");
    let refused = json!({"what": "refused", "do": "next", "why": "gone"});
    assert_eq!(party.last("refused"), Some(refused));
    assert!(party.sees_break());
    assert_eq!(
        (party.song_on(), party.queue()),
        (None, vec!["Star".to_owned()])
    );
}

#[test]
fn a_click_on_the_page_of_the_song_is_a_person_too() {
    let mut party = Party::with_helper(tunes(), "F1: {do: [{guide: false}]}, F2: {do: [{key: 1}]}");
    party.sing("Tune");
    party.press(&command("i"));
    party.leave_alone(ms(5000));
    party.cx.run_until_parked_with_frame();
    party
        .cx
        .simulate_click(gpui::point(px(5.), px(300.)), Modifiers::none());
    party.press_free("f8");
    party.press_free("f2");
    assert_eq!(party.refusal(), None);
    party.press_free("f1");
    assert_eq!(party.refusal().as_deref(), Some("person"));
}

/// The player and the host have the next song a moment before the scripts hear of it.
#[test]
fn how_the_next_song_is_played_waits_for_its_start() {
    let mut party = Party::with_helper(two_songs(), "");
    for title in ["Moon", "Sun", "Moon", "Sun", "Moon"] {
        party.sing(title);
    }
    party.press_free("f8");
    let window = party.window.clone();
    let on = party
        .cx
        .read(|cx| window.read(cx).host.read(cx).entry_on().unwrap().id);
    assert!(on > 1);
    for before in [None, Some(0), Some(1)] {
        party.cx.update(|_, cx| {
            window.update(cx, |window, _| window.acts.told = before);
        });
        party.press("up");
        assert_eq!(party.last("tune"), None, "{before:?}");
    }
}

#[test]
fn a_line_that_is_sung_twice_is_heard_twice() {
    let folder = two_songs();
    folder.add_song_with("Chorus", "", 60_000, &["la la", "la la", "na na"]);
    let mut party = Party::with_helper(folder, "");
    party.sing("Chorus");
    party.press_free("f8");
    for _ in 0..30 {
        party.play(ms(100));
        party.settle_scripts();
    }
    let told = party.told();
    let lines = told.iter().filter(|it| it["what"] == "line");
    let lines: Vec<_> = lines.map(|it| (&it["line"], &it["text"])).collect();
    let [one, two] = [1, 2].map(|line| json!(line));
    assert_eq!(lines, [(&one, &json!("la la")), (&two, &json!("na na"))]);
}

#[test]
fn another_shape_of_the_window_comes_with_the_same_song() {
    let mut party = Party::with_helper(two_songs(), "start: {do: [{say: 'a'}]}");
    party.sing("Moon");
    party.settle_scripts();
    let before = party.last("start").unwrap();
    party.leave_alone(ms(7000));
    party.press_free("f8");
    party.cx.simulate_resize(gpui::size(px(1200.), px(600.)));
    party.settle_scripts();
    let after = party.last("start").unwrap();
    assert_eq!(after["number"], before["number"]);
    let width = |start: &Value| start["width"].as_f64().unwrap();
    assert!(width(&after) > width(&before) * 1.1, "{before} {after}");
    // It draws everything again, and does nothing a second time.
    assert_eq!(party.value_there(), None);
    // The next song has that shape from its start on.
    party.sing("Sun");
    let told = party.told();
    let starts = told.iter().filter(|it| it["title"] == "Sun");
    assert_eq!(starts.map(width).collect::<Vec<_>>(), [width(&after)]);
}

#[test]
fn a_song_that_starts_under_the_picker_has_the_shape_of_the_window() {
    let mut party = Party::with_helper(two_songs(), "");
    party.cx.simulate_resize(gpui::size(px(1500.), px(600.)));
    party.cx.run_until_parked_with_frame();
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| {
            let song = host.search("Moon")[0].path.clone();
            host.sing(&song, cx);
        });
    });
    party.wait_until(|party| party.song_on().is_some());
    assert!(!party.is_on_stage());
    let width = party.last("start").unwrap()["width"].as_f64().unwrap();
    assert!((245.0..=265.).contains(&width), "{width}");
}

#[test]
fn one_that_begins_anew_has_to_ask_again() {
    let asks_once = "const heard = [];
        function hear(event) {
            if (['key', 'wake'].includes(event.what)) heard.push(event.what);
            const parts = [{name: 'a', shapes: [{text: 'heard ' + heard.join(), at: [0, 0]}]}];
            const asks = event.what === 'start' && !event.settings.quiet;
            return asks ? {parts, keys: ['F1'], wake: 5000} : {parts};
        }";
    let ready = ready_script("a", "top", asks_once, &[]);
    let mut party = Party::new(two_songs());
    party.add_ready(ready.clone());
    for (quiet, expected) in [(false, "heard key,wake"), (true, "heard ")] {
        party.sing("Moon");
        party.settle_scripts();
        let settings = json!({"quiet": quiet, "again": true});
        let settings = settings.as_object().unwrap().clone();
        party.on_scripts(|scripts, cx| scripts.set_settings(&ready.hash, settings, cx));
        party.settle_scripts();
        party.press_free("f1");
        party.leave_alone(ms(5000));
        assert_eq!(party.heard("a"), expected);
    }
}

#[test]
fn a_name_can_go_while_no_song_is_on() {
    let mut party = Party::with_helper(two_songs(), "");
    party.press_free("f1");
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, cx| host.forget_singer("Nok", cx));
    });
    // It begins anew, and knows nothing of the key.
    let queue = json!({"what": "queue", "songs": [], "count": 0});
    assert_eq!(party.told(), [queue]);
}
