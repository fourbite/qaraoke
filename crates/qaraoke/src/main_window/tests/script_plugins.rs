//! Scripts from the settings: the question, turning on and off, what a row says, and what was answered.

use qaraoke_plugins::{
    hash_of,
    script::{Drawn, Tuning, What},
};
use serde_json::{Value, json};

use super::{
    phones::new_code_key,
    plugins_page::{again, crashed, english, package, questions},
    *,
};
use crate::{
    plugins::{
        Plugins,
        tests::{COLORS, colors_json, zip},
    },
    plugins_page::PluginsPage,
    scripts::Song,
};

/// Says what it got with the start of the song, and how many starts it has heard.
const SAYS: &str = "let starts = 0;
    function hear(event) {
        if (event.what !== 'start') return;
        starts += 1;
        const text = event.title + starts + JSON.stringify(event.settings);
        return {parts: [{name: 'a', shapes: [{text, at: [0, 0]}]}]};
    }";

/// It has three letters at least.
fn id_of(name: &str) -> String {
    format!("{:-<3}", name.to_lowercase())
}

/// A package with this script and no look.
fn only_script(name: &str, place: &str, more: &Value, script: &str) -> Vec<u8> {
    let mut manifest = json!({
        "api": 1, "id": id_of(name), "name": name, "about": "Draws", "version": "1",
        "by": "Somebody", "license": "CC0-1.0", "script": "script.js", "place": place,
    });
    for (field, value) in more.as_object().unwrap() {
        manifest[field] = value.clone();
    }
    zip(&[
        ("plugin.json", manifest.to_string().as_bytes()),
        ("script.js", script.as_bytes()),
    ])
}

fn says(name: &str, place: &str) -> Vec<u8> {
    only_script(name, place, &json!({}), SAYS)
}

/// The same with a look.
fn with_look(name: &str, place: &str) -> Vec<u8> {
    let manifest = json!({
        "api": 1, "id": id_of(name), "name": name, "about": "Draws", "version": "1",
        "by": "Somebody", "license": "CC0-1.0", "script": "script.js", "place": place, "look": "look.json",
    });
    let look = json!({"colors": colors_json(COLORS)});
    zip(&[
        ("plugin.json", manifest.to_string().as_bytes()),
        ("look.json", look.to_string().as_bytes()),
        ("script.js", SAYS.as_bytes()),
    ])
}

impl Party {
    fn with_plugins(packages: &[Vec<u8>]) -> Self {
        let folder = two_songs();
        let sound_font = folder.sound_font();
        let mut party = Self::start(folder, Some(sound_font), english());
        party.add_folder();
        packages.iter().for_each(|file| party.add_plugin(file));
        party
    }

    fn act<T>(&mut self, act: impl FnOnce(&mut Plugins, &mut Context<Plugins>) -> T) -> T {
        let plugins = self.plugins();
        self.cx.update(|_, cx| plugins.update(cx, act))
    }

    /// What the settings have as on: the look and the scripts, without their places.
    fn kept_on(&mut self) -> (String, Vec<String>) {
        let scripts = self.setting("scripts").unwrap_or_default();
        let hashes = scripts.split_whitespace();
        let hashes = hashes.map(|one| one.split_once(':').unwrap().0.to_owned());
        let hashes = hashes.collect();
        (self.setting("look").unwrap_or_default(), hashes)
    }

    fn end_at(&mut self, name: &str) -> String {
        self.line_of(name).end
    }
}

#[test]
fn a_script_runs_after_the_question_and_a_yes() {
    let mut party = Party::with_plugins(&[]);
    let file = says("Truck", "stage");
    let offer = party.offer(&file);
    assert_eq!(offer[1], "Draws the stage");
    assert_eq!(offer[2], "Version 1 by Somebody");
    let hears = "It hears the title, the words, who sings, the score and the queue. It can search all songs, and remember what it hears";
    assert_eq!(offer[3], hears);
    assert_eq!(offer[4], words::SCRIPT_DOES.english);
    assert_eq!(offer[5], words::uses_nothing(&[]).english);
    assert_eq!(party.scripts_on(), [""; 0]);
    party.press("escape");
    assert_eq!(party.scripts_on(), [""; 0]);
    party.add_plugin(&file);
    assert_eq!(party.scripts_on(), ["Truck"]);
    let line = party.line_of("Truck");
    assert_eq!(
        (&*line.end, &*line.below),
        ("On", "Draws the stage  Version 1 by Somebody")
    );
    party.sing("Moon");
    assert_eq!(party.heard("Truck"), "Moon1{}");
    let mut party = again(party, english());
    assert_eq!(party.scripts_on(), ["Truck"]);

    // A yes from before the question said what a script does is none.
    let old = json!({"hash": hash_of(&file), "by": "Somebody", "question": 2}).to_string();
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, _| host.set_setting("plugin:truck", &old));
    });
    let mut party = again(party, english());
    assert_eq!(party.scripts_on(), [""; 0]);
    assert_eq!(party.kept_on(), (String::new(), vec![]));
    party.open_plugins();
    party.press("right");
    party.settle();
    assert!(!party.page(PluginsPage::shown_offer).is_empty());
    party.press("enter");
    party.settle();
    assert_eq!(party.scripts_on(), ["Truck"]);
}

#[test]
fn the_question_says_where_it_draws_and_who_goes() {
    let mut party = Party::with_plugins(&[says("Truck", "stage"), says("Sky", "background")]);
    for (place, kind, goes) in [
        (
            "stage",
            "Draws the stage",
            Some("Takes the stage from Truck"),
        ),
        (
            "background",
            "Draws the background",
            Some("Takes the background from Sky"),
        ),
        ("top", "Draws on top", None),
    ] {
        let offer = party.offer(&says("New", place));
        assert_eq!(offer[1], kind);
        let said = offer.iter().find(|line| line.starts_with("Takes the"));
        assert_eq!(said.map(String::as_str), goes);
        party.press("escape");
    }
    // Another version of it goes anyway, and so does the very same file.
    let newer = only_script("Truck", "stage", &json!({"version": "2"}), SAYS);
    for file in [newer, says("Truck", "stage")] {
        let offer = party.offer(&file);
        let takes = |line: &&String| line.starts_with("Takes the stage");
        assert_eq!(offer.iter().find(takes), None);
        party.press("escape");
    }
}

