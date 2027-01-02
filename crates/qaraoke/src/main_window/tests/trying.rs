//! `qaraoke --try`: a package in the whole app while somebody makes it.

use qaraoke_plugins::{
    Use,
    script::{Tuning, What},
};
use serde_json::{Value, json};

use super::{
    plugins_page::{again, english},
    *,
};
use crate::{
    plugins::tests::{COLORS, colors_json, png, ready_script},
    scripts::Song,
};

/// Says what it remembers, and the word that the test changes.
const REMEMBERS: &str = "const heard = [];
function hear(event) {
    if (event.what === 'start') heard.push('s' + event.number);
    if (event.what === 'end') heard.push('e' + event.points);
    if (event.what === 'line') heard.push('l');
    if (!['start', 'end', 'line'].includes(event.what)) return;
    return { parts: [{ name: 'a', shapes: [{ text: 'WORD ' + heard.join(' '), at: [50, 20] }] }] };
}";

fn said(word: &str) -> String {
    REMEMBERS.replace("WORD", word)
}

fn manifest(more: &Value) -> String {
    let mut manifest = json!({
        "api": 1, "id": "made", "name": {"th": "ของฉัน", "en": "Mine"}, "about": "Draws", "version": "1",
        "by": "Me", "license": "CC0-1.0", "script": "script.js", "place": "stage",
    });
    for (field, value) in more.as_object().unwrap() {
        manifest[field] = value.clone();
    }
    manifest.to_string()
}

impl Party {
    /// The app as `--try` opens it, for a folder with this script.
    fn trying(script: &str) -> Self {
        let party = Self::opens_to_try(two_songs(), script);
        party.with_songs()
    }

    fn opens_to_try(folder: Folder, script: &str) -> Self {
        let (made, sound_font) = (folder.0.join("made"), folder.sound_font());
        fs::create_dir_all(&made).unwrap();
        fs::write(made.join("plugin.json"), manifest(&json!({}))).unwrap();
        fs::write(made.join("script.js"), script).unwrap();
        let room = english();
        room.lock().unwrap().to_try = Some(made);
        Self::start(folder, Some(sound_font), room)
    }

    fn with_songs(mut self) -> Self {
        self.add_folder();
        self
    }

    fn save(&self, name: &str, content: impl AsRef<[u8]>) {
        fs::write(self.folder.0.join("made").join(name), content).unwrap();
    }

    fn terminal(&self) -> Vec<String> {
        self.room.lock().unwrap().told.clone()
    }

    fn found(&mut self) -> Option<Found> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let trying = window.read(cx).trying.as_ref()?;
            trying.read(cx).found().cloned()
        })
    }

    /// The lines on the screen about what is wrong.
    fn wrong(&mut self) -> Vec<String> {
        self.wait_until(|party| party.found().is_some());
        let found = self.found().unwrap();
        let lines = found.lines(Language::English);
        lines.lines().map(|line| line.trim().to_owned()).collect()
    }

    /// What the tried script says on the stage, once that begins with this word.
    #[track_caller]
    fn stage_says(&mut self, word: &str) -> String {
        let scripts = self.scripts();
        self.wait_until(|party| {
            party.cx.run_until_parked_with_frame();
            let is_there = party
                .cx
                .read(|cx| scripts.read(cx).picture_of("Mine").is_some());
            is_there && party.heard("Mine").starts_with(word)
        });
        self.heard("Mine")
    }

    /// Ends the song that is on with a score.
    fn end_with(&mut self, points: u8) {
        let scripts = self.scripts();
        self.cx
            .update(|_, cx| scripts.update(cx, |scripts, cx| scripts.end_song(Some(points), cx)));
    }
}

#[test]
fn the_package_is_on_without_a_question_and_one_key_sings_the_demo_song() {
    let mut party = Party::opens_to_try(Folder::new(), &said("one"));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    assert_eq!(
        party.terminal(),
        ["Mine is on. Change a file and save, and it shows at once"]
    );
    assert_eq!(party.found(), None);
    party.press("enter");
    party.wait_for("Auld Lang Syne");
    assert!(party.is_on_stage());
    assert!(party.stage_says("one").starts_with("one s0"));
}

