//! Scripts in the whole app: which of them are on, what they hear, and what happens to those that misbehave.

use qaraoke_plugins::script::{Form, Moment};
use serde_json::json;

use super::{microphone::room, score::tunes, *};
use crate::{
    microphones::Permission,
    plugins::{
        Refusal,
        tests::{png, scripted},
    },
    scripts::Scripts,
};

/// Draws a square in this colour at the left, and says in a text what it has heard.
fn listens(color: &str, x: u32) -> String {
    format!(
        "const heard = [];
         function hear(event) {{
             heard.push(event.what + (event.title ? event.title + event.number : event.text ?? event.points ?? ''));
             return {{parts: [{{name: 'a', shapes: [
                 {{rect: [{x}, 0, 10, 10], color: '{color}'}},
                 {{text: heard.filter((it) => !it.startsWith('beat')).slice(-5).join(','), at: [0, -50]}},
             ]}}]}};
         }}"
    )
}

impl Party {
    fn scripts(&mut self) -> Entity<Scripts> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).scripts.clone())
    }

    fn all_plugins(&mut self) -> Entity<Plugins> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).plugins.clone())
    }

    /// Adds the package, and gives why it is not on.
    fn add_script(&mut self, package: &[u8]) -> Option<Refusal> {
        let file = self.folder.0.join("script.qaraoke");
        fs::write(&file, package).unwrap();
        let plugins = self.all_plugins();
        self.cx
            .update(|_, cx| plugins.update(cx, |plugins, cx| plugins.add(file, cx)));
        self.wait_for_plugins();
        self.cx.read(|cx| plugins.read(cx).refusal().cloned())
    }

    fn wait_for_plugins(&mut self) {
        let plugins = self.all_plugins();
        self.wait_until(|party| party.cx.read(|cx| !plugins.read(cx).is_busy()));
    }

    /// The names of the packages whose script is on, from the lowest to the highest on the stage.
    fn scripts_on(&mut self) -> Vec<String> {
        let scripts = self.scripts();
        self.cx.read(|cx| scripts.read(cx).names())
    }

    /// What the settings say about the scripts that are on.
    fn scripts_kept(&mut self) -> String {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            host.setting("scripts").unwrap_or_default().to_owned()
        })
    }

    /// Shows the stage until every script has answered.
    fn settle(&mut self) {
        let scripts = self.scripts();
        self.wait_until(|party| {
            party.cx.run_until_parked_with_frame();
            party.cx.read(|cx| scripts.read(cx).are_idle())
        });
        self.cx.run_until_parked_with_frame();
    }

    /// What the script with this name has heard last.
    fn heard(&mut self, name: &str) -> String {
        self.settle();
        let scripts = self.scripts();
        let picture = self.cx.read(|cx| scripts.read(cx).picture_of(name));
        let picture = picture.expect("it has a picture");
        let texts: Vec<_> = picture
            .at(Moment::default())
            .iter()
            .filter_map(|shape| match shape.form {
                Form::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        texts.concat()
    }

    fn value_there(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let stage = window.read(cx).stage.as_ref()?;
            stage.read(cx).value(cx)
        })
    }
}

fn package(name: &str, place: &str) -> Vec<u8> {
    scripted(name, place, &listens("#ff0000", 0), &[])
}

#[test]
fn the_last_one_has_the_stage_and_four_lie_on_top() {
    let mut party = Party::new(two_songs());
    for (name, place) in [
        ("top1", "top"),
        ("stage1", "stage"),
        ("back1", "background"),
        ("top2", "top"),
    ] {
        assert_eq!(party.add_script(&package(name, place)), None);
    }
    assert_eq!(party.scripts_on(), ["back1", "stage1", "top1", "top2"]);
    party.add_script(&package("stage2", "stage"));
    party.add_script(&package("back2", "background"));
    party.add_script(&package("top3", "top"));
    party.add_script(&package("top4", "top"));
    let all = ["back2", "stage2", "top1", "top2", "top3", "top4"];
    assert_eq!(party.scripts_on(), all);
    // Nothing goes away for a fifth.
    let refusal = party.add_script(&package("top5", "top"));
    assert_eq!(refusal, Some(Refusal::NoRoom));
    assert_eq!(party.scripts_on(), all);
    // One that was added before can be turned on again.
    let hash = qaraoke_plugins::hash_of(&package("stage1", "stage"));
    let plugins = party.all_plugins();
    party
        .cx
        .update(|_, cx| plugins.update(cx, |plugins, cx| plugins.turn_on(hash, cx)));
    party.wait_for_plugins();
    assert_eq!(party.scripts_on()[1], "stage1");
    party.add_script(&package("stage2", "stage"));
    // Another version of one that is there needs no more room.
    let other = scripted("top1", "top", "function hear() {}", &[]);
    assert_eq!(party.add_script(&other), None);
    assert_eq!(
        party.scripts_on(),
        ["back2", "stage2", "top2", "top3", "top4", "top1"]
    );

    // Those whose place was taken are not wished any more.
    assert_eq!(party.scripts_kept().split(' ').count(), 6);

    // They are there again after a restart, in the same order.
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        party.wait_for_plugins();
        assert_eq!(
            party.scripts_on(),
            ["back2", "stage2", "top2", "top3", "top4", "top1"]
        );
        let plugins = party.all_plugins();
        party
            .cx
            .update(|_, cx| plugins.update(cx, Plugins::turn_off));
        assert!(party.scripts_on().is_empty());
        drop_party(party, |folder| {
            let mut party = Party::new(folder);
            party.wait_for_plugins();
            assert!(party.scripts_on().is_empty());
        });
    });
}