#[test]
fn one_that_goes_takes_nothing_of_another_one_along() {
    let (fair, zoo) = (
        with_look("Fair", "stage"),
        package(&json!({"id": "zoo", "name": "Zoo"})),
    );
    let mut party = Party::with_plugins(&[fair.clone(), zoo.clone()]);
    let (fair, zoo) = (hash_of(&fair), hash_of(&zoo));
    // The script of one, and the look of the other.
    assert_eq!(party.kept_on(), (zoo.clone(), vec![fair.clone()]));
    assert_eq!(party.count_on(), 2);
    let below = "Only what it draws is on. Its look is off";
    assert_eq!(party.line_of("Fair").below, below);
    // It is the same after a start, and when all were off.
    let mut party = again(party, english());
    for _ in 0..2 {
        assert_eq!(party.kept_on(), (zoo.clone(), vec![fair.clone()]));
        assert_eq!(party.scripts_on(), ["Fair"]);
        assert!(party.looks_other());
        party.press(&command("shift-x"));
        party.press(&command("shift-x"));
        party.settle();
    }
    party.act(|plugins, cx| plugins.set_on(&fair, false, cx));
    assert_eq!(party.kept_on(), (zoo.clone(), vec![]));
    assert!(party.looks_other() && party.scripts_on().is_empty());
    party.act(|plugins, cx| plugins.set_on(&fair, true, cx));
    party.settle();
    assert_eq!(party.kept_on(), (fair.clone(), vec![fair.clone()]));
    // The look that went is off, and taking it away changes nothing.
    party.act(|plugins, cx| plugins.remove(&zoo, cx));
    party.settle();
    assert!(party.looks_other() && party.scripts_on() == ["Fair"]);
    party.act(|plugins, cx| plugins.remove(&fair, cx));
    party.settle();
    assert_eq!(party.kept_on(), (String::new(), vec![]));
    assert!(!party.looks_other() && party.scripts_on().is_empty());
    assert_eq!(party.setting("plugin:fair").as_deref(), Some(""));
}

#[test]
fn a_new_version_takes_all_of_the_old_one_with_it() {
    let look = |version: &str| package(&json!({"version": version}));
    let script = |version| only_script("Fair", "stage", &json!({"version": version}), SAYS);
    let both = |version| package(&json!({"version": version, "script": "script.js"}));
    for are_off in [false, true] {
        for (old, new) in [
            (look("1"), script("2")),
            (script("1"), look("2")),
            (both("1"), look("2")),
            (both("1"), script("2")),
        ] {
            let mut party = Party::with_plugins(&[old]);
            if are_off {
                party.press(&command("shift-x"));
            }
            party.add_plugin(&new);
            let hash = hash_of(&new);
            let is_look = new == look("2");
            let (on, scripts) = party.kept_on();
            assert_eq!(on, if is_look { &*hash } else { "" });
            assert_eq!(scripts, if is_look { vec![] } else { vec![hash] });
            assert_eq!((party.copies().len(), party.count_on()), (1, 1));
            assert_eq!(party.looks_other(), is_look && !are_off);
            let count = usize::from(!is_look && !are_off);
            assert_eq!(party.scripts_on().len(), count);
        }
    }
}

#[test]
fn a_new_version_takes_a_damaged_old_one_with_it() {
    let old = says("Truck", "stage");
    let party = Party::with_plugins(&[old]);
    let copy = party.folder.0.join("data/plugins");
    let copy = copy.join(party.copies().remove(0));
    fs::write(copy, "broken").unwrap();
    let mut party = again(party, english());
    let new = only_script("Truck", "top", &json!({"version": "2"}), SAYS);
    party.add_plugin(&new);
    assert_eq!(party.kept_on().1, [hash_of(&new)]);
}

#[test]
fn two_that_are_turned_on_at_once_are_both_on() {
    let files = ["A", "B", "C"].map(|name| says(name, "top"));
    let [a, b, c] = files.each_ref().map(|file| hash_of(file));
    let mut party = Party::with_plugins(&files);
    party.act(|plugins, cx| {
        plugins.set_on(&a, false, cx);
        plugins.set_on(&b, false, cx);
        plugins.set_on(&b, true, cx);
        plugins.set_on(&a, true, cx);
        // Nobody waits for it twice.
        plugins.set_on(&a, true, cx);
    });
    party.settle();
    assert_eq!(party.scripts_on(), ["C", "B", "A"]);
    // While those of the last time still open.
    party.act(|plugins, cx| {
        plugins.set_on(&a, false, cx);
        assert_eq!(plugins.toggle_all(cx).ok(), Some(true));
        assert_eq!(plugins.toggle_all(cx).ok(), Some(false));
        plugins.set_on(&a, true, cx);
        assert!(plugins.is_busy());
    });
    party.settle();
    assert_eq!(party.scripts_on(), ["C", "B", "A"]);
    assert_eq!(party.kept_on().1, [c.clone(), b.clone(), a.clone()]);
    // One that is taken back before it is there does not come, and the next one does.
    party.act(|plugins, cx| {
        plugins.set_on(&a, false, cx);
        plugins.set_on(&b, false, cx);
        plugins.set_on(&a, true, cx);
        plugins.set_on(&b, true, cx);
        plugins.set_on(&a, false, cx);
    });
    party.settle();
    assert_eq!(party.kept_on().1, [c, b]);
}

#[test]
fn all_off_forgets_what_only_comes_back_and_keeps_what_was_asked_for() {
    let files = ["A", "B", "C"].map(|name| says(name, "top"));
    let [a, b, c] = files.each_ref().map(|file| hash_of(file));
    let mut party = Party::with_plugins(&files);
    let toggle = |plugins: &mut Plugins, cx: &mut Context<Plugins>, are_off| {
        assert_eq!(plugins.toggle_all(cx).ok(), Some(are_off));
    };
    party.act(|plugins, cx| {
        plugins.set_on(&c, false, cx);
        toggle(plugins, cx, true);
        // One is at work and the other one waits.
        toggle(plugins, cx, false);
        assert!(plugins.is_busy());
        toggle(plugins, cx, true);
        assert!(!plugins.is_busy(), "nobody asked for these");
        // Somebody asks for one behind them.
        toggle(plugins, cx, false);
        plugins.set_on(&c, true, cx);
        toggle(plugins, cx, true);
        assert!(plugins.is_busy());
    });
    party.settle();
    assert_eq!(party.scripts_on(), [""; 0]);
    assert_eq!(party.kept_on().1, [a.clone(), b.clone(), c.clone()]);
    // Now that one is at work, and they wait.
    party.act(|plugins, cx| {
        plugins.set_on(&c, false, cx);
        plugins.set_on(&c, true, cx);
        toggle(plugins, cx, false);
        toggle(plugins, cx, true);
        assert!(plugins.is_busy());
    });
    party.settle();
    assert_eq!(party.scripts_on(), [""; 0]);
    assert_eq!(party.kept_on().1, [a, b, c]);
    party.press(&command("shift-x"));
    party.settle();
    assert_eq!(party.scripts_on(), ["A", "B", "C"]);
}