#[test]
fn a_changed_file_shows_within_a_second() {
    let mut party = Party::trying(&said("one"));
    party.sing("Moon");
    party.stage_says("one");
    party.save("script.js", said("other"));
    // The clock of the app is the one of the test, and the threads get the time that they need.
    let step = ms(50);
    let mut waited = Duration::ZERO;
    while !party.heard("Mine").starts_with("other") {
        party.cx.advance_clock(step);
        waited += step;
        std::thread::sleep(ms(20));
        assert!(waited < ms(30_000), "it does not come");
    }
    assert!(party.terminal().len() == 2, "{:?}", party.terminal());
    // Two looks at the folder are all that it waits for on purpose.
    let window = party.window.clone();
    let pause = party.cx.read(|cx| window.read(cx).trying.is_some());
    assert!(pause && crate::making::LONGEST_WAIT <= ms(600));
}

#[test]
fn a_changed_script_remembers_the_evening() {
    let mut party = Party::trying(&said("one"));
    party.sing("Moon");
    assert_eq!(party.stage_says("one"), "one s0 l");
    party.end_with(70);
    party.sing("Sun");
    assert!(party.stage_says("one").starts_with("one s0 l e70 s1"));
    // The same once more changes nothing.
    let heard = party.heard("Mine");
    party.save("script.js", said("one"));
    party.wait_until(|party| party.terminal().len() == 2);
    party.settle();
    assert_eq!(party.heard("Mine"), heard);
    party.save("script.js", said("other"));
    let heard = party.stage_says("other");
    // The lines of the songs before are not among it.
    assert!(heard.starts_with("other s0 e70 s1"), "{heard}");
    // And once more, also with a name of its own for computers.
    party.save("plugin.json", manifest(&json!({"id": "mine"})));
    party.save("script.js", said("third"));
    assert!(party.stage_says("third").starts_with("third s0 e70 s1"));
    assert_eq!(party.scripts_on(), ["Mine"]);
    party.settle();
    let plugins = party.plugins();
    assert_eq!(party.cx.read(|cx| plugins.read(cx).added().len()), 1);
}

#[test]
fn a_script_goes_on_when_only_its_pictures_change() {
    let draws = "let count = 0;
        function hear(event) {
            if (event.what === 'start' || event.what === 'line') count++;
            return { parts: [{ name: 'a', shapes: [{ text: 'n' + count, at: [0, 0] }, { image: 'b.png', at: [0, 0, 9, 9] }] }] };
        }";
    let mut party = Party::opens_to_try(two_songs(), draws);
    // It is refused without its picture, also before any song.
    assert!(
        party.wrong()[0].contains("has no picture"),
        "{:?}",
        party.wrong()
    );
    party.save("b.png", png([255, 0, 0]));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    let mut party = party.with_songs();
    party.sing("Moon");
    let before = party.stage_says("n");
    party.save("b.png", png([0, 255, 0]));
    party.wait_until(|party| party.terminal().len() == 3);
    party.settle();
    assert_eq!(party.heard("Mine"), before);
    // One that comes before the other in the package does not change which one is drawn.
    party.save("a.png", png([0, 0, 255]));
    party.wait_until(|party| party.terminal().len() == 4);
    party.settle();
    assert_eq!(party.stage_says("n"), "n2");
}

#[test]
fn a_mistake_says_where_and_how_and_the_last_good_one_goes_on() {
    let mut party = Party::trying(&said("one"));
    party.sing("Moon");
    party.stage_says("one");
    party.save("script.js", said("other").replace("'start'", "start"));
    let wrong = party.wrong();
    let expected = [
        "ReferenceError: start is not defined",
        "script.js, line 3",
        "See whether this name is spelled right. A script has no Date, setTimeout, console or fetch",
    ];
    assert_eq!(wrong, expected);
    assert_eq!(party.terminal().last().unwrap(), &expected.join("\n  "));
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("found").is_some());
    assert!(party.heard("Mine").starts_with("one"));
    // It is told once.
    let told = party.terminal().len();
    party.play(ms(1000));
    assert_eq!(party.terminal().len(), told);

    party.save("script.js", said("other").replace("[50, 20]", "[50]"));
    party.wait_until(|party| party.terminal().len() > told);
    let wrong = party.wrong();
    assert_eq!(wrong[0], "a place has 2 numbers");
    assert_eq!(wrong[1], "script.js, line 7, shapes[0] of the part “a”");
    assert!(party.heard("Mine").starts_with("one"));

    party.save("plugin.json", "{\n\"api\": 1\n\"id\": 2}");
    party.wait_until(|party| {
        party
            .found()
            .is_some_and(|found| found.what.english.contains("JSON"))
    });
    assert_eq!(party.wrong()[1], "plugin.json, line 3");

    party.save("plugin.json", manifest(&json!({})));
    party.save("script.js", said("good"));
    party.stage_says("good");
    assert_eq!(party.found(), None);
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("found").is_none());
}