/// Another process can end the app at any time, so what is kept has to be right at every moment.
#[test]
fn what_somebody_turned_on_is_never_lost_on_the_way() {
    let mut party = Party::new(two_songs());
    // One right after the other, and none waits for the one before.
    let plugins = party.all_plugins();
    for name in ["one", "two", "three"] {
        let file = party.folder.0.join(format!("{name}.qaraoke"));
        fs::write(&file, package(name, "top")).unwrap();
        party
            .cx
            .update(|_, cx| plugins.update(cx, |plugins, cx| plugins.add(file, cx)));
    }
    party.wait_for_plugins();
    assert_eq!(party.scripts_on(), ["one", "two", "three"]);
    let hash = |name: &str| qaraoke_plugins::hash_of(&package(name, "top"));
    let all = ["one", "two", "three"].map(hash).join(" ");
    assert_eq!(party.scripts_kept(), all);
    drop_party(party, |folder| {
        // The copy of one cannot be read for now.
        let copy = find(&folder.0, &format!("{}.qaraoke", hash("two"))).unwrap();
        fs::rename(&copy, copy.with_extension("away")).unwrap();
        let mut party = Party::new(folder);
        // This one is turned off before anything is read again, and another one is added.
        let plugins = party.all_plugins();
        let file = party.folder.0.join("four.qaraoke");
        fs::write(&file, package("four", "top")).unwrap();
        party.cx.update(|_, cx| {
            plugins.update(cx, |plugins, cx| {
                plugins.restore(cx);
                plugins.turn_script_off(&hash("three"), cx);
                plugins.add(file, cx);
            });
        });
        party.wait_for_plugins();
        assert_eq!(party.scripts_on(), ["one", "four"]);
        let wished = ["one", "two", "four"].map(hash).join(" ");
        assert_eq!(party.scripts_kept(), wished);
        fs::rename(copy.with_extension("away"), &copy).unwrap();
        drop_party(party, |folder| {
            let mut party = Party::new(folder);
            party.wait_for_plugins();
            assert_eq!(party.scripts_on(), ["one", "two", "four"]);
        });
    });
}

fn find(folder: &std::path::Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(folder).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        if path.is_dir() {
            find(&path, name)
        } else {
            path.ends_with(name).then_some(path)
        }
    })
}

#[test]
fn a_look_and_a_script_of_one_package_come_and_go_apart() {
    let mut party = Party::new(two_songs());
    let manifest = json!({
        "api": 1, "id": "test-both", "name": "Both", "about": "a", "version": "1", "by": "a",
        "license": "CC0-1.0", "look": "look.json", "script": "script.js", "place": "stage",
    });
    let look = json!({"words": {"idle": "hello"}});
    let both = crate::plugins::tests::zip(&[
        ("plugin.json", manifest.to_string().as_bytes()),
        ("look.json", look.to_string().as_bytes()),
        ("script.js", b"function hear() {}"),
    ]);
    assert_eq!(party.add_script(&both), None);
    let has_look = |party: &mut Party| {
        let plugins = party.all_plugins();
        party.cx.read(|cx| plugins.read(cx).on().is_some())
    };
    assert!(has_look(&mut party));
    assert_eq!(party.scripts_on(), ["Both"]);
    // The stage of another one leaves the look.
    party.add_script(&package("other", "stage"));
    assert!(has_look(&mut party));
    drop_party(party, |folder| {
        let mut party = Party::new(folder);
        party.wait_for_plugins();
        assert!(has_look(&mut party));
        assert_eq!(party.scripts_on(), ["other"]);
    });
}

#[test]
fn a_script_hears_the_song() {
    let mut party = Party::new(two_songs());
    party.add_script(&package("a", "top"));
    party.sing("Moon");
    let heard = party.heard("a");
    assert!(heard.contains("startMoon0,line"), "{heard}");
    // The next song goes on with the same script.
    party.sing("Sun");
    let heard = party.heard("a");
    assert!(
        heard.contains("line") && heard.contains("startSun1"),
        "{heard}"
    );
}