#[test]
fn a_yes_waits_until_the_folder_is_known() {
    let old = says("Truck", "stage");
    let mut party = Party::with_plugins(&[old]);
    let new = only_script("Truck", "stage", &json!({"version": "2"}), SAYS);
    let (first, second) = (
        party.write_plugin("first", &new),
        party.write_plugin("second", &says("Other", "top")),
    );
    let (window, data) = (party.window.clone(), party.folder.0.join("data"));
    // As the app has them before it looked into the folder.
    let plugins = party.cx.update(|_, cx| {
        let window = window.read(cx);
        let (host, player) = (window.host.clone(), window.player.clone());
        let (scripts, countdown) = (window.scripts.clone(), window.countdown.clone());
        cx.new(|cx| Plugins::new(&data, host, player, scripts, &countdown, cx))
    });
    let yes = |party: &mut Party, file: PathBuf| {
        party
            .cx
            .update(|_, cx| plugins.update(cx, |plugins, cx| plugins.look_at(file, cx)));
        party.wait_until(|party| party.cx.read(|cx| plugins.read(cx).offer().is_some()));
        party.cx.update(|_, cx| {
            plugins.update(cx, |plugins, cx| {
                plugins.accept(cx);
                // Whoever closes the page takes nothing back.
                plugins.close();
                assert!(plugins.is_busy());
            });
        });
    };
    yes(&mut party, first);
    yes(&mut party, second);
    party.cx.run_until_parked();
    assert_eq!(party.copies().len(), 1, "nothing is written yet");
    party
        .cx
        .update(|_, cx| plugins.update(cx, Plugins::restore));
    party.wait_until(|party| {
        party.cx.read(|cx| {
            let plugins = plugins.read(cx);
            !plugins.is_busy() && !plugins.is_tidying()
        })
    });
    let all = [hash_of(&new), hash_of(&says("Other", "top"))];
    assert_eq!(party.kept_on().1, all);
    assert_eq!(party.copies().len(), 2);
}

#[test]
fn one_key_stops_all_scripts_and_brings_them_back_in_their_order() {
    let mut party = Party::with_plugins(&[
        says("Zoo", "top"),
        says("Truck", "stage"),
        with_look("Ant", "top"),
    ]);
    let all = ["Truck", "Zoo", "Ant"];
    assert_eq!(party.scripts_on(), all);
    let key = command("shift-x");
    party.press(&key);
    assert_eq!(party.scripts_on(), [""; 0]);
    assert_eq!(party.end_at("Zoo"), "Paused");
    party.press(&key);
    party.settle();
    assert_eq!(party.scripts_on(), all);
    let mut party = again(party, english());
    assert_eq!(party.scripts_on(), all);

    // After a crash with only scripts, too.
    party.act(|plugins, cx| {
        let ant = plugins.added()[0].hash.clone();
        plugins.remove(&ant, cx);
    });
    party.settle();
    let mut party = again(party, crashed("QK-0001"));
    assert_eq!(party.scripts_on(), [""; 0]);
    let line = words::without_plugins(true).english;
    assert_eq!(party.picker_line(), Some(line));
    party.press(&key);
    party.settle();
    assert_eq!(party.scripts_on(), ["Truck", "Zoo"]);
}

#[test]
fn a_look_and_its_script_count_as_one() {
    let mut party = Party::with_plugins(&[with_look("Fair", "top")]);
    assert_eq!(party.count_on(), 1);
    let (window, data) = (party.window.clone(), party.folder.0.join("data"));
    let counts = party.cx.update(|_, cx| {
        let window = window.read(cx);
        let (host, player) = (window.host.clone(), window.player.clone());
        let (scripts, countdown) = (window.scripts.clone(), window.countdown.clone());
        let known = window.plugins.read(cx).count_for_report(cx);
        let plugins = cx.new(|cx| Plugins::new(&data, host, player, scripts, &countdown, cx));
        [known, plugins.read(cx).count_for_report(cx)]
    });
    assert_eq!(counts, [1, 1]);
}

#[test]
fn a_backup_brings_no_script_and_leaves_those_that_run() {
    let (truck, zoo) = (says("Truck", "stage"), says("Zoo", "top"));
    // The look of another one is on too, and says nothing about the scripts.
    let mut party = Party::with_plugins(&[truck, zoo.clone(), package(&json!({}))]);
    party.sing("Moon");
    party.settle_scripts();
    party.play(ms(60_000));
    party.press("escape");
    let window = party.window.clone();
    let host = party.cx.read(|cx| window.read(cx).host.clone());
    party.wait_until(|party| party.cx.read(|cx| host.read(cx).is_silent()));
    let backup = party.cx.update(|_, cx| {
        let backup = host.read(cx).back_up().unwrap();
        backup.wait(|_| true).unwrap()
    });
    // This one was on when the backup was made.
    party.act(|plugins, cx| plugins.set_on(&hash_of(&zoo), false, cx));
    let kept = party.kept_on();
    party.cx.update(|_, cx| {
        host.update(cx, |host, cx| assert!(host.bring_back(backup, cx)));
    });
    party.wait_until(Party::has_library);
    party.settle();
    assert_eq!(party.kept_on(), kept);
    assert_eq!(party.scripts_on(), ["Truck"]);
    assert!(party.looks_other());
    // One that began again would have no picture before its next song.
    let scripts = party.scripts();
    let picture = party.cx.read(|cx| scripts.read(cx).picture_of("Truck"));
    assert!(picture.is_some());
}

#[test]
fn a_fifth_on_top_is_kept_and_off() {
    let names = ["A", "B", "C", "D"];
    let mut party = Party::with_plugins(&names.map(|name| says(name, "top")));
    let stays_off = words::STAYS_OFF.english.to_owned();
    // One of the four needs no more room, and neither does its next version or one in another place.
    let newer = only_script("A", "top", &json!({"version": "2"}), SAYS);
    for file in [says("A", "top"), newer, says("E", "stage")] {
        assert!(!party.offer(&file).contains(&stays_off));
        party.press("escape");
    }
    assert!(party.offer(&with_look("E", "top")).contains(&stays_off));
    party.press("escape");
    party.add_plugin(&with_look("E", "top"));
    let why = "Four plugins draw on top already, so this one is off. Turn one of them off first";
    assert_eq!(party.said_there().as_deref(), Some(why));
    assert_eq!(party.end_at("E"), "Off");
    assert_eq!((party.copies().len(), party.count_on()), (5, 4));
    // All of it is off, not only what has no room.
    assert!(!party.looks_other());
    assert_eq!(party.scripts_on(), names);
    party.press("right");
    party.settle();
    assert_eq!(party.said_there().as_deref(), Some(why));
    party.press("up left down right");
    party.settle();
    assert_eq!(party.scripts_on(), ["A", "B", "C", "E"]);
    assert!(party.looks_other() && party.said_there().is_none());
}

#[test]
fn a_stage_that_went_for_another_one_says_so() {
    let mut party = Party::with_plugins(&[says("Truck", "stage"), says("Boat", "stage")]);
    assert_eq!(party.scripts_on(), ["Boat"]);
    let gone = "Its stage is off. Boat has that now";
    let line = party.line_of("Truck");
    assert_eq!((&*line.end, &*line.below), ("Off", gone));
    party.press("down enter");
    assert_eq!(party.line_of(words::USE_PLUGIN.english).below, gone);
    party.press("right");
    party.settle();
    assert_eq!(party.scripts_on(), ["Truck"]);
    let below = party.line_of(words::USE_PLUGIN.english).below;
    assert_eq!(below, "Draws the stage");
    // Who turns it off knows why.
    party.press("left escape");
    assert_eq!(party.end_at("Truck"), "Off");
    let below = party.line_of("Truck").below;
    assert_eq!(below, "Draws the stage  Version 1 by Somebody");
}