#[test]
fn a_file_that_is_still_written_is_not_read() {
    let mut party = Party::opens_to_try(Folder::new(), &said("one"));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    party.settle();
    party.save("script.js", "function hear(");
    // One look at the folder.
    party.cx.advance_clock(ms(200));
    party.cx.run_until_parked();
    party.save("script.js", said("whole"));
    party.wait_until(|party| party.terminal().len() > 1);
    party.settle();
    let told = party.terminal();
    assert!(
        told.len() == 2 && told[1].starts_with("Mine is on"),
        "{told:?}"
    );
}

#[test]
fn a_change_waits_until_the_one_before_was_read() {
    let mut party = Party::opens_to_try(Folder::new(), &said("one"));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    party.settle();
    let now = qaraoke_plugins::stamps(&party.folder.0.join("made"));
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let trying = window.read(cx).trying.clone().unwrap();
        trying.update(cx, |trying, cx| {
            // Two looks see one change, and the next two another one. Nothing is read in between.
            let looks = [Ok(Vec::new()), Ok(Vec::new()), now.clone(), now];
            looks.into_iter().for_each(|look| trying.follow(look, cx));
        });
    });
    // Each of the two is read, and neither takes the place of the other.
    party.wait_until(|party| party.terminal().len() == 3);
    party.settle();
    assert_eq!(party.terminal().len(), 3);
}

/// Most scripts do something else with a beat than with the start, so a mistake in that is found before anybody sees it.
#[test]
fn a_mistake_with_the_first_beat_never_comes_on_the_stage() {
    let mut party = Party::trying(&said("one"));
    party.sing("Moon");
    party.stage_says("one");
    let told = party.terminal().len();
    let breaks = said("other").replace("if (!", "if (event.what === 'beat') lamps.push(1); if (!");
    party.save("script.js", breaks);
    assert_eq!(party.wrong()[0], "ReferenceError: lamps is not defined");
    // It was never said to be on.
    assert_eq!(party.terminal().len(), told + 1);
    assert!(party.heard("Mine").starts_with("one"));
}

/// With the answers that somebody gave, and not with those that the questions start with.
#[test]
fn a_changed_script_is_tried_with_the_answers_that_it_gets() {
    let mut party = Party::trying(&said("one"));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    let questions = json!([{"id": "side", "name": "Side", "kind": "text", "start": "left"}]);
    party.save("plugin.json", manifest(&json!({"settings": questions})));
    party.wait_until(|party| party.terminal().len() == 2);
    party.settle();
    let plugins = party.plugins();
    party.cx.update(|_, cx| {
        plugins.update(cx, |plugins, cx| {
            let added = plugins.added()[0].clone();
            let question = added.questions()[0].clone();
            plugins.set_answer(&added, &question, "right".to_owned(), cx);
        });
    });
    // They stay when something else changes.
    party.save("script.js", said("other"));
    party.wait_until(|party| party.terminal().len() == 3);
    party.settle();
    let answer = party.cx.read(|cx| {
        let plugins = plugins.read(cx);
        let added = &plugins.added()[0];
        plugins.answer(added, &added.questions()[0], cx)
    });
    assert_eq!(answer, "right");
    let told = party.terminal().len();
    let breaks = "function hear(event) { if (event.settings?.side === 'right') lamps.push(1); }";
    party.save("script.js", breaks);
    assert_eq!(party.wrong()[0], "ReferenceError: lamps is not defined");
    // It was never said to be on.
    assert_eq!(party.terminal().len(), told + 1);
}