#[test]
fn a_script_hears_the_beats_while_the_song_plays() {
    let mut party = Party::new(two_songs());
    let beats = "const heard = [];
        function hear(event) {
            if (event.what === 'beat') heard.push([event.at, event.beat, event.bar, event.every].join('/'));
            return {parts: [{name: 'a', shapes: [{text: heard.join(' '), at: [0, 0]}]}]};
        }";
    party.add_script(&scripted("a", "top", beats, &[]));
    party.sing("Moon");
    for _ in 0..3 {
        party.settle();
        party.play(ms(500));
    }
    let heard = party.heard("a");
    assert!(heard.contains("0/0/0/500"), "{heard}");
    assert!(heard.contains("500/1/0/500 1000/2/0/500"), "{heard}");
}

#[test]
fn each_script_has_its_own_pictures_and_goes_alone() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.use_sound_font();
    party.add_folder();
    let draws = |x: u32| {
        format!(
            "function hear() {{ return {{parts: [{{name: 'a', shapes: [{{image: 'a.png', at: [{x}, 80, 10, 10]}}]}}]}}; }}"
        )
    };
    let red = scripted("red", "top", &draws(2), &[("a.png", &png([255, 0, 0]))]);
    let blue = scripted("blue", "top", &draws(20), &[("a.png", &png([0, 0, 255]))]);
    party.add_script(&red);
    party.add_script(&blue);
    party.sing("Moon");
    party.settle();
    let count = |party: &mut Party, screen: &mut OffScreenApp| {
        let shown = picture(party, screen);
        let whole = Bounds::new(gpui::point(px(0.), px(0.)), gpui::size(px(960.), px(600.)));
        [[0, 0, 0xFF], [0xFF, 0, 0]].map(|color| shown.count(whole, color) > 1000)
    };
    assert_eq!(count(&mut party, &mut screen), [true, true]);
    let scripts = party.scripts();
    assert_eq!(party.cx.read(|cx| scripts.read(cx).stopped()), 0);
    assert_eq!(party.cx.read(|cx| scripts.read(cx).shapes()), 2);
    let plugins = party.all_plugins();
    let hash = qaraoke_plugins::hash_of(&red);
    party
        .cx
        .update(|_, cx| plugins.update(cx, |plugins, cx| plugins.turn_script_off(&hash, cx)));
    party.settle();
    assert_eq!(party.scripts_on(), ["blue"]);
    assert_eq!(count(&mut party, &mut screen), [false, true]);
    // After the last one, nothing of them is there, also for who asks.
    let is_seen = |party: &mut Party| party.cx.read(|cx| scripts.read(cx).are_seen());
    assert!(is_seen(&mut party));
    let hash = qaraoke_plugins::hash_of(&blue);
    party
        .cx
        .update(|_, cx| plugins.update(cx, |plugins, cx| plugins.turn_script_off(&hash, cx)));
    party.cx.run_until_parked_with_frame();
    assert_eq!(count(&mut party, &mut screen), [false, false]);
    assert!(!is_seen(&mut party));
}

#[test]
fn a_script_hears_the_points_before_the_next_song() {
    let mut party = Party::start(tunes(), None, room(Permission::Given));
    party.use_sound_font();
    party.add_folder();
    party.choose_microphone("Mic");
    party.press("escape");
    party.add_script(&package("a", "top"));
    // It begins with the first frame of a stage.
    party.sing("Tune");
    party.settle();
    party.sing_along("Tune", Some(261.63));
    assert!(party.score_page().is_some());
    party.press("escape");
    party.sing("Tune");
    let heard = party.heard("a");
    let points = heard.find("points").expect(&heard);
    assert!(points < heard.rfind("startTune").unwrap(), "{heard}");
}

#[test]
fn one_that_was_stopped_is_named_and_is_there_again_with_the_next_song() {
    let mut party = Party::new(two_songs());
    let throws = "let title;
    function hear(event) {
        title = event.title ?? title;
        if (title === 'Moon') throw new Error('lost the words');
        return {parts: [{name: 'a', shapes: []}]};
    }";
    party.add_script(&scripted("bad", "stage", throws, &[]));
    party.sing("Moon");
    party.wait_until(|party| {
        party.cx.run_until_parked_with_frame();
        party.value_there().is_some()
    });
    let expected = "ปิด ไทย bad ไว้จนกว่าจะถึงเพลงหน้า เพราะมีข้อผิดพลาด Error: lost the words";
    assert_eq!(party.value_there().as_deref(), Some(expected));
    // The words of the song go on.
    let before = party.position();
    party.play(ms(500));
    assert_eq!(party.position(), before + ms(500));
    party.cx.advance_clock(ms(7000));
    assert_eq!(party.value_there(), None);
    let scripts = party.scripts();
    assert_eq!(party.cx.read(|cx| scripts.read(cx).stopped()), 1);
    let has_picture = |party: &mut Party| party.cx.read(|cx| scripts.read(cx).picture_of("bad"));
    assert!(has_picture(&mut party).is_none());
    party.sing("Sun");
    party.wait_until(|party| {
        party.cx.run_until_parked_with_frame();
        has_picture(party).is_some()
    });
}