#[test]
fn a_row_names_who_has_the_stage_now() {
    let files = ["Truck", "Boat", "Train"].map(|name| says(name, "stage"));
    let [truck, boat, train] = files.each_ref().map(|file| hash_of(file));
    let mut party = Party::with_plugins(&files[..2]);
    let set = |party: &mut Party, hash: &str, is_on| {
        party.act(|plugins, cx| plugins.set_on(hash, is_on, cx));
        party.settle();
        party.line_of("Truck").below
    };
    let usual = "Draws the stage  Version 1 by Somebody";
    assert_eq!(set(&mut party, &boat, false), usual, "nobody has it");
    let of_boat = "Its stage is off. Boat has that now";
    assert_eq!(set(&mut party, &boat, true), of_boat);
    party.add_plugin(&files[2]);
    let of_train = "Its stage is off. Train has that now";
    assert_eq!(party.line_of("Truck").below, of_train);
    assert_eq!(party.line_of("Boat").below, of_train);
    // Who turned it off knows why, whoever has the stage.
    set(&mut party, &truck, true);
    assert_eq!(set(&mut party, &truck, false), usual);
    assert_eq!(set(&mut party, &train, true), usual);
}

#[test]
fn a_look_without_its_stage_says_so_also_after_a_start() {
    let boat = says("Boat", "stage");
    let party = Party::with_plugins(&[with_look("Truck", "stage"), boat.clone()]);
    let mut party = again(party, english());
    party.open_plugins();
    let line = party.line_of("Truck");
    let gone = "Its stage is off. Boat has that now";
    assert_eq!((&*line.end, &*line.below), ("On", gone));
    party.act(|plugins, cx| plugins.set_on(&hash_of(&boat), false, cx));
    let below = party.line_of("Truck").below;
    assert_eq!(below, "Only its look is on. What it draws is off");
}

#[test]
fn turning_on_is_taken_back_while_it_opens() {
    let truck = says("Truck", "stage");
    let mut party = Party::with_plugins(std::slice::from_ref(&truck));
    party.press("left");
    assert_eq!(party.scripts_on(), [""; 0]);
    let page = party.plugins_page().unwrap();
    for (presses, on) in [(2, vec![]), (3, vec!["Truck"])] {
        party.cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                (0..presses).for_each(|_| page.change(1, false, cx));
            });
        });
        party.settle();
        assert_eq!(party.scripts_on(), on, "{presses}");
    }
}

#[test]
fn a_folder_that_cannot_be_read_turns_nothing_off() {
    let (fair, truck) = (package(&json!({})), says("Truck", "stage"));
    let party = Party::with_plugins(&[fair, truck]);
    let [folder, away] = ["data/plugins", "data/away"].map(|name| party.folder.0.join(name));
    fs::rename(&folder, &away).unwrap();
    // No system reads this as a folder.
    fs::write(&folder, "").unwrap();
    let mut party = again(party, english());
    let kept = party.kept_on();
    assert!(!kept.0.is_empty() && kept.1.len() == 1, "{kept:?}");
    let plugins = party.plugins();
    let count = party.cx.read(|cx| plugins.read(cx).count_for_report(cx));
    assert_eq!(count, 2);
    // A yes does not wait for ever, and changes nothing.
    party.add_plugin(&says("Zoo", "top"));
    let why = "Cannot keep the plugin. See if the disk still has room";
    assert_eq!(party.said_there().as_deref(), Some(why));
    assert_eq!(party.kept_on(), kept);

    fs::remove_file(&folder).unwrap();
    fs::rename(&away, &folder).unwrap();
    let mut party = again(party, english());
    assert_eq!(party.kept_on(), kept);
    assert!(party.looks_other());
    assert_eq!(party.scripts_on(), ["Truck"]);

    // Later, those that are known stay in the list.
    fs::rename(&folder, &away).unwrap();
    fs::write(&folder, "").unwrap();
    party.act(Plugins::restore);
    party.settle();
    assert_eq!((party.kept_on(), party.count_on()), (kept, 2));
}

#[test]
fn a_row_says_why_a_script_was_stopped_until_the_next_song() {
    let throws = "let title;
        function hear(event) {
            title = event.title ?? title;
            if (title === 'Moon') throw new Error('lost the words');
            return {parts: [{name: 'a', shapes: []}]};
        }";
    let bad = only_script("Bad", "stage", &json!({}), throws);
    let mut party = Party::with_plugins(&[bad]);
    party.sing("Moon");
    party.wait_until(|party| {
        party.cx.run_until_parked_with_frame();
        party.value_there().is_some()
    });
    let said = "Bad is off until the next song: it has a mistake";
    assert_eq!(party.value_there().as_deref(), Some(said));
    party.open_plugins();
    let line = party.line_of("Bad");
    let why = "Stopped until the next song: it has a mistake: Error: lost the words";
    assert_eq!((&*line.end, &*line.below), ("Stopped", why));
    // It is still on, for the next one.
    assert_eq!(party.count_on(), 1);
    party.sing("Sun");
    party.open_plugins();
    assert_eq!(party.end_at("Bad"), "On");
}

#[test]
fn a_damaged_script_can_be_turned_off_and_removed() {
    let party = Party::with_plugins(&[says("Truck", "stage")]);
    let copy = party.folder.0.join("data/plugins");
    let copy = copy.join(party.copies().remove(0));
    fs::write(copy, "broken").unwrap();
    let mut party = again(party, english());
    assert_eq!(party.scripts_on(), [""; 0]);
    party.open_plugins();
    let name = words::DAMAGED_PLUGIN.english;
    assert_eq!(party.end_at(name), "On");
    party.press("enter");
    let rows = |party: &mut Party| party.plugin_lines().len();
    assert_eq!(rows(&mut party), 2);
    party.press("left");
    assert_eq!((rows(&mut party), party.count_on()), (1, 0));
    assert_eq!(party.kept_on().1, [""; 0]);
    party.press("enter enter");
    party.settle();
    assert_eq!(party.copies(), [""; 0]);
}

#[test]
fn one_without_a_copy_keeps_no_place() {
    let names = ["A", "B", "C", "D"];
    let party = Party::with_plugins(&names.map(|name| says(name, "top")));
    let copy = hash_of(&says("B", "top"));
    let copies = party.folder.0.join("data/plugins");
    fs::remove_file(copies.join(copy).with_extension("qaraoke")).unwrap();
    let mut party = again(party, english());
    assert_eq!(party.kept_on().1.len(), 3);
    party.add_plugin(&says("E", "top"));
    assert_eq!(party.scripts_on(), ["A", "C", "D", "E"]);
    // Without the folder, there is none of them, and that is no trouble with reading it.
    fs::remove_dir_all(&copies).unwrap();
    let mut party = again(party, english());
    assert_eq!(party.kept_on(), (String::new(), vec![]));
}