/// Also before the first song, when the window has its shape already.
#[test]
fn a_changed_script_is_tried_on_the_stage_that_is_there() {
    let says = "let width = 0; function hear(event) {
        width = event.width ?? width;
        return { parts: [{ name: 'a', shapes: [{ text: 'w' + width.toFixed(1), at: [0, 0] }] }] };
    }";
    let mut party = Party::opens_to_try(two_songs(), says);
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    let scripts = party.scripts();
    let width = |party: &mut Party| {
        let told = party.cx.read(|cx| {
            let none = serde_json::Map::new();
            scripts.read(cx).told_to_new(&none, &Value::Null, cx)
        });
        let mut widths = told.into_iter().filter_map(|event| match event.what {
            What::Start { width, .. } => Some(format!("w{width:.1}")),
            _ => None,
        });
        widths.next_back().unwrap()
    };
    let before = width(&mut party);
    assert_ne!(before, "w178.0", "nobody looked at the window");
    let mut party = party.with_songs();
    party.sing("Moon");
    let seen = party.stage_says("w");
    assert_eq!([before, width(&mut party)], [seen.clone(), seen]);
}

/// The one before is seen until the new one has answered, also when that answers with nothing because it was stopped.
#[test]
fn the_picture_before_stays_until_the_new_script_has_answered() {
    let mut party = Party::new(two_songs());
    let scripts = party.scripts();
    party
        .cx
        .update(|_, cx| scripts.update(cx, |scripts, _| scripts.begin_trying()));
    let change = |party: &mut Party, script: &str| {
        let mut ready = ready_script("a", "top", script, &[]);
        ready.hash = "same".to_owned();
        party
            .cx
            .update(|_, cx| scripts.update(cx, |scripts, cx| scripts.turn_on(ready, cx)));
    };
    let shapes = |party: &mut Party| party.cx.read(|cx| scripts.read(cx).shapes());
    change(
        &mut party,
        "function hear() { return { parts: [{ name: 'a', shapes: [{ circle: [50, 50, 9] }] }] }; }",
    );
    party.sing("Moon");
    party.settle_scripts();
    assert_eq!(shapes(&mut party), 1);
    // It works until its time is over.
    change(&mut party, "function hear() { for (;;); }");
    party.cx.run_until_parked_with_frame();
    assert_eq!(shapes(&mut party), 1);
    party.settle_scripts();
    assert_eq!(shapes(&mut party), 0);
}

#[test]
fn a_mistake_that_comes_later_in_the_song_is_told() {
    let mut party = Party::trying(&said("one"));
    party.sing("Moon");
    party.stage_says("one");
    let breaks = "function hear(event) {
        if (event.bar > 0) lamps.push(1);
        return { parts: [{ name: 'a', shapes: [{ text: 'later', at: [50, 20] }] }] };
    }";
    party.save("a.png", png([255; 3]));
    party.save("script.js", breaks);
    party.stage_says("later");
    assert_eq!(party.found(), None);
    for _ in 0..6 {
        party.play(ms(500));
        party.settle_scripts();
    }
    assert_eq!(
        party.wrong()[..2],
        ["ReferenceError: lamps is not defined", "script.js, line 2"]
    );
    // A new picture does not put the script right.
    let told = party.terminal().len();
    party.save("a.png", png([0; 3]));
    party.wait_until(|party| party.terminal().len() == told + 2);
    assert!(party.wrong()[0].contains("lamps is not defined"));
    // It is over with the next one that is good, and is not told again.
    let told = party.terminal().len();
    party.save("script.js", said("good"));
    party.stage_says("good");
    assert_eq!(party.found(), None);
    assert_eq!(party.terminal().len(), told + 1);
    // The same mistake once more is a new one.
    party.save("script.js", breaks.replace("later", "again"));
    party.stage_says("again");
    for _ in 0..6 {
        party.play(ms(500));
        party.settle_scripts();
    }
    assert!(party.wrong()[0].contains("lamps is not defined"));
    assert_eq!(party.terminal().len(), told + 3);
}

#[test]
fn a_look_changes_with_its_file_and_keeps_its_rules() {
    let mut party = Party::opens_to_try(Folder::new(), &said("one"));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    party.save(
        "look.json",
        json!({"colors": colors_json(COLORS)}).to_string(),
    );
    party.save("plugin.json", manifest(&json!({"look": "look.json"})));
    let accent = |party: &mut Party| party.cx.read(theme::accent);
    let usual = accent(&mut party);
    party.wait_until(|party| accent(party) != usual);
    let mine = accent(&mut party);
    let mut close = COLORS;
    close[3] = "#606060";
    let look = json!({"colors": colors_json(close)});
    party.save("look.json", serde_json::to_string_pretty(&look).unwrap());
    let wrong = party.wrong();
    assert!(
        wrong[0].contains("muted is too close to background"),
        "{wrong:?}"
    );
    assert!(wrong[1].starts_with("look.json, line "), "{wrong:?}");
    assert_eq!(accent(&mut party), mine);
    party.save("plugin.json", manifest(&json!({})));
    party.wait_until(|party| accent(party) == usual);
    // Without its script, the package is only a look.
    party.save(
        "plugin.json",
        manifest(&json!({"look": "look.json", "script": null, "place": null})),
    );
    party.save(
        "look.json",
        json!({"colors": colors_json(COLORS)}).to_string(),
    );
    party.wait_until(|party| accent(party) == mine);
    assert_eq!(party.scripts_on(), [""; 0]);
}