#[test]
fn a_script_draws_in_both_windows() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.use_sound_font();
    party.add_folder();
    party.add_script(&scripted("a", "top", &listens("#00ff00", 2), &[]));
    party.sing("Moon");
    party.settle();
    let is_green = |[blue, green, red, _]: &[u8; 4]| *green > 0xF0 && *blue < 9 && *red < 9;
    let green = |image: &gpui::BgraImage| image.pixels().iter().filter(|it| is_green(it)).count();
    let shown = picture(&mut party, &mut screen);
    assert!(green(&shown.image) > 1000);
    party.move_to_tv();
    party.settle();
    let window = party.second().unwrap();
    let television = screen.capture_screenshot(window).expect("a picture");
    assert!(green(&television) > 1000);
    // The picker in the first one has nothing of it.
    let shown = picture(&mut party, &mut screen);
    assert_eq!(green(&shown.image), 0);
    drop(party);
}

#[test]
fn a_background_takes_the_place_of_the_picture_and_a_stage_does_not() {
    let folder = two_songs();
    let blue = folder.picture("blue.png", [0, 0, 255]);
    let (mut party, mut screen) = drawn_party(folder);
    party.use_sound_font();
    party.add_folder();
    party.choose_picture(blue);
    party.press("escape");
    party.sing("Moon");
    let corner = |party: &mut Party, screen: &mut OffScreenApp| {
        party.settle();
        picture(party, screen).image.pixels()[0]
    };
    let small =
        "function hear() { return {parts: [{name: 'a', shapes: [{rect: [20, 20, 2, 2]}]}]}; }";
    party.add_script(&scripted("s", "stage", small, &[]));
    let [blue, green, ..] = corner(&mut party, &mut screen);
    assert!(blue > green + 20, "the picture is still there");
    // As long as one draws nothing, the picture is there, whatever the stage has.
    party.add_script(&scripted("n", "background", "function hear() {}", &[]));
    let [blue, green, ..] = corner(&mut party, &mut screen);
    assert!(blue > green + 20, "the picture is still there");
    party.add_script(&scripted("b", "background", small, &[]));
    let [blue, green, red, _] = corner(&mut party, &mut screen);
    assert_eq!([blue, green, red], BACKGROUND);
    drop(party);
}

#[test]
fn a_paused_stage_with_a_script_asks_for_no_frames() {
    let mut party = Party::new(two_songs());
    party.add_script(&package("a", "stage"));
    party.sing("Moon");
    party.settle();
    party.press("space");
    party.play(ms(1000));
    party.settle();
    party.cx.run_until_parked_with_frame();
    for _ in 0..5 {
        assert!(!party.cx.run_frame());
        party.cx.advance_clock(ms(1000));
    }
}

#[test]
fn no_script_hides_that_the_app_listens() {
    let (mut party, mut screen) = drawn_party_in(tunes(), room(Permission::Given));
    party.use_sound_font();
    party.add_folder();
    party.choose_microphone("Mic");
    party.press("escape");
    let green = "function hear() {
        return {parts: [{name: 'a', shapes: [{rect: [0, 0, 400, 100], color: '#00ff00'}]}]};
    }";
    party.add_script(&scripted("green", "top", green, &[]));
    party.sing("Tune");
    party.settle();
    let sign = party.cx.debug_bounds("listening").expect("it listens");
    let shown = picture(&mut party, &mut screen);
    assert!(shown.count(sign, TEXT) > 0, "its word is there");
    assert_eq!(shown.count(sign, [0, 0xFF, 0]), 0);
    let beside = Bounds::new(sign.origin - gpui::point(px(20.), px(0.)), sign.size);
    assert!(shown.count(beside, [0, 0xFF, 0]) > 0, "the script is there");
}

#[test]
fn a_picture_behind_the_lyrics_is_known() {
    let folder = two_songs();
    let red = folder.picture("red.png", [255, 0, 0]);
    let mut party = Party::new(folder);
    let is_there = |party: &mut Party| party.cx.read(crate::background::has_picture_behind);
    assert!(!is_there(&mut party));
    party.choose_picture(red);
    assert!(is_there(&mut party));
    // The one that moves takes its place.
    party.press("right");
    assert!(is_there(&mut party));
}