#[test]
fn what_no_version_can_give_yet_is_said_and_never_allowed() {
    let uses =
        json!({"network": ["example.com"], "home": true, "phones": true, "microphone": true});
    let file = only_script("Truck", "stage", &json!({"uses": uses}), SAYS);
    let mut party = Party::with_plugins(&[]);
    let offer = party.offer(&file);
    let not_yet = offer
        .iter()
        .filter(|line| line.starts_with(words::NOT_YET.english));
    assert_eq!(not_yet.count(), 2);
    party.press("enter");
    party.settle();
    // It runs without them.
    assert_eq!(party.scripts_on(), ["Truck"]);
    party.press("enter");
    assert_eq!(party.line_of("Microphone").end, "Yes");
    assert_eq!(party.line_of("Phones of guests").end, "Yes");
    for (row, name) in ["Devices at home", "Network: example.com"]
        .into_iter()
        .enumerate()
    {
        let line = party.line_of(name);
        assert_eq!(line.end, "Not yet");
        assert_eq!(line.below, words::RUNS_WITHOUT.english);
        party.press("down right");
        assert_eq!(party.line_of(name).end, "Not yet", "{row}");
    }
    let kept: Value = serde_json::from_str(&party.setting("plugin:truck").unwrap()).unwrap();
    assert_eq!(
        (&kept["yes"], &kept["no"]),
        (&json!(["phones", "microphone"]), &json!([]))
    );
}

#[test]
fn the_answers_reach_the_start_of_a_script() {
    let file = only_script("Truck", "top", &json!({"settings": questions()}), SAYS);
    let mut party = Party::with_plugins(&[file]);
    party.sing("Moon");
    let start = r#"Moon1{"left":"Red","lamps":5,"side":"a","flags":true}"#;
    assert_eq!(party.heard("Truck"), start);
    // The stage is on the television, and the settings are here.
    party.move_to_tv();
    let start = party.heard("Truck");
    party.open_plugins();
    party.press("enter down down right down down left");
    party.cx.advance_clock(ms(699));
    assert_eq!(party.heard("Truck"), start);
    party.cx.advance_clock(ms(1));
    let changed = r#"Moon1{"left":"Red","lamps":10,"side":"a","flags":false}"#;
    assert_eq!(party.heard("Truck"), changed);
    // One that was changed back does not begin anew.
    let scripts = party.scripts();
    let shown = |party: &mut Party| party.cx.read(|cx| scripts.read(cx).picture_of("Truck"));
    let picture = shown(&mut party).unwrap();
    party.press("left left");
    party.cx.advance_clock(ms(700));
    party.settle_scripts();
    assert!(Arc::ptr_eq(&picture, &shown(&mut party).unwrap()));
    // They are there from its first start on, the next time.
    let mut party = again(party, english());
    party.sing("Moon");
    assert_eq!(party.heard("Truck"), changed);
}

/// The stage may not have shown the new song yet.
#[test]
fn another_answer_brings_no_picture_of_the_song_before() {
    let hears_moon = "function hear(event) {
        if (event.title === 'Moon') return {parts: [{name: 'a', shapes: [{rect: [0, 0, 9, 9]}]}]};
    }";
    let file = only_script(
        "Truck",
        "top",
        &json!({"settings": questions()}),
        hears_moon,
    );
    let hash = hash_of(&file);
    let mut party = Party::with_plugins(&[file]);
    party.sing("Moon");
    party.settle_scripts();
    let scripts = party.scripts();
    let layers = |party: &mut Party| {
        party.cx.run_until_parked_with_frame();
        party.cx.read(|cx| scripts.read(cx).shown().layers.len())
    };
    assert_eq!(layers(&mut party), 1);
    let lamps = |lamps: u8| json!({"lamps": lamps}).as_object().unwrap().clone();
    let named = |title: &str| Song {
        title: title.to_owned(),
        ..Song::default()
    };
    party.cx.update(|_, cx| {
        scripts.update(cx, |scripts, cx| {
            scripts.set_settings(&hash, lamps(1), cx);
        });
    });
    assert_eq!(layers(&mut party), 1, "the last picture is still there");
    // Whichever comes first.
    for is_answer_first in [false, true] {
        party.cx.update(|_, cx| {
            scripts.update(cx, |scripts, cx| {
                scripts.begin_song(named("Moon"), Tuning::default(), cx);
            });
        });
        party.settle_scripts();
        assert_eq!(layers(&mut party), 1);
        party.cx.update(|_, cx| {
            scripts.update(cx, |scripts, cx| {
                if is_answer_first {
                    scripts.set_settings(&hash, lamps(3), cx);
                }
                scripts.begin_song(named("Sun"), Tuning::default(), cx);
                scripts.set_settings(&hash, lamps(2), cx);
            });
        });
        assert_eq!(layers(&mut party), 0, "{is_answer_first}");
    }
}

/// Flashing is dangerous for some people.
#[test]
fn a_held_key_begins_a_script_anew_once_and_never_shows_an_empty_stage() {
    let light = "function hear(event) {
        if (event.what !== 'start') return;
        const color = event.settings.side === 'a' ? '#ffffff' : '#101010';
        return {parts: [{name: 'a', shapes: [{rect: [0, 0, 400, 100], color}]}]};
    }";
    let settings = json!([{"id": "side", "name": "Side", "kind": "choice", "start": "a",
        "choices": [{"id": "a", "name": "Light"}, {"id": "b", "name": "Dark"}]}]);
    let file = only_script("Lamp", "top", &json!({"settings": settings}), light);
    let mut party = Party::with_plugins(&[file]);
    party.sing("Moon");
    party.settle_scripts();
    party.move_to_tv();
    party.settle_scripts();
    party.open_plugins();
    party.press("enter down");
    let scripts = party.scripts();
    /// What is drawn of it in the next frame.
    fn color(party: &mut Party, scripts: &Entity<Scripts>) -> Option<f32> {
        party.cx.run_until_parked_with_frame();
        party.cx.read(|cx| {
            let shown = scripts.read(cx).shown();
            let layer = shown.layers.first()?;
            let shapes: Vec<Drawn> = layer.picture.at(shown.moment);
            Some(shapes.first()?.color[0])
        })
    }
    use crate::scripts::Scripts;
    for marks_repeats in [true, false] {
        let before = color(&mut party, &scripts).expect("it is there");
        let of_script = scripts.clone();
        let changes = party.changes_while_held("right", marks_repeats, move |party| {
            color(party, &of_script)
        });
        assert_eq!(changes, 0, "it stays as it was while the key is down");
        party.let_go_of("right");
        // One more, so that the answer is another one than before.
        party.press("right");
        party.cx.advance_clock(ms(700));
        party.wait_until(|party| {
            let now = color(party, &scripts);
            assert!(now.is_some(), "the stage is never empty");
            now != Some(before)
        });
        party.settle_scripts();
    }
}

/// Keeps what it has heard from the one before, and adds a word with `F1`. With `F2` it remembers a name.
const KEEPS: &str = "let kept = null;
    function hear(event) {
        if (event.what === 'start') kept = event.remembered;
        const shapes = [{text: 'has ' + JSON.stringify(kept), at: [0, 0]}];
        const answer = {keys: ['F1', 'F2'], parts: [{name: 'a', shapes}]};
        if (event.key === 'F1') answer.remember = {points: [...(kept?.points ?? []), 7]};
        if (event.key === 'F2') answer.remember = {singers: [{'พี่ Nok': 3}]};
        return answer;
    }";