#[test]
fn what_was_tried_before_is_gone_with_the_next_start() {
    let mut party = Party::opens_to_try(two_songs(), &said("one"));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    // All off is only for this time.
    party.press(&format!("shift-{}", command("x")));
    assert_eq!(party.scripts_on(), [""; 0]);
    let other = party.folder.0.join("other");
    fs::create_dir_all(&other).unwrap();
    let top = json!({"id": "other", "name": "Other", "place": "top"});
    fs::write(other.join("plugin.json"), manifest(&top)).unwrap();
    fs::write(other.join("script.js"), said("two")).unwrap();
    let room = english();
    room.lock().unwrap().to_try = Some(other);
    let mut party = again(party, room);
    party.wait_until(|party| party.scripts_on() == ["Other"]);
    party.settle();
    let plugins = party.plugins();
    let names = party.cx.read(|cx| {
        let added = plugins.read(cx).added().iter();
        added.map(|one| one.name().english).collect::<Vec<_>>()
    });
    assert_eq!(names, ["Other"]);
    // The same one again stays.
    let room = english();
    room.lock().unwrap().to_try = Some(party.folder.0.join("other"));
    let mut party = again(party, room);
    party.wait_until(|party| party.scripts_on() == ["Other"]);
}

/// Also while the folder has a mistake, so that nobody takes another plugin for their own.
#[test]
fn what_is_on_by_the_settings_does_not_show_while_somebody_tries_one() {
    let mut party = Party::new(two_songs());
    party.add_plugin(&crate::plugins::tests::scripted(
        "added",
        "top",
        "function hear() {}",
        &[],
    ));
    assert_eq!(party.scripts_on(), ["added"]);
    let made = party.folder.0.join("made");
    fs::create_dir_all(&made).unwrap();
    fs::write(made.join("plugin.json"), "{}").unwrap();
    let room = english();
    room.lock().unwrap().to_try = Some(made);
    let mut party = again(party, room);
    party.wrong();
    party.settle();
    assert_eq!(party.scripts_on(), [""; 0]);
    // Without the folder, it is there again.
    let mut party = again(party, english());
    party.wait_until(|party| party.scripts_on() == ["added"]);
}

#[test]
fn a_file_from_somebody_else_still_asks() {
    let mut party = Party::opens_to_try(two_songs(), &said("one"));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    let file = crate::plugins::tests::scripted("dropped", "top", "function hear() {}", &[]);
    let offer = party.offer(&file);
    assert!(!offer.is_empty());
    assert_eq!(party.scripts_on(), ["Mine"]);
}

#[test]
fn without_its_library_the_terminal_hears_why_nothing_shows() {
    let folder = two_songs();
    fs::write(folder.0.join("data"), "no folder").unwrap();
    let room = english();
    room.lock().unwrap().to_try = Some(folder.0.join("made"));
    let mut party = Party::open(folder, None, room);
    party.wait_until(|party| !party.terminal().is_empty());
    assert_eq!(party.terminal(), [words::TRY_IS_OPEN.english]);
}