fn keeps(name: &str, more: &Value) -> Vec<u8> {
    only_script(name, "top", more, KEEPS)
}

impl Party {
    /// What the script with this name was given with the start of a song.
    fn given(&mut self, name: &str) -> String {
        self.press("escape escape escape");
        self.sing("Moon");
        self.heard(name)
    }

    fn press_for_scripts(&mut self, key: &str) {
        self.press(key);
        self.settle_scripts();
    }
}

#[test]
fn what_a_script_remembers_is_there_again_and_goes_with_it() {
    let file = keeps("Count", &json!({}));
    let mut party = Party::with_plugins(std::slice::from_ref(&file));
    assert_eq!(party.given("Count"), "has null");
    party.press_for_scripts("f1");
    assert_eq!(party.setting("plugin_memory:count"), None);
    // Not with each change, and then the last one.
    party.cx.advance_clock(ms(2000));
    let kept = party.setting("plugin_memory:count").unwrap();
    let kept: Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(kept, json!({"by": "Somebody", "value": {"points": [7.0]}}));
    assert_eq!(party.given("Count"), "has {\"points\":[7]}");
    // One that is turned off has no time to wait.
    party.press_for_scripts("f1");
    party.press(&command("shift-x"));
    party.press(&command("shift-x"));
    party.settle();
    let mut party = again(party, english());
    assert_eq!(party.given("Count"), "has {\"points\":[7,7]}");
    // Nobody else gets it, also with the same name for computers.
    party.add_plugin(&keeps("Count", &json!({"by": "Another"})));
    assert_eq!(party.given("Count"), "has null");
    party.add_plugin(&keeps("Count", &json!({"version": "3"})));
    assert_eq!(party.given("Count"), "has {\"points\":[7,7]}");
    party.press_for_scripts("f1");
    let hash = party.kept_on().1.remove(0);
    party.act(|plugins, cx| plugins.remove(&hash, cx));
    party.settle();
    party.cx.advance_clock(ms(5000));
    let gone = party.setting("plugin_memory:count");
    assert_eq!(gone.as_deref(), Some(""));
    party.add_plugin(&file);
    assert_eq!(party.given("Count"), "has null");
}

#[test]
fn a_name_that_somebody_deletes_goes_out_of_what_scripts_remember() {
    let all = ["One", "Two", "Off"].map(|name| keeps(name, &json!({})));
    let mut party = Party::with_plugins(&all);
    party.given("One");
    // All of them know the name.
    party.press_for_scripts("f2");
    party.cx.advance_clock(ms(2000));
    let hashes = party.kept_on().1;
    party.act(|plugins, cx| plugins.set_on(&hashes[2], false, cx));
    let window = party.window.clone();
    let host = party.cx.read(|cx| window.read(cx).host.clone());
    let forget = |party: &mut Party, name: &str| {
        party
            .cx
            .update(|_, cx| host.update(cx, |host, cx| host.forget_singer(name, cx)));
    };
    forget(&mut party, "Malee");
    let knows = |party: &mut Party, name: &str| {
        let kept = party.setting(&format!("plugin_memory:{name}")).unwrap();
        kept.contains("Nok")
    };
    assert!(
        ["one", "two", "off"]
            .iter()
            .all(|name| knows(&mut party, name))
    );
    // One of them remembers it again just before, which is not kept yet.
    forget(&mut party, "พี่ NOK");
    assert!(
        !["one", "two", "off"]
            .iter()
            .any(|name| knows(&mut party, name))
    );
    party.cx.advance_clock(ms(5000));
    assert!(
        !["one", "two", "off"]
            .iter()
            .any(|name| knows(&mut party, name))
    );
    // It begins anew, so it has forgotten that too.
    assert_eq!(party.heard("One"), "has null");
}

impl Party {
    fn delete_name(&mut self, name: &str) {
        self.on_host(|host, cx| host.forget_singer(name, cx));
    }

    fn kept_by_count(&mut self) -> String {
        self.setting("plugin_memory:count").unwrap()
    }
}

#[test]
fn a_deleted_name_goes_out_of_what_another_maker_left() {
    let file = keeps("Count", &json!({}));
    let mut party = Party::with_plugins(std::slice::from_ref(&file));
    party.given("Count");
    party.press_for_scripts("f2");
    party.cx.advance_clock(ms(2000));
    party.add_plugin(&keeps("Count", &json!({"by": "Another"})));
    party.delete_name("Malee");
    assert!(party.kept_by_count().contains("Nok"));
    party.delete_name("พี่ Nok");
    assert!(!party.kept_by_count().contains("Nok"));
    party.add_plugin(&file);
    assert_eq!(party.given("Count"), "has null");
}

#[test]
fn a_damaged_one_takes_what_it_remembers_along() {
    let (file, other) = (keeps("Count", &json!({})), keeps("Other", &json!({})));
    let mut party = Party::with_plugins(&[other, file.clone()]);
    party.given("Count");
    party.press_for_scripts("f2");
    party.cx.advance_clock(ms(2000));
    let hash = hash_of(&file);
    let copy = party.folder.0.join("data/plugins").join(&hash);
    fs::write(copy.with_extension("qaraoke"), "broken").unwrap();
    let mut party = again(party, english());
    party.act(|plugins, cx| {
        assert!(plugins.added().iter().any(|one| one.is_damaged()));
        plugins.remove(&hash, cx);
    });
    party.settle();
    assert_eq!(party.kept_by_count(), "");
    assert_eq!(party.setting("plugin:count").as_deref(), Some(""));
    // The other one keeps its own.
    assert!(
        party
            .setting("plugin_memory:other")
            .unwrap()
            .contains("Nok")
    );
    party.add_plugin(&file);
    assert_eq!(party.given("Count"), "has null");
}

/// The library is away then, and gets what has changed when it is back.
#[test]
fn one_that_goes_while_a_backup_goes_in_takes_what_it_remembers_along() {
    let file = keeps("Count", &json!({}));
    let mut party = Party::with_plugins(std::slice::from_ref(&file));
    // It has asked for its keys then.
    party.settle_scripts();
    party.press_for_scripts("f2");
    party.cx.advance_clock(ms(2000));
    assert!(party.kept_by_count().contains("Nok"));
    party.on_host(|host, cx| {
        let backup = host.back_up().unwrap().wait(|_| true).unwrap();
        assert!(host.bring_back(backup, cx));
        assert!(!host.has_library());
    });
    party.act(|plugins, cx| plugins.remove(&hash_of(&file), cx));
    party.wait_until(Party::has_library);
    party.settle();
    assert_eq!(party.kept_by_count(), "");
}

#[test]
fn a_new_version_has_what_the_old_one_remembered_a_moment_ago() {
    let file = keeps("Count", &json!({}));
    // The very same file begins anew too.
    for next in [keeps("Count", &json!({"version": "2"})), file.clone()] {
        let mut party = Party::with_plugins(std::slice::from_ref(&file));
        party.given("Count");
        party.press_for_scripts("f1");
        assert_eq!(party.setting("plugin_memory:count"), None);
        party.add_plugin(&next);
        assert_eq!(party.given("Count"), "has {\"points\":[7]}");
    }
}

/// Nobody has looked at the answer to the end when the next song is told.
#[test]
fn what_is_counted_at_the_end_is_there_in_the_next_song() {
    let counts = "let points = 4;
        function hear(event) {
            if (event.what === 'start') points = event.remembered ?? points;
            else if (event.what === 'end') points += 1;
            else return;
            const shapes = [{text: 'has ' + points, at: [0, 0]}];
            return {remember: points, parts: [{name: 'a', shapes}]};
        }";
    let mut party = Party::with_plugins(&[only_script("Count", "top", &json!({}), counts)]);
    party.sing("Moon");
    assert_eq!(party.heard("Count"), "has 4");
    party.sing("Sun");
    assert_eq!(party.heard("Count"), "has 5");
    party.cx.advance_clock(ms(2000));
    let kept: Value = serde_json::from_str(&party.kept_by_count()).unwrap();
    assert_eq!(kept["value"], 5.0);
}

#[test]
fn a_script_that_writes_down_who_sings_never_gets_a_deleted_name_back() {
    let notes = "let all = [];
        function hear(event) {
            const names = [event.singer, ...(event.songs ?? []).map((it) => it.singer)];
            all = [...new Set([...all, ...(event.remembered ?? []), ...names])].filter((it) => it);
            const shapes = [{text: JSON.stringify(all), at: [0, 0]}];
            const remember = event.key ? all : undefined;
            return {keys: ['F1', 'F2'], parts: [{name: 'a', shapes}], ...(remember && {remember})};
        }";
    let mut party = Party::with_plugins(&[only_script("Notes", "top", &json!({}), notes)]);
    party.sing("Moon");
    party.press("escape");
    party.add_to_queue(&["Sun"]);
    let window = party.window.clone();
    let host = party.cx.read(|cx| window.read(cx).host.clone());
    // It waits with this name, and then it is the one that is on.
    for is_on in [false, true] {
        party.cx.update(|_, cx| {
            host.update(cx, |host, cx| {
                let sun = host.waiting()[0].id;
                host.name_singer(sun, "Nok", cx);
            });
        });
        if is_on {
            party.cx.update(|_, cx| host.update(cx, Host::sing_next));
            party.wait_for("Sun");
        }
        assert!(party.heard("Notes").contains("Nok"));
        // The name is in the script, and nobody has kept anything yet.
        party.cx.update(|_, cx| {
            host.update(cx, |host, cx| host.forget_singer("Nok", cx));
        });
        assert!(!party.heard("Notes").contains("Nok"));
        party.press_for_scripts("f1");
        party.cx.advance_clock(ms(2000));
        let kept = party.setting("plugin_memory:notes").unwrap();
        assert!(!kept.contains("Nok"), "{kept}");
    }
}

/// Writes down how often it heard a voice, how long it was between two times at least, and how loud and how high it was.
const LISTENS: &str = "let count = 0, gap = 1000, before = -1000, last = '';
    function hear(event) {
        if (event.what === 'voice') {
            count++;
            gap = Math.min(gap, event.now - before);
            before = event.now;
            last = (event.loud > 0.1) + ' ' + Math.round(event.high);
        }
        return {parts: [{name: 'a', shapes: [{text: [count, gap, last].join(' '), at: [0, 0]}]}]};
    }";

#[test]
fn a_script_hears_a_voice_only_after_a_yes() {
    let folder = super::score::tunes();
    let room = super::microphone::room(crate::microphones::Permission::Given);
    let mut party = Party::start(folder, None, room);
    party.use_sound_font();
    party.add_folder();
    party.choose_microphone("Mic");
    party.press("escape");
    let uses = json!({"uses": {"microphone": true}});
    let offer = party.offer(&only_script("Meter", "top", &uses, LISTENS));
    let asks = words::may_use(&qaraoke_plugins::Use::Microphone).thai;
    assert!(offer.contains(&asks), "{offer:?}");
    party.press("enter");
    party.settle();
    // This one never asked.
    party.add_plugin(&only_script("Other", "top", &json!({}), LISTENS));
    party.press("escape escape escape");
    // A score is not needed for it.
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, _| host.set_setting("score", "off"));
    });
    party.sing("Tune");
    party.desk(|desk| desk.tone = Some(440.));
    for _ in 0..40 {
        party.play(ms(50));
        party.settle_scripts();
    }
    let heard = party.heard("Meter");
    let numbers: Vec<u32> = heard.split(' ').map_while(|it| it.parse().ok()).collect();
    assert!(numbers[0] >= 15 && numbers[1] >= 100, "{heard}");
    assert!(heard.ends_with("true 69"), "{heard}");
    assert_eq!(party.heard("Other"), "0 1000 ");
    // Somebody takes the yes back.
    party.act(|plugins, cx| {
        let meter = plugins
            .added()
            .iter()
            .find(|it| it.name().english == "Meter");
        let meter = meter.unwrap().clone();
        plugins.allow(&meter, &qaraoke_plugins::Use::Microphone, false, cx);
    });
    for _ in 0..10 {
        party.play(ms(50));
        party.settle_scripts();
    }
    assert_eq!(party.heard("Meter"), heard);
}

/// Has two buttons and a line on the phones of guests, and says what it heard from there.
const WALL: &str = "let heard = [];
    function hear({what, at, now, ...rest}) {
        if (rest.button === 'Stop') throw new Error();
        if (what === 'phone') heard.push(rest);
        if (rest.key === 'F1') while (true) {}
        if (rest.key === 'F3') Array.prototype.reverse.call({length: 2 ** 53 - 1});
        const parts = [{name: 'a', shapes: [{text: JSON.stringify(heard), at: [0, 0]}]}];
        return {parts, keys: ['F1', 'F2', 'F3'], phones: rest.key === 'F2' ? {} : {buttons: ['ส้ม', 'Stop'], write: true}};
    }";

fn wall(uses: &Value) -> Vec<u8> {
    let name = json!({"th": "กำแพง", "en": "Wall"});
    only_script("Wall", "top", &json!({"uses": uses, "name": name}), WALL)
}

impl Party {
    /// Leaves the page of the plugins, and lets phones in. Gives the address.
    fn open_for_guests(&mut self) -> String {
        self.press("escape escape escape");
        self.let_phones_in()
    }

    /// What a phone has besides the songs.
    fn panels(&mut self, address: &str) -> Value {
        let (status, queue) = self.ask(address, 1, "GET queue", "");
        assert_eq!(status, "200");
        queue["panels"].clone()
    }

    fn message(&mut self, address: &str, body: &Value) -> (String, Value) {
        let answer = self.ask(address, 1, "POST messages", &body.to_string());
        self.settle_scripts();
        answer
    }