/// What is wrong stands below the words of the song, each part in its own colour.
#[test]
fn a_mistake_is_drawn_below_the_lyrics() {
    let folder = two_songs();
    let made = folder.0.join("made");
    fs::create_dir_all(&made).unwrap();
    let start = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/start-here");
    for name in ["plugin.json", "script.js", "krathong.png"] {
        fs::copy(start.join(name), made.join(name)).unwrap();
    }
    let room = english();
    room.lock().unwrap().to_try = Some(made);
    let (mut party, mut screen) = drawn_party_in(folder, room);
    party.use_sound_font();
    party.add_folder();
    party.wait_until(|party| party.scripts_on() == ["My stage"]);
    party.sing("Moon");
    party.play(ms(1000));
    party.settle_scripts();
    // Waiting makes late frames, and a computer with those draws less of a song that moves. It stands still from the next sound on.
    party.press("space");
    party.play(ms(20));
    let before = picture(&mut party, &mut screen);
    let script = fs::read_to_string(start.join("script.js")).unwrap();
    let wrong = script.replace("color: MOON }", "color: \"moon\" }");
    assert_ne!(wrong, script);
    party.save("script.js", wrong);
    party.wrong();
    for _ in 0..4 {
        party.cx.advance_clock(ms(100));
        party.cx.run_until_parked_with_frame();
    }
    let shown = picture(&mut party, &mut screen);
    let band = party.cx.debug_bounds("found").unwrap();
    // The middle of the current line is at 42 of 100, and the next line ends above 65.
    assert!(band.top() > px(600. * 0.75), "{band:?}");
    assert_eq!(band.bottom(), px(600.));
    for color in [SURFACE, DANGER, TEXT, MUTED] {
        assert!(shown.count(band, color) > 0, "{color:x?}");
    }
    assert_eq!(before.count(band, DANGER), 0);
    // The stage is the one from before.
    let sky = Bounds::new(gpui::point(px(5.), px(150.)), size(px(40.), px(40.)));
    let night = [0x30, 0x14, 0x0E];
    assert!(before.count(sky, night) > 1000 && shown.count(sky, night) > 1000);
}

/// Somebody who saves one picture after the other makes no flash either.
#[test]
fn pictures_that_change_quickly_are_held_back() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.use_sound_font();
    party.add_folder();
    let scripts = party.scripts();
    party
        .cx
        .update(|_, cx| scripts.update(cx, |scripts, _| scripts.begin_trying()));
    let draws = "function hear() { return { parts: [{ name: 'a', shapes: [{ image: 'a.png', at: [0, 0, 300, 100] }] }] }; }";
    let save = |party: &mut Party, color| {
        let mut ready = ready_script("a", "top", draws, &[("a.png", &png(color))]);
        ready.hash = "same".to_owned();
        party
            .cx
            .update(|_, cx| scripts.update(cx, |scripts, cx| scripts.turn_on(ready, cx)));
    };
    save(&mut party, [0; 3]);
    party.sing("Moon");
    party.settle_scripts();
    let corner = Bounds::new(gpui::point(px(0.), px(560.)), size(px(40.), px(40.)));
    let (mut was_bright, mut rises) = (false, 0);
    for step in 0..10 {
        save(&mut party, [if step % 2 == 0 { 255 } else { 0 }; 3]);
        party.play(ms(90));
        party.settle_scripts();
        let is_bright = picture(&mut party, &mut screen).count(corner, [255; 3]) > 0;
        rises += usize::from(is_bright && !was_bright);
        was_bright = is_bright;
    }
    // Five times in less than a second were wanted.
    assert!((1..=2).contains(&rises), "{rises}");
}

#[test]
fn a_script_that_was_stopped_is_well_with_the_next_song() {
    let breaks = "let song; function hear(event) {
        if (event.what === 'start') song = event.number;
        if (event.what === 'line' && song === 0) lamps.push(1);
    }";
    let mut party = Party::trying(breaks);
    party.sing("Moon");
    for _ in 0..8 {
        party.play(ms(500));
        party.settle_scripts();
    }
    assert!(party.wrong()[0].contains("lamps is not defined"));
    party.sing("Sun");
    party.wait_until(|party| {
        party.cx.run_until_parked_with_frame();
        party.found().is_none()
    });
}

#[test]
fn a_package_that_cannot_be_kept_says_so() {
    let folder = two_songs();
    let data = folder.0.join("data");
    fs::create_dir_all(&data).unwrap();
    // The place for the copies is a file.
    fs::write(data.join("plugins"), "no folder").unwrap();
    let mut party = Party::opens_to_try(folder, &said("one"));
    assert!(party.wrong()[0].starts_with("Cannot keep the plugin"));
    assert!(
        party
            .terminal()
            .last()
            .unwrap()
            .starts_with("Cannot keep the plugin")
    );
}

#[test]
fn a_deleted_name_goes_out_of_the_evening() {
    let mut party = Party::trying(&said("one"));
    let scripts = party.scripts();
    let singers = |party: &mut Party| {
        party.cx.read(|cx| {
            let none = serde_json::Map::new();
            let told = scripts.read(cx).told_to_new(&none, &Value::Null, cx);
            let singers = told.into_iter().filter_map(|event| match event.what {
                What::Start { singer, .. } => Some(singer),
                _ => None,
            });
            singers.collect::<Vec<_>>()
        })
    };
    party.cx.update(|_, cx| {
        scripts.update(cx, |scripts, cx| {
            scripts.begin_song(sung_by("Nan"), Tuning::default(), cx);
            scripts.end_song(Some(50), cx);
            scripts.begin_song(sung_by("Malee"), Tuning::default(), cx);
        });
    });
    assert_eq!(singers(&mut party), ["Nan", "Malee"]);
    let forget = |party: &mut Party, name: &str| {
        party
            .cx
            .update(|_, cx| scripts.update(cx, |scripts, cx| scripts.forget_name(name, cx)));
    };
    forget(&mut party, "nan");
    assert_eq!(singers(&mut party), ["", "Malee"]);
    let window = party.window.clone();
    party
        .cx
        .update(|_, cx| window.update(cx, |window, cx| window.change_stage(cx)));
    // The app says by itself that nobody sings the one that is on.
    assert_eq!(singers(&mut party), ["", ""]);
}

fn sung_by(singer: &str) -> Song {
    Song {
        singer: singer.to_owned(),
        ..Song::default()
    }
}

/// What a script asked to remember a moment ago is there for the one that takes its place, and its keys still work.
#[test]
fn a_changed_script_keeps_what_it_remembers_and_its_keys() {
    let counts = "let count = 0, has_asked = false;
        function hear(event) {
            if (event.what === 'start') count = event.remembered ?? 0;
            if (event.what === 'key') count++;
            if (event.what !== 'start' && event.what !== 'key') return;
            const parts = [{ name: 'a', shapes: [{ text: 'WORD ' + count, at: [50, 20] }] }];
            if (has_asked) return { parts, remember: count };
            has_asked = true;
            return { parts, remember: count, keys: ['F1'] };
        }";
    let mut party = Party::trying(&counts.replace("WORD", "one"));
    party.sing("Moon");
    assert_eq!(party.stage_says("one"), "one 0");
    party.end_with(70);
    party.sing("Sun");
    party.stage_says("one 0");
    party.press("f1");
    party.press("f1");
    assert_eq!(party.stage_says("one 2"), "one 2");
    party.save("script.js", counts.replace("WORD", "other"));
    assert_eq!(party.stage_says("other"), "other 2");
    // It asked for the key with the first song of the evening, and not again.
    party.press("f1");
    assert_eq!(party.stage_says("other 3"), "other 3");
    // With another picture only, the same script goes on.
    party.save("a.look", "nothing");
    party.save("plugin.json", manifest(&json!({"version": "2"})));
    let told = party.terminal().len();
    party.wait_until(|party| party.terminal().len() > told);
    party.settle();
    party.press("f1");
    assert_eq!(party.stage_says("other 4"), "other 4");
}

/// Nobody was asked, so nobody said yes.
#[test]
fn what_it_may_use_needs_a_yes_also_for_the_own_package() {
    let mut party = Party::opens_to_try(Folder::new(), &said("one"));
    party.save(
        "plugin.json",
        manifest(&json!({"uses": {"microphone": true, "phones": true}})),
    );
    party.save("script.js", said("other"));
    party.wait_until(|party| party.scripts_on() == ["Mine"]);
    party.settle();
    let plugins = party.plugins();
    let allows = |party: &mut Party| {
        party.cx.read(|cx| {
            let plugins = plugins.read(cx);
            let allows = |wanted| plugins.allows(&plugins.added()[0], &wanted, cx);
            [Use::Microphone, Use::Phones].map(allows)
        })
    };
    assert_eq!(allows(&mut party), [false, false]);
    for (wanted, expected) in [
        (Use::Phones, [false, true]),
        (Use::Microphone, [true, true]),
    ] {
        party.cx.update(|_, cx| {
            plugins.update(cx, |plugins, cx| {
                let added = plugins.added()[0].clone();
                plugins.allow(&added, &wanted, true, cx);
            });
        });
        assert_eq!(allows(&mut party), expected);
    }
    // That yes stays with the next change.
    let told = party.terminal().len();
    party.save("script.js", said("third"));
    party.wait_until(|party| party.terminal().len() > told);
    party.settle();
    assert_eq!(allows(&mut party), [true, true]);
}