    /// Every phone begins again, also with its limits.
    fn new_address(&mut self) -> String {
        self.press(&new_code_key());
        self.address().unwrap()
    }
}

#[test]
fn a_script_hears_what_guests_send_from_their_phones() {
    let mut party = Party::with_plugins(&[wall(&json!({"phones": true}))]);
    let address = party.open_for_guests();
    party.settle_scripts();
    let panels = party.panels(&address);
    let to = panels[0]["id"].clone();
    let expected = json!([{"id": to, "name": {"th": "กำแพง", "en": "Wall"},
        "buttons": ["ส้ม", "Stop"], "write": true}]);
    assert_eq!(panels, expected);
    let (status, _) = party.message(&address, &json!({"to": to, "name": "Nok", "button": "ส้ม"}));
    assert_eq!(status, "200");
    let button = json!({"button": "ส้ม", "text": "", "name": "Nok"});
    assert_eq!(party.heard("Wall"), json!([button]).to_string());
    let address = party.new_address();
    let body = json!({"to": to, "name": "Nok", "text": " สุขสันต์\u{202e}\nวันเกิด "});
    assert_eq!(party.message(&address, &body).0, "200");
    let text = json!({"button": "", "text": "สุขสันต์ วันเกิด", "name": "Nok"});
    let heard: Value = serde_json::from_str(&party.heard("Wall")).unwrap();
    assert_eq!(heard, json!([button, text]));
    // It wants nothing there any more.
    party.press("f2");
    party.settle_scripts();
    assert_eq!(party.panels(&address), Value::Null);
}

#[test]
fn guests_have_nothing_of_a_script_without_a_yes_or_after_it_was_taken_back() {
    let mut party = Party::with_plugins(&[wall(&json!({}))]);
    let address = party.open_for_guests();
    party.settle_scripts();
    assert_eq!(party.panels(&address), Value::Null);
    party.add_plugin(&wall(&json!({"phones": true})));
    party.settle_scripts();
    let to = party.panels(&address)[0]["id"].clone();
    let body = json!({"to": to, "name": "Nok", "text": "hello"});
    for is_allowed in [false, true] {
        party.act(|plugins, cx| {
            let wall = plugins.added()[0].clone();
            plugins.allow(&wall, &qaraoke_plugins::Use::Phones, is_allowed, cx);
        });
        assert_eq!(party.panels(&address).is_array(), is_allowed);
        let (status, _) = party.message(&address, &body);
        assert_eq!(status, if is_allowed { "200" } else { "404" });
    }
    assert!(party.heard("Wall").contains("hello"));
}

/// The script works for two seconds, until the app gives it up, so all that guests send meanwhile has to wait.
#[test]
fn a_phone_hears_when_too_much_waits_and_none_of_it_comes_after_a_no() {
    let mut party = Party::with_plugins(&[wall(&json!({"phones": true}))]);
    let address = party.open_for_guests();
    party.settle_scripts();
    let to = party.panels(&address)[0]["id"].clone();
    let owner = to.as_u64().unwrap() as usize;
    let scripts = party.scripts();
    party.press("f3");
    let heard = party.cx.read(|cx| {
        let hello = || What::Phone {
            button: String::new(),
            text: "hello".to_owned(),
            name: "Nok".to_owned(),
        };
        let all = 0..20;
        all.filter(|_| scripts.read(cx).hear_guest(owner, hello(), cx))
            .count()
    });
    assert_eq!(heard, 16);
    let body = json!({"to": to, "name": "Nok", "text": "hello"});
    let (status, answer) = party.ask(&address, 1, "POST messages", &body.to_string());
    assert_eq!((&*status, &answer["error"]), ("503", &json!("busy")));
    party.act(|plugins, cx| {
        let wall = plugins.added()[0].clone();
        plugins.allow(&wall, &qaraoke_plugins::Use::Phones, false, cx);
    });
    assert_eq!(party.heard("Wall"), "[]");
}

#[test]
fn one_key_takes_the_buttons_away_from_every_phone() {
    let mut party = Party::with_plugins(&[wall(&json!({"phones": true}))]);
    let address = party.open_for_guests();
    party.settle_scripts();
    let to = party.panels(&address)[0]["id"].clone();
    let body = json!({"to": to, "name": "Nok", "text": "hello"});
    party.press(&command("shift-x"));
    assert_eq!(party.panels(&address), Value::Null);
    assert_eq!(party.message(&address, &body).0, "404");
    // When it is back, a page from before means the one that is gone.
    party.press(&command("shift-x"));
    party.settle();
    party.settle_scripts();
    assert_ne!(party.panels(&address)[0]["id"], to);
    assert_eq!(party.message(&address, &body).0, "404");
    assert_eq!(party.heard("Wall"), "[]");
}

#[test]
fn a_guest_stops_no_script_and_sends_nothing_to_one_that_was_stopped() {
    let mut party = Party::with_plugins(&[wall(&json!({"phones": true}))]);
    let mut address = party.open_for_guests();
    party.settle_scripts();
    let to = party.panels(&address)[0]["id"].clone();
    let stop = json!({"to": to, "name": "Nok", "button": "Stop"});
    for _ in 0..4 {
        assert_eq!(party.message(&address, &stop).0, "200");
        address = party.new_address();
    }
    assert!(party.panels(&address).is_array());
    let scripts = party.scripts();
    party.press("f1");
    for _ in 0..2 {
        party.settle_scripts();
        party.press("f1");
    }
    party.wait_until(|party| {
        party.cx.run_until_parked();
        party.cx.read(|cx| scripts.read(cx).stopped() == 1)
    });
    assert_eq!(party.panels(&address), Value::Null);
    assert_eq!(party.message(&address, &stop).0, "404");
}

#[test]
fn a_yes_from_before_the_app_could_give_phones_asks_again() {
    let file = wall(&json!({"phones": true, "microphone": true}));
    let party = Party::with_plugins(std::slice::from_ref(&file));
    let window = party.window.clone();
    let old = json!({"hash": hash_of(&file), "by": "Somebody", "question": 3, "yes": [], "no": ["microphone"]});
    let mut party = party;
    party.cx.update(|_, cx| {
        let host = window.read(cx).host.clone();
        host.update(cx, |host, _| {
            host.set_setting("plugin:wall", &old.to_string())
        });
    });
    let mut party = again(party, english());
    assert_eq!(party.scripts_on(), [""; 0]);
    party.open_plugins();
    party.press("right");
    party.settle();
    let offer = party.page(PluginsPage::shown_offer);
    let phones = words::may_use(&qaraoke_plugins::Use::Phones);
    assert!(
        offer.contains(&words::before(words::NEW_USE, &phones).english),
        "{offer:?}"
    );
    party.press("enter");
    party.settle();
    assert_eq!(party.scripts_on(), ["Wall"]);
    // What somebody took back stays that way.
    let kept: Value = serde_json::from_str(&party.setting("plugin:wall").unwrap()).unwrap();
    assert_eq!(
        (&kept["yes"], &kept["no"]),
        (&json!(["phones"]), &json!(["microphone"]))
    );
}
