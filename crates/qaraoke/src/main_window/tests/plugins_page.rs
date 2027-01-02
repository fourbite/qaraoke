//! The plugins in the settings: adding, turning on and off, questions, and taking away.

use gpui::{FileDropEvent, point};
use serde_json::{Value, json};

use super::{
    new_year::{eve, room_at},
    *,
};
use crate::{
    made_plugin as made,
    plugins::{
        Plugins, Refusal,
        tests::{COLORS, colors_json, png, zip},
    },
    plugins_page::{Line, PluginsPage},
};

/// A package with a look, and with these fields in place of the usual ones.
pub(super) fn package(fields: &Value) -> Vec<u8> {
    let mut manifest = json!({
        "api": 1, "id": "fair", "name": {"th": "งานวัด", "en": "Fair"}, "about": "Lights of a fair", "version": "1",
        "by": "Somebody", "license": "CC0-1.0", "look": "look.json",
    });
    for (name, value) in fields.as_object().unwrap() {
        manifest[name] = value.clone();
    }
    let look = json!({"colors": colors_json(COLORS)}).to_string();
    zip(&[
        ("plugin.json", manifest.to_string().as_bytes()),
        ("look.json", look.as_bytes()),
        ("script.js", b"function hear() {}"),
    ])
}

pub(super) fn questions() -> Value {
    json!([
        {"id": "left", "name": "Left team", "kind": "text", "start": "Red"},
        {"id": "lamps", "name": "Lamps", "kind": "number", "from": 0, "to": 10, "step": 5, "start": 5},
        {"id": "side", "name": "Side", "kind": "choice", "start": "a",
            "choices": [{"id": "a", "name": "Near"}, {"id": "b", "name": "Far"}]},
        {"id": "flags", "name": "Flags", "kind": "switch", "start": true},
    ])
}

pub(super) fn english() -> Arc<Mutex<Room>> {
    let room = Arc::<Mutex<Room>>::default();
    room.lock().unwrap().language = Language::English;
    room
}

pub(super) fn crashed(code: &str) -> Arc<Mutex<Room>> {
    let room = english();
    let code = Some(code.to_owned());
    room.lock().unwrap().unfinished = Some(Unfinished { code });
    room
}

/// Ends the app and starts it again with the same data.
pub(super) fn again(party: Party, room: Arc<Mutex<Room>>) -> Party {
    let mut next = None;
    drop_party(party, |folder| {
        let sound_font = folder.sound_font();
        next = Some(Party::start(folder, Some(sound_font), room));
    });
    let mut next = next.unwrap();
    next.settle();
    next
}

impl Party {
    pub(super) fn plugins_page(&mut self) -> Option<Entity<PluginsPage>> {
        let settings = self.settings()?;
        self.cx.read(|cx| settings.read(cx).plugins_page())
    }

    pub(super) fn page<T>(&mut self, read: impl FnOnce(&PluginsPage, &App) -> T) -> T {
        let page = self.plugins_page().expect("the plugins are open");
        self.cx.read(|cx| read(page.read(cx), cx))
    }

    /// Until nothing is read or tidied up, and somebody had the time to read a question.
    pub(super) fn settle(&mut self) {
        let window = self.window.clone();
        self.wait_until(|party| {
            party.cx.read(|cx| {
                let plugins = window.read(cx).plugins.read(cx);
                !plugins.is_busy() && !plugins.is_tidying()
            })
        });
        self.cx.advance_clock(ms(700));
    }

    /// As in a version that can give everything a package can ask for.
    fn give_all(&mut self) {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            let plugins = window.read(cx).plugins.clone();
            plugins.update(cx, |plugins, _| plugins.give_all());
        });
    }

    pub(super) fn open_plugins(&mut self) {
        let row = self.plugins_row();
        self.select_setting(&row);
        self.press("enter");
        self.settle();
    }

    /// The row in the settings that leads there.
    fn plugins_row(&mut self) -> String {
        if self.settings().is_none() {
            self.press(&command(","));
        }
        let window = self.window.clone();
        self.cx.read(|cx| {
            let plugins = window.read(cx).plugins.read(cx);
            words::plugins(plugins.count(cx), plugins.added().len()).get(cx)
        })
    }

    pub(super) fn write_plugin(&mut self, name: &str, file: &[u8]) -> PathBuf {
        let path = self.folder.0.join(name);
        fs::write(&path, file).unwrap();
        path
    }

    /// As the system does it.
    fn drop_file(&mut self, path: PathBuf) {
        let position = point(px(200.), px(200.));
        let paths = ExternalPaths(vec![path].into());
        self.cx
            .simulate_event(FileDropEvent::Entered { position, paths });
        self.cx.simulate_event(FileDropEvent::Submit { position });
        self.settle();
    }

    pub(super) fn offer(&mut self, file: &[u8]) -> Vec<String> {
        let path = self.write_plugin("offered", file);
        self.drop_file(path);
        self.page(PluginsPage::shown_offer)
    }

    pub(super) fn add_plugin(&mut self, file: &[u8]) {
        assert!(!self.offer(file).is_empty(), "{:?}", self.said_there());
        self.press("enter");
        self.settle();
    }

    pub(super) fn plugin_lines(&mut self) -> Vec<Line> {
        self.page(PluginsPage::shown_lines)
    }

    fn texts(&mut self) -> Vec<String> {
        self.plugin_lines()
            .into_iter()
            .map(|line| line.text)
            .collect()
    }

    pub(super) fn line_of(&mut self, text: &str) -> Line {
        let lines = self.plugin_lines();
        let line = lines.iter().find(|line| line.text == text);
        line.unwrap_or_else(|| panic!("{lines:?}")).clone()
    }

    pub(super) fn said_there(&mut self) -> Option<String> {
        self.page(PluginsPage::shown_foot).map(|(text, _)| text)
    }

    /// The files that the app keeps.
    pub(super) fn copies(&self) -> Vec<String> {
        let copies = fs::read_dir(self.folder.0.join("data/plugins"));
        let copies = copies.into_iter().flatten().flatten();
        let mut names: Vec<_> = copies
            .map(|it| it.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// How many are on, as the settings count them.
    pub(super) fn count_on(&mut self) -> usize {
        let window = self.window.clone();
        self.cx
            .read(|cx| window.read(cx).plugins.read(cx).count(cx))
    }

    pub(super) fn looks_other(&mut self) -> bool {
        let window = self.window.clone();
        self.cx
            .read(|cx| window.read(cx).plugins.read(cx).has_look())
    }

    fn songs_there(&mut self, title: &str) -> bool {
        let window = self.window.clone();
        let songs = self
            .cx
            .read(|cx| window.read(cx).host.read(cx).search(title));
        songs.iter().any(|song| song.is_available)
    }

    /// The line that says what the last key did, on a screen without a place for it.
    fn overlay(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).notice_here(cx))
    }

    pub(super) fn picker_line(&mut self) -> Option<String> {
        self.picker(|picker| picker.last_run_text().map(|text| text.english))
    }
}

fn with_reader(folder: Folder, room: Arc<Mutex<Room>>) -> Party {
    let song = folder.songs().join("Moon.kar");
    let bytes = [b"k", &*fs::read(&song).unwrap()].concat();
    fs::remove_file(&song).unwrap();
    fs::write(song.with_extension("abc"), bytes).unwrap();
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room);
    party.add_folder();
    party
}

#[test]
fn a_plugin_is_added_after_somebody_read_what_it_is() {
    let mut party = Party::start(two_songs(), None, english());
    party.open_plugins();
    let empty = party.plugin_lines();
    assert_eq!(empty[0].text, "Add a plugin");
    assert_eq!(empty[0].below, words::WHAT_FOR.english);

    let file = party.write_plugin(
        "fair.qaraoke",
        &package(&json!({"page": "https://example.com"})),
    );
    party.press("enter");
    party.choose_file(file.clone());
    party.settle();
    let offer = party.page(PluginsPage::shown_offer);
    assert_eq!(
        offer,
        [
            words::NOT_CHECKED.english,
            "A look",
            "Version 1 by Somebody",
            &words::uses_nothing(&[]).english,
            words::SAYS_ITSELF.english,
            "Lights of a fair",
            "License: CC0-1.0",
            "More at https://example.com",
        ]
    );
    // Nothing is there before the answer, and Esc is a no.
    assert_eq!(party.copies(), [""; 0]);
    party.press("escape");
    assert_eq!(party.texts(), ["Add a plugin"]);
    assert_eq!(party.copies(), [""; 0]);

    party.press("enter");
    party.choose_file(file.clone());
    party.settle();
    // Another file in its place is not what somebody said yes to.
    fs::write(&file, package(&json!({"name": "Other"}))).unwrap();
    party.press("enter");
    party.settle();
    assert_eq!(party.texts(), ["Fair", "Add a plugin"]);
    let line = party.line_of("Fair");
    assert_eq!(
        (&*line.end, &*line.below),
        ("On", "A look  Version 1 by Somebody")
    );
    assert!(party.looks_other());
    let last = party.plugin_lines().pop().unwrap();
    assert_eq!(last.below, words::DROP_PLUGIN.english);
    // It leads back to the row that counts it.
    party.press("escape");
    assert_eq!(party.selected_setting().as_deref(), Some("1 of 1 on"));
}

#[test]
fn a_question_that_nobody_answers_is_a_no() {
    let mut party = Party::start(two_songs(), None, english());
    assert_eq!(party.offer(&package(&json!({}))).len(), 7);
    // The settings are closed while it is there.
    party.press(&command(","));
    party.press(&command(","));
    assert!(party.plugins_page().is_none());
    party.open_plugins();
    assert_eq!(party.page(PluginsPage::shown_offer), [""; 0]);
    assert_eq!(party.texts(), ["Add a plugin"]);
    // Letters look for a song.
    party.offer(&package(&json!({})));
    party.cx.simulate_input("m");
    assert!(party.settings().is_none());
    assert_eq!(party.copies(), [""; 0]);
}

#[test]
fn a_file_that_is_still_read_asks_nobody_after_the_page_is_closed() {
    let mut party = Party::start(two_songs(), None, english());
    let file = party.write_plugin("offered", &package(&json!({})));
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        window.update(cx, |window, cx| {
            window.dropped(&ExternalPaths(vec![file].into()), cx);
            window.close_settings(cx);
        });
    });
    party.settle();
    party.open_plugins();
    assert_eq!(party.page(PluginsPage::shown_offer), [""; 0]);
    assert_eq!(party.texts(), ["Add a plugin"]);
}

#[test]
fn a_file_that_was_taken_away_can_come_back_at_once() {
    let mut party = Party::start(two_songs(), None, english());
    let file = package(&json!({}));
    party.add_plugin(&file);
    party.offer(&file);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            let hash = plugins.added()[0].hash.clone();
            plugins.remove(&hash, cx);
        });
    });
    party.press("enter");
    party.settle();
    assert_eq!(party.texts(), ["Fair", "Add a plugin"]);
    assert_eq!(party.copies().len(), 1);
    assert!(party.looks_other());
}

#[test]
fn a_reader_is_there_with_its_songs_and_goes_without_its_files() {
    let mut party = with_reader(two_songs(), english());
    party.give_all();
    assert!(!party.songs_there("Moon"));
    let offer = party.offer(&made::plugin("1", "abc", &[]));
    assert_eq!(
        offer,
        [
            words::NOT_CHECKED.english,
            "Reads .abc",
            "Version 1 by Us",
            &words::uses_nothing(&[]).english,
        ]
    );
    party.press("enter");
    party.settle();
    party.wait_until(|party| party.songs_there("Moon"));
    party.wait_until(|party| party.line_of("Test").below == "Reads .abc, 1 song  Version 1 by Us");

    // The page follows a scan, and a reader has nothing that somebody could allow.
    let window = party.window.clone();
    party.cx.read(|cx| window.read(cx).host.read(cx).scan());
    party.wait_until(|party| {
        party
            .cx
            .read(|cx| window.read(cx).host.read(cx).scan_progress().is_none())
    });
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            let reader = plugins.added()[0].clone();
            plugins.allow(&reader, &qaraoke_plugins::Use::Home, true, cx);
            assert!(!plugins.allows(&reader, &qaraoke_plugins::Use::Home, cx));
        });
    });
    party.press("left");
    party.wait_until(|party| !party.songs_there("Moon"));
    let line = party.line_of("Test");
    assert_eq!(
        (&*line.end, &*line.below),
        ("Off", "Reads .abc  Version 1 by Us")
    );
    party.press("right");
    party.wait_until(|party| party.songs_there("Moon"));

    party.press("enter");
    assert_eq!(party.page(PluginsPage::shown_title), "Test");
    let stay = words::SONGS_STAY.english;
    party.press("down enter");
    let line = party.plugin_lines().pop().unwrap();
    assert_eq!((&*line.text, &*line.below), ("Remove this plugin?", stay));
    // Another row is a no.
    party.press("up down");
    assert_eq!(
        party.plugin_lines().pop().unwrap().text,
        "Remove this plugin"
    );
    assert_eq!(party.copies().len(), 1);
    // However long the key is held down, somebody has to press it again.
    party.hold_down("enter");
    assert_eq!(party.copies().len(), 1);
    party.press("enter");
    party.settle();
    assert_eq!(party.texts(), ["Add a plugin"]);
    assert_eq!(party.copies(), [""; 0]);
    party.wait_until(|party| !party.songs_there("Moon"));
    assert!(party.folder.songs().join("Moon.abc").is_file());
}

#[test]
fn answers_and_what_it_may_use_are_changed_on_its_page() {
    let mut party = Party::start(two_songs(), None, english());
    party.give_all();
    let uses = json!({"network": ["example.com"], "microphone": true});
    let fields = json!({"settings": questions(), "uses": uses, "script": "script.js"});
    let offer = party.offer(&package(&fields));
    assert_eq!(offer[1], "A look, and draws on top");
    assert!(
        offer[5..7]
            .iter()
            .any(|line| line.contains("example.com and send there"))
    );
    assert!(
        offer[5..7]
            .iter()
            .any(|line| line.contains("never the sound"))
    );
    party.press("enter");
    party.settle();
    party.press("enter");
    let below = |party: &mut Party| {
        let lines = party.plugin_lines();
        lines.iter().map(|it| it.below.clone()).collect::<Vec<_>>()
    };
    assert_eq!(below(&mut party)[1..5], ["Red", "5", "Near", "On"]);
    assert_eq!(party.line_of("Left team").end, "Enter to write");
    assert_eq!(party.line_of("Lamps").end, "Left/Right");
    let network = party.line_of("Network: example.com").below;
    assert!(network.starts_with("It loads from there"), "{network}");

    // A text has no next one.
    party.press("down right");
    assert_eq!(below(&mut party)[1], "Red");
    party.press("enter");
    party.cx.simulate_input(" and white\u{200b}");
    party.press("enter");
    party.press("down right right down left down enter");
    assert_eq!(
        below(&mut party)[1..5],
        ["Red and white", "10", "Far", "Off"]
    );
    // Up and down leave what is written too.
    party.press("up up up enter");
    party.cx.simulate_input("x");
    party.press("down right right");
    assert_eq!(below(&mut party)[1..3], ["Red and white", "10"]);
    party.press("up enter");
    party.cx.simulate_input("x");
    party.press("up");
    assert_eq!(below(&mut party)[1], "Red and white");
    party.press("down down down down");
    // What is written goes with Esc, and the page stays.
    party.press("up up up enter");
    party.cx.simulate_input("x");
    party.press("escape");
    assert_eq!(below(&mut party)[1], "Red and white");
    assert_eq!(party.page(PluginsPage::shown_title), "Fair");

    let microphone = |party: &mut Party| party.line_of("Microphone").end;
    assert_eq!(microphone(&mut party), "Yes");
    let place = party
        .texts()
        .iter()
        .position(|text| text == "Microphone")
        .unwrap();
    (1..place).for_each(|_| party.press("down"));
    party.press("left right");
    assert_eq!(microphone(&mut party), "Yes");
    party.press("left");
    assert_eq!(microphone(&mut party), "No");
    assert_eq!(party.line_of("Network: example.com").end, "Yes");

    // All of it is there after the next start.
    let mut party = again(party, english());
    party.give_all();
    party.open_plugins();
    party.press("enter");
    assert_eq!(
        below(&mut party)[1..5],
        ["Red and white", "10", "Far", "Off"]
    );
    assert_eq!(microphone(&mut party), "No");

    // Without it, nothing is kept.
    (0..9).for_each(|_| party.press("down"));
    party.press("enter enter");
    party.settle();
    party.add_plugin(&package(&fields));
    party.press("enter");
    assert_eq!(below(&mut party)[1], "Red");
    assert_eq!(microphone(&mut party), "Yes");
}

#[test]
fn another_version_takes_the_place_and_asks_for_what_is_new() {
    let mut party = Party::start(two_songs(), None, english());
    party.give_all();
    party.add_plugin(&package(
        &json!({"uses": {"microphone": true, "home": true}}),
    ));
    let old = party.copies();
    party.press("enter down");
    if party.line_of("Devices at home").end == "Yes" {
        let place = party
            .texts()
            .iter()
            .position(|it| it == "Devices at home")
            .unwrap();
        (1..place).for_each(|_| party.press("down"));
        party.press("right");
    }
    party.press("escape");

    let uses = json!({"microphone": true, "home": true, "phones": true});
    let offer = party.offer(&package(&json!({"version": "2", "uses": uses})));
    assert_eq!(offer[3], "Takes the place of Fair 1 by Somebody");
    let has = |start: &str| offer.iter().filter(|line| line.starts_with(start)).count();
    assert_eq!((has("New in this version: "), has("Stays off")), (1, 1));
    assert!(
        offer
            .iter()
            .any(|line| line.starts_with("New in this version: It can put buttons"))
    );
    party.press("enter");
    party.settle();
    assert_eq!(
        party.said_there().as_deref(),
        Some("Version 2 took the place of 1")
    );
    assert_eq!(party.texts(), ["Fair", "Add a plugin"]);
    assert!(party.copies().len() == 1 && party.copies() != old);
    party.press("enter");
    let uses = ["Devices at home", "Microphone", "Phones of guests"];
    let ends = uses.map(|name| party.line_of(name).end);
    assert_eq!(ends, ["No", "Yes", "Yes"]);
    // The very same file only comes on.
    party.press("escape left");
    let same = json!({"version": "2", "uses": {"microphone": true, "home": true, "phones": true}});
    let offer = party.offer(&package(&same));
    assert!(offer.contains(&words::ALREADY_THERE.english.to_owned()));
    party.press("enter");
    party.settle();
    assert_eq!(party.line_of("Fair").end, "On");
}

#[test]
fn another_version_of_a_reader_reads_its_songs() {
    let mut party = with_reader(two_songs(), english());
    party.add_plugin(&made::plugin("1", "abc", &[]));
    party.wait_until(|party| party.songs_there("Moon"));
    let offer = party.offer(&made::plugin("2", "abc", &[]));
    assert_eq!(offer[3], "Takes the place of Test 1 by Us");
    party.press("enter");
    party.settle();
    assert_eq!(
        party.said_there().as_deref(),
        Some("Version 2 took the place of 1")
    );
    assert_eq!(party.count_on(), 1);
    party.wait_until(|party| party.line_of("Test").below == "Reads .abc, 1 song  Version 2 by Us");
    assert_eq!(party.copies().len(), 1);

    // One with another name is another plugin, and the last one reads the files.
    party.add_plugin(&made::named_plugin("Xylo", "1", "abc", &[]));
    party.wait_until(|party| party.line_of("Xylo").below.contains(", 1 song  "));
    party.press("up up");
    let said = "Xylo reads .abc instead. It was turned on later";
    assert_eq!(party.said_there().as_deref(), Some(said));
}

#[test]
fn a_copy_that_nobody_said_yes_to_asks_first() {
    let mut party = Party::start(two_songs(), None, english());
    party.give_all();
    party.add_plugin(&package(&json!({"uses": {"home": true}})));
    let newer = package(&json!({"version": "2", "uses": {"home": true, "microphone": true}}));
    // As when the app is ended between two steps.
    let copies = party.folder.0.join("data/plugins");
    let copy = copies
        .join(qaraoke_plugins::hash_of(&newer))
        .with_extension("qaraoke");
    fs::write(copy, newer).unwrap();
    let mut party = again(party, english());
    party.give_all();
    party.open_plugins();
    // The later version is the first one.
    assert_eq!(
        party.plugin_lines()[0].below,
        "A look  Version 2 by Somebody"
    );
    party.press("enter");
    assert_eq!(party.line_of("Devices at home").end, "No");
    party.press("down right");
    assert_eq!(party.line_of("Devices at home").end, "No");
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            let asked = package(&json!({"settings": questions()}));
            let asked = qaraoke_plugins::Package::from_zip(&asked).unwrap();
            let question = &asked.about().questions[3];
            let copy = plugins.added()[0].clone();
            plugins.set_answer(&copy, question, "off".to_owned(), cx);
            assert_eq!(plugins.answer(&copy, question, cx), "on");
        });
    });
    party.press("up right");
    party.settle();
    let offer = party.page(PluginsPage::shown_offer);
    assert_eq!(offer[3], "Takes the place of Fair 1 by Somebody");
    party.press("enter");
    party.settle();
    assert_eq!(party.texts(), ["Fair", "Add a plugin"]);
    assert_eq!(party.copies().len(), 1);
}

#[test]
fn one_key_turns_all_of_them_off_and_on_on_every_screen() {
    let folder = two_songs();
    folder.add_song("Long", "", 60_000);
    let mut party = with_reader(folder, english());
    party.add_plugin(&package(&json!({})));
    party.add_plugin(&made::plugin("1", "abc", &[]));
    party.wait_until(|party| party.songs_there("Moon"));
    let key = command("shift-x");
    let off = words::all_plugins(true).english;
    let on = words::all_plugins(false).english;

    // The settings, where each keeps what it has.
    party.press(&key);
    assert_eq!(party.said_there(), Some(off.clone()));
    assert!(!party.looks_other());
    party.wait_until(|party| !party.songs_there("Moon"));
    for name in ["Fair", "Test"] {
        assert_eq!(party.line_of(name).end, "Paused");
    }
    // What is chosen now counts when they are on again.
    party.press("up up left");
    assert_eq!(party.line_of("Fair").end, "Off");
    party.press("right");
    party.settle();
    assert!(party.line_of("Fair").end == "Paused" && !party.looks_other());
    // The page says it itself, and the rows of the settings do not.
    assert!(party.overlay().is_none());
    party.press("escape");
    assert!(party.overlay().is_some());
    party.cx.advance_clock(ms(3000));
    party.cx.run_until_parked();
    assert_eq!(party.overlay(), None);

    // It is off after the next start too.
    let mut party = again(party, english());
    assert!(!party.looks_other());
    party.wait_until(|party| !party.songs_there("Moon"));
    // The picker.
    party.press(&key);
    party.settle();
    assert!(party.looks_other());
    assert_eq!(party.foot().said, Some(on));
    party.wait_until(|party| party.songs_there("Moon"));
    // The stage.
    party.sing("Long");
    party.press(&key);
    assert_eq!(party.value(), Some(off));
    assert!(party.overlay().is_none(), "nothing covers the lyrics");
    // The summary, and held down it is one press.
    party.press("escape");
    party.press(&command("shift-s"));
    party.hold_down(&key);
    party.settle();
    assert!(party.looks_other());
    assert!(party.overlay().is_some());
}

#[test]
fn the_key_without_any_plugin_says_so() {
    let mut party = Party::start(two_songs(), None, english());
    party.press(&command("shift-x"));
    let none = words::NO_PLUGINS.english;
    assert_eq!(party.foot().said.as_deref(), Some(none));
    party.add_plugin(&package(&json!({})));
    assert!(party.looks_other());
}

#[test]
fn a_start_after_a_crash_is_without_plugins_each_time() {
    let mut party = with_reader(two_songs(), english());
    party.add_plugin(&package(&json!({})));
    party.add_plugin(&made::plugin("1", "abc", &[]));
    party.wait_until(|party| party.songs_there("Moon"));
    for (offers_report, text) in [
        (true, words::without_plugins(true)),
        // The same crash again. Nobody has to report it twice.
        (false, words::without_plugins(false)),
    ] {
        party = again(party, crashed("QK-0001"));
        assert!(!party.looks_other());
        party.wait_until(|party| !party.songs_there("Moon"));
        assert_eq!(party.picker_line(), Some(text.english));
        assert_eq!(party.picker(|picker| picker.offers_report()), offers_report);
    }
    party.press(&command("shift-x"));
    // They are on again, so nothing says any more that they are off.
    assert_eq!(party.picker_line(), None);
    party.settle();
    assert!(party.looks_other());
    party.wait_until(|party| party.songs_there("Moon"));

    // Without a word from anybody, the next start is as before.
    let party = again(party, crashed("QK-0001"));
    let mut party = again(party, english());
    assert!(party.looks_other());
    party.wait_until(|party| party.songs_there("Moon"));
    assert_eq!(party.picker_line(), None);
}

#[test]
fn one_kind_of_plugin_is_enough_to_say_that_they_are_off() {
    for file in [package(&json!({})), made::plugin("1", "abc", &[])] {
        let mut party = Party::start(two_songs(), None, english());
        party.add_plugin(&file);
        let mut party = again(party, crashed("QK-0001"));
        let line = words::without_plugins(true).english;
        assert_eq!(party.picker_line(), Some(line));
    }
}

#[test]
fn a_crash_without_plugins_says_nothing_about_them() {
    let mut party = Party::start(two_songs(), None, crashed("QK-0001"));
    party.settle();
    let line = words::did_not_close().english;
    assert_eq!(party.picker_line(), Some(line));
}

#[test]
fn a_report_has_the_number_of_plugins_and_no_name() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    let text = |party: &mut Party| {
        party.press(&command("r"));
        party.press("down down enter");
        let text = party.copied().unwrap();
        party.press("escape");
        text
    };
    assert!(text(&mut party).ends_with("\nPlugins: 1"));
    assert!(!text(&mut party).contains("Fair"));
    party.press(&command("shift-x"));
    assert!(!text(&mut party).contains("Plugins"));
    // Something went wrong in the run before, and there it was on.
    party.press(&command("shift-x"));
    party.settle();
    let mut party = again(party, crashed("QK-0001"));
    assert!(text(&mut party).ends_with("\nPlugins: 1"));
}

#[test]
fn a_report_right_after_the_start_has_the_number_of_plugins() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.add_plugin(&made::plugin("1", "abc", &[]));
    let (window, data) = (party.window.clone(), party.folder.0.join("data"));
    // As the app has them before it looked into the folder.
    let count = party.cx.update(|_, cx| {
        let window = window.read(cx);
        let (host, player) = (window.host.clone(), window.player.clone());
        let (scripts, countdown) = (window.scripts.clone(), window.countdown.clone());
        let plugins = cx.new(|cx| Plugins::new(&data, host, player, scripts, &countdown, cx));
        plugins.read(cx).count_for_report(cx)
    });
    assert_eq!(count, 2);
}

#[test]
fn a_file_that_does_not_fit_says_why_and_changes_nothing() {
    let mut party = Party::start(two_songs(), None, english());
    let start = "Cannot use this plugin. ";
    for (file, why) in [
        (
            b"a song".to_vec(),
            "The file is no plugin, or is damaged. Plugins end in .qaraoke or .wasm",
        ),
        (
            b"\0asm\x01\0\0\0".to_vec(),
            "The file was not made for Qaraoke",
        ),
        (
            package(&json!({"name": "Fa\u{200b}ir"})),
            "It was not made right. Ask who made it: plugin.json, name",
        ),
    ] {
        assert_eq!(party.offer(&file), [""; 0]);
        assert_eq!(party.said_there(), Some(format!("{start}{why}")));
        assert!(
            party.page(PluginsPage::shown_foot).unwrap().1,
            "it is trouble"
        );
    }
    let folder = party.folder.songs();
    party.drop_file(folder);
    let why = words::refused_plugin(&Refusal::Folder).english;
    assert_eq!(party.said_there(), Some(why));
    assert_eq!(party.copies(), [""; 0]);
    // The next key has read it.
    party.press("down");
    assert_eq!(party.said_there(), None);
}

#[test]
fn answers_stay_with_another_version_when_they_still_fit() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({"settings": questions()})));
    party.press("enter down down right down right");
    let mut newer = questions();
    newer[1]["to"] = json!(5);
    party.add_plugin(&package(&json!({"version": "2", "settings": newer})));
    party.press("enter");
    // The lamps had 10, which is too much now.
    assert_eq!(party.line_of("Side").below, "Far");
    assert_eq!(party.line_of("Lamps").below, "5");
}

#[test]
fn keys_that_have_nothing_to_do_change_nothing() {
    let mut party = Party::start(two_songs(), None, english());
    party.open_plugins();
    party.press("left right");
    assert_eq!(party.plugin_lines().len(), 1);
    party.offer(&package(&json!({})));
    party.press("left right");
    assert_eq!(party.copies(), [""; 0]);
    party.press("enter");
    party.settle();
    party.press("enter down left right");
    assert_eq!(party.texts(), ["Use this plugin", "Remove this plugin"]);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            // Nothing is offered, and nothing has this SHA-256.
            plugins.accept(cx);
            plugins.set_on("none", true, cx);
            plugins.remove("none", cx);
            assert!(!plugins.is_busy() && plugins.added().len() == 1);
        });
    });
    assert!(party.looks_other());
}

#[test]
fn the_page_of_a_plugin_closes_when_it_goes() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.press("enter");
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            let hash = plugins.added()[0].hash.clone();
            plugins.remove(&hash, cx);
        });
    });
    party.settle();
    assert_eq!(party.page(PluginsPage::shown_title), "Plugins");
    // So one step back leaves the plugins, not the page of the one that is gone.
    party.press("escape");
    assert!(party.plugins_page().is_none());
}

#[test]
fn a_step_back_from_the_page_of_a_plugin_leads_to_the_list() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.press("enter");
    assert_eq!(party.page(PluginsPage::shown_title), "Fair");
    party.press("escape");
    assert_eq!(party.page(PluginsPage::shown_title), "Plugins");
    // The last row is for another file, and stays selected when something changes.
    party.press("down");
    party.press(&command("shift-x"));
    party.settle();
    party.press("enter");
    let file = party.write_plugin("other", &made::plugin("1", "abc", &[]));
    party.choose_file(file);
    party.settle();
    assert_eq!(party.page(PluginsPage::shown_title), "Add this plugin?");
}

#[test]
fn a_question_leaves_the_plugins_as_they_are() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.offer(&made::plugin("1", "abc", &[]));
    party.press("left");
    party.settle();
    assert!(party.looks_other());
    assert_eq!(party.count_on(), 1);
}

#[test]
fn what_is_allowed_again_is_no_longer_taken_back() {
    let mut party = Party::start(two_songs(), None, english());
    party.give_all();
    let uses = json!({"microphone": true});
    party.add_plugin(&package(&json!({"uses": uses})));
    party.press("enter down left");
    assert_eq!(party.line_of("Microphone").end, "No");
    party.press("left");
    assert_eq!(party.line_of("Microphone").end, "Yes");
    let offer = party.offer(&package(&json!({"version": "2", "uses": uses})));
    let still = |line: &&String| line.starts_with("Stays off") || line.starts_with("New in");
    assert_eq!(offer.iter().find(still), None);
    party.press("enter");
    party.settle();
    party.press("enter");
    assert_eq!(party.line_of("Microphone").end, "Yes");
}

#[test]
fn two_looks_share_nothing() {
    let mut party = Party::start(two_songs(), None, english());
    party.give_all();
    let uses = json!({"microphone": true});
    party.add_plugin(&package(&json!({"uses": uses})));
    party.add_plugin(&package(&json!({"id": "zoo", "name": "Zoo"})));
    // Only one look shows, and the other keeps what it was given.
    assert_eq!(party.line_of("Fair").end, "Off");
    assert_eq!(party.line_of("Zoo").end, "On");
    party.press("up up enter");
    assert_eq!(party.page(PluginsPage::shown_title), "Fair");
    assert_eq!(party.line_of("Microphone").end, "Yes");
    // The one that shows stays when the other goes.
    party.press("down down enter enter");
    party.settle();
    assert_eq!(party.texts(), ["Zoo", "Add a plugin"]);
    assert_eq!(party.line_of("Zoo").end, "On");
    assert!(party.looks_other());
}

#[test]
fn a_look_that_is_taken_away_while_it_opens_does_not_show() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.press("left");
    party.settle();
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            let hash = plugins.added()[0].hash.clone();
            plugins.set_on(&hash, true, cx);
            plugins.remove(&hash, cx);
        });
    });
    party.settle();
    assert_eq!(party.texts(), ["Add a plugin"]);
    assert!(!party.looks_other());
    assert_eq!(party.count_on(), 0);
    assert_eq!(party.said_there(), None);

    // Another one that goes does not stop it.
    party.add_plugin(&package(&json!({})));
    party.add_plugin(&package(&json!({"id": "zoo", "name": "Zoo"})));
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            let [fair, zoo] = [0, 1].map(|place| plugins.added()[place].hash.clone());
            plugins.set_on(&fair, true, cx);
            plugins.remove(&zoo, cx);
        });
    });
    party.settle();
    assert_eq!(party.texts(), ["Fair", "Add a plugin"]);
    assert_eq!(party.line_of("Fair").end, "On");
}

#[test]
fn no_version_is_there_twice_not_even_for_a_moment() {
    let mut party = Party::start(two_songs(), None, english());
    let plugins = party.window.clone();
    let plugins = party.cx.read(|cx| plugins.read(cx).plugins.clone());
    let most = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = most.clone();
    let watch = party.cx.update(|_, cx| {
        cx.observe(&plugins, move |plugins, cx| {
            seen.set(seen.get().max(plugins.read(cx).added().len()));
        })
    });
    let file = package(&json!({"version": "2"}));
    for file in [&package(&json!({})), &file, &file] {
        party.add_plugin(file);
        assert_eq!(party.texts(), ["Fair", "Add a plugin"]);
    }
    assert_eq!(most.get(), 1);
    drop(watch);
}

#[test]
fn a_reader_that_works_is_not_read_again_for_another_one() {
    let mut party = with_reader(two_songs(), english());
    party.add_plugin(&made::plugin("1", "abc", &[]));
    party.wait_until(|party| party.songs_there("Moon"));
    let first = party.copies().remove(0);
    party.add_plugin(&made::named_plugin("Xylo", "1", "abc", &[]));
    party.press("up up down left");
    assert_eq!(party.line_of("Xylo").end, "Off");
    party.wait_until(|party| party.line_of("Test").below.contains(", 1 song  "));
    // It is at work already, so nobody needs its copy now.
    fs::remove_file(party.folder.0.join("data/plugins").join(&first)).unwrap();
    party.press("right");
    party.wait_until(|party| party.line_of("Xylo").below.contains(", 1 song  "));
    let window = party.window.clone();
    let hash = first.trim_end_matches(".wasm").to_owned();
    let is_lost = |cx: &App| window.read(cx).host.read(cx).is_reader_lost(&hash);
    assert!(!party.cx.read(is_lost));
}

#[test]
fn an_answer_is_written_like_any_other_text() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({"settings": questions()})));
    party.press("enter down enter");
    // The keys for a text work on this one, not on the search behind it.
    party.press("left left");
    party.cx.simulate_input("ou");
    party.press("enter");
    assert_eq!(party.line_of("Left team").below, "Roued");
    party.press("enter");
    party.press(&command("a"));
    party.press("backspace enter");
    assert_eq!(party.line_of("Left team").below, "Empty");
    // Forty Thai letters have 120 bytes.
    let longest = "ก".repeat(40);
    party.press("enter");
    party.cx.simulate_input(&longest);
    party.press("enter");
    assert_eq!(party.line_of("Left team").below, longest);
}

#[test]
fn all_are_off_is_said_when_there_is_one() {
    let mut party = Party::start(two_songs(), None, crashed("QK-0001"));
    party.open_plugins();
    assert_eq!(party.said_there(), None);
    let mut party = again(party, english());
    party.add_plugin(&package(&json!({})));
    party.press("left");
    assert_eq!(party.said_there(), None);
    // The key says what it did, also when none was on.
    party.press(&command("shift-x"));
    let off = words::all_plugins(true).english;
    assert_eq!(party.said_there(), Some(off));
}

#[test]
fn each_part_of_the_page_has_its_place() {
    let (mut party, mut screen) = drawn_party_in(two_songs(), english());
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).expect(name);
    let size = |cx: &mut VisualTestContext| {
        cx.update(|window, _| theme::text_size(crate::title_bar::room(window)))
    };
    let text = size(&mut party.cx);
    let same = |one: Pixels, other: Pixels| (one - other).abs() < px(1.);

    let places: Vec<_> = ["a", "b", "c", "d", "e"]
        .map(|start| format!("{start}{}.com", "a".repeat(75)))
        .into();
    let long = json!({"settings": questions(), "about": "W ".repeat(100), "page": "w".repeat(200),
        "by": "b", "license": "W ".repeat(20), "script": "script.js",
        "uses": {"network": places, "home": true, "phones": true}});
    party.offer(&package(&long));
    picture(&mut party, &mut screen);
    let parts = ["offer name", "offer 0", "offer 1"].map(|name| part(&mut party, name));
    let [name, first, second] = parts;
    assert!(name.size.height > first.size.height, "the name is larger");
    assert!(same(second.top() - first.bottom(), text / 3.));
    assert!(party.cx.debug_bounds("hint Up/Down").is_some());
    // A key reads on by less than half of what is in sight.
    let warning = part(&mut party, "offer warning");
    let foot = part(&mut party, "foot");
    let seen = foot.top() - warning.bottom() - text;
    party.press("down");
    picture(&mut party, &mut screen);
    let moved = second.top() - part(&mut party, "offer 1").top();
    assert!(
        moved > seen * 0.3 && moved < seen * 0.5,
        "{moved:?} of {seen:?}"
    );

    party.press("enter");
    party.settle();
    // Off, so that the usual colours are there.
    party.press("enter left down");
    let shown = picture(&mut party, &mut screen);
    let title = part(&mut party, "plugins title");
    let rows = ["plugin 0", "plugin 1", "plugin 1 line"].map(|name| part(&mut party, name));
    assert!(same(rows[0].top() - title.bottom(), text * 1.5));
    let high = text * (theme::LINE_HEIGHT + 0.5);
    assert!(same(rows[0].size.height, high), "{:?}", rows[0]);
    // The selected one stands out, with both of its rows.
    let accent = |bounds| {
        shown
            .places(bounds, ACCENT)
            .iter()
            .map(Vec::len)
            .sum::<usize>()
    };
    let [plain, selected, line] = rows.map(accent);
    assert!(
        plain == 0 && selected > 1000 && line > 1000,
        "{plain} {selected} {line}"
    );
    let foot = part(&mut party, "foot");
    let hint = part(&mut party, "hint Left/Right");
    assert!(same(foot.bottom() - hint.bottom(), text / 2.));

    party.press("enter");
    picture(&mut party, &mut screen);
    let answer = part(&mut party, "answer");
    assert!(answer.top() >= rows[2].top() && answer.bottom() <= rows[2].bottom());
    assert!(same(answer.left() - rows[2].left(), text * 1.5));
}

#[test]
fn a_copy_that_cannot_be_deleted_is_told_and_is_off() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    let copies = party.folder.0.join("data/plugins");
    let copy = copies.join(party.copies().remove(0));
    // No system deletes a folder as if it were a file.
    fs::remove_file(&copy).unwrap();
    fs::create_dir(&copy).unwrap();
    // This has the name of a copy and another ending.
    fs::write(copy.with_extension("txt"), "").unwrap();
    party.press("enter down enter enter");
    party.settle();
    let why = words::refused_plugin(&Refusal::NotRemoved).english;
    assert_eq!(party.said_there(), Some(why));
    assert!(!party.looks_other());
    assert_eq!(
        party.texts(),
        [words::DAMAGED_PLUGIN.english, "Add a plugin"]
    );
}

#[test]
fn why_a_reader_is_not_on_is_said_like_everything_else() {
    use crate::host::NotOn;

    let io = std::io::ErrorKind::StorageFull;
    let broken = qaraoke_plugins::Refusal::Imports;
    for (why, refusal) in [
        (NotOn::NoLibrary, Refusal::NoLibrary),
        (NotOn::NotSaved(io), Refusal::NotSaved),
        (NotOn::Refused(broken.clone()), Refusal::Reader(broken)),
    ] {
        assert_eq!(Refusal::from(why), refusal);
    }
}

#[test]
fn a_damaged_copy_can_go() {
    let mut party = with_reader(two_songs(), english());
    party.add_plugin(&made::plugin("1", "abc", &[]));
    party.wait_until(|party| party.songs_there("Moon"));
    let copy = party
        .folder
        .0
        .join("data/plugins")
        .join(party.copies().remove(0));
    party.add_plugin(&package(&json!({})));
    fs::write(&copy, "broken").unwrap();
    // A copy next to it that is damaged too.
    let other = copy
        .with_file_name("0".repeat(64))
        .with_extension("qaraoke");
    fs::write(other, "broken").unwrap();
    // This is no copy of ours, and stays.
    fs::write(copy.with_file_name("notes.wasm"), "").unwrap();
    let mut party = again(party, english());
    party.open_plugins();
    let line = party.plugin_lines().remove(0);
    assert_eq!(line.text, words::DAMAGED_PLUGIN.english);
    assert_eq!(line.below, words::COPY_LOST.english);
    assert_eq!(party.count_on(), 2);
    let place = |party: &mut Party| party.plugin_lines().iter().position(|it| it.end == "On");
    // The reader is on, and turning it off leaves the look alone.
    assert_eq!(party.texts()[2..], ["Fair", "Add a plugin"]);
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            let reader = plugins
                .added()
                .iter()
                .find(|one| plugins.is_on(&one.hash, cx));
            let reader = reader.unwrap().clone();
            assert!(reader.is_damaged());
            plugins.set_on(&reader.hash, false, cx);
            assert!(!plugins.is_on(&reader.hash, cx));
        });
    });
    assert!(party.looks_other() && party.count_on() == 1);
    assert_eq!(place(&mut party), Some(2));
    party.press("up up enter");
    assert_eq!(party.texts(), ["Remove this plugin"]);
    party.press("enter enter");
    party.settle();
    party.press("up up enter enter enter");
    party.settle();
    assert_eq!(party.texts(), ["Fair", "Add a plugin"]);
    assert_eq!(party.copies().len(), 2);
    assert!(party.looks_other() && party.count_on() == 1);
}

#[test]
fn a_reader_whose_copy_is_lost_after_the_start_says_so() {
    let mut party = with_reader(two_songs(), english());
    party.add_plugin(&made::plugin("1", "abc", &[]));
    let copy = party
        .folder
        .0
        .join("data/plugins")
        .join(party.copies().remove(0));
    party.press("left");
    let good = fs::read(&copy).unwrap();
    fs::remove_file(&copy).unwrap();
    party.press("right");
    let lost = Some(words::COPY_LOST.english.to_owned());
    party.wait_until(|party| party.said_there() == lost);
    party.wait_until(|party| !party.songs_there("Moon"));
    // It is back, and somebody tries again.
    fs::write(&copy, good).unwrap();
    party.press("left right");
    party.wait_until(|party| party.songs_there("Moon"));
    assert_eq!(party.said_there(), None);
}

#[test]
fn a_reader_that_was_given_up_says_so_until_it_is_turned_on_again() {
    let folder = two_songs();
    for number in 0..5 {
        fs::write(folder.songs().join(format!("{number}.abc")), "m").unwrap();
    }
    let mut party = with_reader(folder, english());
    party.add_plugin(&made::plugin("1", "abc", &[]));
    let given_up = Some(words::GIVEN_UP.english.to_owned());
    party.wait_until(|party| party.said_there() == given_up);
    // The five files are known by now, so this time it gets to the song.
    party.press("left right");
    party.wait_until(|party| party.songs_there("Moon"));
    assert_eq!(party.said_there(), None);
}

#[test]
fn without_a_library_nothing_is_added() {
    let folder = two_songs();
    // A file is where the folder of the library should be.
    fs::write(folder.0.join("data"), "").unwrap();
    let mut party = Party::open(folder, None, english());
    let window = party.window.clone();
    party.wait_until(|party| {
        let host = |cx: &App| window.read(cx).host.read(cx).library_trouble().is_some();
        party.cx.read(host)
    });
    assert_eq!(party.offer(&package(&json!({}))), [""; 0]);
    let why = words::refused_plugin(&Refusal::NoLibrary).english;
    assert_eq!(party.said_there(), Some(why));
    party.press(&command("shift-x"));
    let why = words::NEEDS_LIBRARY.english;
    assert_eq!(party.overlay().as_deref(), Some(why));
}

#[test]
fn nothing_is_dropped_under_the_countdown() {
    let mut party = Party::start(two_songs(), None, room_at(eve("22:00:00")));
    party.press(&command("t"));
    let file = party.write_plugin("offered", &package(&json!({})));
    let window = party.window.clone();
    party.wait_until(|party| {
        party
            .cx
            .read(|cx| window.read(cx).countdown.read(cx).holds_song())
    });
    party.drop_file(file.clone());
    // Also when the countdown comes between the drop and this.
    party.cx.update(|_, cx| {
        window.update(cx, |window, cx| {
            window.dropped(&ExternalPaths(vec![file].into()), cx);
        });
    });
    party.settle();
    assert!(party.settings().is_none());
}

/// The longest texts that a plugin can have, in the smallest window.
#[test]
fn nothing_is_cut_off_in_a_small_window() {
    let place = |start: &str| format!("{start}{}.com", "a".repeat(75));
    let places: Vec<_> = ["a", "b", "c", "d", "e"].map(place).into();
    let mut questions = questions();
    questions[0]["name"] = json!("W".repeat(40));
    questions[0]["start"] = json!("W".repeat(40));
    let fields = json!({
        "name": "W".repeat(40), "about": "W".repeat(200), "by": "W".repeat(40), "version": "8".repeat(20),
        "license": "W".repeat(40), "page": "w".repeat(200), "script": "script.js", "settings": questions,
        "uses": {"network": places, "home": true, "phones": true, "microphone": true},
    });
    for language in [Language::Thai, Language::English] {
        let room = english();
        room.lock().unwrap().language = language;
        let (mut party, mut screen) = drawn_party_in(two_songs(), room);
        party.offer(&package(&fields));
        // This draws, and only then there are places.
        picture(&mut party, &mut screen);
        let foot = party.cx.debug_bounds("foot").unwrap();
        // What it may use is there first, and the rest comes with the keys.
        let last = "own 2";
        let mut is_seen = |party: &mut Party, line| {
            picture(party, &mut screen);
            let bounds = party.cx.debug_bounds(line);
            bounds.is_some_and(|it| it.top() >= px(0.) && it.bottom() <= foot.top())
        };
        assert!(is_seen(&mut party, "offer 1") && !is_seen(&mut party, last));
        (0..30).for_each(|_| party.press("down"));
        assert!(is_seen(&mut party, last) && !is_seen(&mut party, "offer 1"));
        assert!(is_seen(&mut party, "offer warning"));
        (0..30).for_each(|_| party.press("up"));
        assert!(is_seen(&mut party, "offer 1"));

        party.press("enter");
        party.settle();
        let page = party.plugins_page().unwrap();
        let fits = |party: &mut Party| party.cx.update(|window, cx| page.read(cx).fits(window, cx));
        assert!(fits(&mut party), "the list in {language:?}");
        party.press("enter");
        assert!(fits(&mut party), "the page in {language:?}");
    }
}

#[test]
fn a_click_selects_and_a_double_click_opens() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({"settings": questions()})));
    party.cx.run_until_parked();
    let middle = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap().center();
    // What is clicked stays selected when something else changes.
    party.add_plugin(&made::named_plugin("Ant", "1", "abc", &[]));
    party.cx.run_until_parked();
    let fair = middle(&mut party, "plugin 1");
    party.cx.simulate_click(fair, Modifiers::none());
    party.press(&command("shift-x"));
    party.press(&command("shift-x"));
    party.settle();
    party.press("enter");
    assert_eq!(party.page(PluginsPage::shown_title), "Fair");
    party.press("escape");
    party.cx.run_until_parked();
    let first = middle(&mut party, "plugin 1 line");
    party.cx.simulate_click(first, Modifiers::none());
    second_click(&mut party, first);
    assert_eq!(party.page(PluginsPage::shown_title), "Fair");
    party.cx.run_until_parked();
    // A click on another row ends what is written.
    let left = middle(&mut party, "plugin 1");
    party.cx.simulate_click(left, Modifiers::none());
    second_click(&mut party, left);
    party.cx.simulate_input("x");
    let lamps = middle(&mut party, "plugin 2 line");
    party.cx.simulate_click(lamps, Modifiers::none());
    assert_eq!(party.plugin_lines()[1].below, "Red");
    party.press("right");
    assert_eq!(party.plugin_lines()[2].below, "10");
}

#[test]
fn a_picture_of_another_kind_is_told_by_its_part() {
    let mut party = Party::start(two_songs(), None, english());
    let manifest = json!({"api": 1, "id": "fair", "name": "Fair", "about": "a", "version": "1", "by": "b",
        "license": "c", "look": "look.json"});
    let look = json!({"background": "a.png"}).to_string();
    let broken = &png([1; 3])[..40];
    let file = zip(&[
        ("plugin.json", manifest.to_string().as_bytes()),
        ("look.json", look.as_bytes()),
        ("a.png", broken),
    ]);
    assert_eq!(party.offer(&file), [""; 0]);
    assert!(
        party
            .said_there()
            .unwrap()
            .ends_with("Its background picture does not open")
    );
}

#[test]
fn the_notice_goes_from_the_screen() {
    let (mut party, mut screen) = drawn_party_in(two_songs(), english());
    party.press(&command(","));
    let before = picture(&mut party, &mut screen);
    party.press(&command("shift-x"));
    let during = picture(&mut party, &mut screen);
    let notice = party.cx.debug_bounds("notice").unwrap();
    let text = party
        .cx
        .update(|window, _| theme::text_size(crate::title_bar::room(window)));
    assert!(notice.size.height < text * 3., "one line with some room");
    party.cx.advance_clock(ms(3000));
    let after = picture(&mut party, &mut screen);
    let pixels = |shown: &Picture| shown.image.pixels().to_vec();
    assert!(pixels(&before) != pixels(&during));
    assert!(pixels(&before) == pixels(&after));
}

/// The longest reader fills the window with what it says, and the warning stays.
#[test]
fn no_reader_moves_the_warning_out_of_sight() {
    let endings = |letter: &str| {
        let ending = |number| format!("{}{number}", letter.repeat(15));
        (0..8).map(ending).collect::<Vec<_>>()
    };
    let about = json!({"api": 1, "name": "W".repeat(40), "version": "8".repeat(20), "by": "W".repeat(40),
        "page": "w".repeat(200), "opens": endings("w"), "with": endings("m")});
    let file = made::described_plugin(&about.to_string());
    for language in [Language::Thai, Language::English] {
        let room = english();
        room.lock().unwrap().language = language;
        let (mut party, mut screen) = drawn_party_in(two_songs(), room);
        let offer = party.offer(&file);
        assert!(offer[3].contains(".mmmmmmmmmmmmmmm7"), "{offer:?}");
        for keys in ["", "down down down down down down down down"] {
            party.press(keys);
            picture(&mut party, &mut screen);
            let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
            let [title, warning, name, foot] =
                ["plugins title", "offer warning", "offer name", "foot"]
                    .map(|name| part(&mut party, name));
            assert!(warning.top() >= title.bottom() && warning.bottom() < foot.top());
            assert!(keys.is_empty() == (name.top() > warning.bottom()));
        }
        party.press("enter");
        party.settle();
        let page = party.plugins_page().unwrap();
        let fits = |party: &mut Party| party.cx.update(|window, cx| page.read(cx).fits(window, cx));
        assert!(fits(&mut party), "the list in {language:?}");
        party.press("enter");
        assert!(fits(&mut party), "the page in {language:?}");
    }
}

#[test]
fn each_question_starts_at_its_top() {
    let (mut party, mut screen) = drawn_party_in(two_songs(), english());
    let places = ["a", "b", "c", "d", "e"].map(|start| format!("{start}{}.com", "a".repeat(75)));
    let long = json!({"about": "W ".repeat(100), "page": "w".repeat(200),
        "uses": {"network": places, "home": true}});
    let mut name = |party: &mut Party| {
        picture(party, &mut screen);
        party.cx.debug_bounds("offer name").unwrap()
    };
    party.offer(&package(&long));
    let top = name(&mut party);
    (0..30).for_each(|_| party.press("down"));
    assert!(name(&mut party).top() < top.top());
    party.press("escape");
    party.offer(&package(&long));
    assert_eq!(name(&mut party), top);
    // Also when nobody answered the first one.
    (0..30).for_each(|_| party.press("down"));
    party.offer(&package(&long));
    assert_eq!(name(&mut party), top);
}

#[test]
fn only_a_fresh_enter_says_yes() {
    let mut party = Party::start(two_songs(), None, english());
    party.offer(&package(&json!({})));
    // Somebody wants to pause the song.
    party.press("space");
    party.settle();
    assert!(!party.page(PluginsPage::shown_offer).is_empty());
    party.press("escape");

    // The Enter of the file dialog goes on, and on X11 each repeat looks like a press.
    party.press("enter");
    let file = party.write_plugin("offered", &package(&json!({})));
    party.choose_file(file);
    let window = party.window.clone();
    party.wait_until(|party| {
        let plugins = |cx: &App| window.read(cx).plugins.read(cx).offer().is_some();
        party.cx.read(plugins)
    });
    for wait in [0, 600, 30, 30, 600, 699] {
        party.cx.advance_clock(ms(wait));
        party.press("enter");
        assert!(!party.page(PluginsPage::shown_offer).is_empty(), "{wait}");
    }
    assert_eq!(party.copies(), [""; 0]);
    party.cx.advance_clock(ms(700));
    party.press("enter");
    party.settle();
    assert_eq!(party.texts(), ["Fair", "Add a plugin"]);
    // Space goes on choosing where nothing is asked.
    party.press("space");
    assert_eq!(party.page(PluginsPage::shown_title), "Fair");
}

/// Whoever presses it too early sees why nothing happens.
#[test]
fn enter_is_quiet_until_it_counts() {
    let (mut party, mut screen) = drawn_party_in(two_songs(), english());
    party.open_plugins();
    let mut is_bright = |party: &mut Party, key| {
        let shown = picture(party, &mut screen);
        let hint = party.cx.debug_bounds(key).unwrap();
        shown.count(hint, TEXT) > 0
    };
    assert!(is_bright(&mut party, "hint Enter"));
    party.press("enter");
    let file = party.write_plugin("offered", &package(&json!({})));
    party.choose_file(file);
    party.wait_until(|party| !party.page(PluginsPage::shown_offer).is_empty());
    assert!(!is_bright(&mut party, "hint Enter"));
    assert!(is_bright(&mut party, "hint Esc"));
    party.cx.advance_clock(ms(699));
    assert!(!is_bright(&mut party, "hint Enter"));
    // Too early, so it has to rest again.
    party.press("enter");
    party.cx.advance_clock(ms(699));
    assert!(!is_bright(&mut party, "hint Enter"));
    party.cx.advance_clock(ms(1));
    assert!(is_bright(&mut party, "hint Enter"));
}

#[test]
fn what_a_plugin_says_about_itself_stands_apart() {
    let (mut party, mut screen) = drawn_party_in(two_songs(), english());
    party.offer(&package(&json!({})));
    picture(&mut party, &mut screen);
    let text = party
        .cx
        .update(|window, _| theme::text_size(crate::title_bar::room(window)));
    let [ours, last, own, first, second] = ["offer 0", "offer 2", "own", "own 0", "own 1"]
        .map(|name| party.cx.debug_bounds(name).expect(name));
    let same = |one: Pixels, other: Pixels| (one - other).abs() < px(1.);
    assert!(same(own.top() - last.bottom(), text * (1. / 3. + 1. / 2.)));
    assert!(same(second.top() - first.bottom(), text / 3.));
    // Each is one line, and its own are smaller.
    assert!(first.size.height < ours.size.height);
}

#[test]
fn a_question_says_which_files_a_reader_gets_and_takes_over() {
    let mut party = Party::start(two_songs(), None, english());
    let offer = party.offer(&made::plugin("1", "abc", &["mid", "txt"]));
    let with = "It uses no network, no microphone and no phones of guests. \
        It also reads the .mid .txt with the name of a song, and no other file";
    assert_eq!(offer[3..], [with]);
    party.press("enter");
    party.settle();
    let takes = "Reads .abc from now on, in the place of Test";
    let offer = party.offer(&made::named_plugin("Xylo", "1", "abc", &[]));
    assert_eq!(offer.last().unwrap(), takes);
    // Its own next version, another ending and one that is off have nothing that it could take.
    for file in [
        made::plugin("1", "abc", &["mid", "txt"]),
        made::plugin("2", "abc", &[]),
        made::named_plugin("Xylo", "1", "xyz", &[]),
    ] {
        let offer = party.offer(&file);
        assert!(
            !offer.iter().any(|line| line.contains("from now on")),
            "{offer:?}"
        );
    }
    party.press("escape left");
    let offer = party.offer(&made::named_plugin("Xylo", "1", "abc", &[]));
    assert!(!offer.contains(&takes.to_owned()));
}

#[test]
fn a_yes_and_the_answers_stay_with_the_maker() {
    let mut party = Party::start(two_songs(), None, english());
    party.give_all();
    let uses = json!({"microphone": true, "home": true});
    party.add_plugin(&package(&json!({"uses": uses, "settings": questions()})));
    party.press("enter down down right down down down left");
    assert_eq!(party.line_of("Lamps").below, "10");
    let offer = party.offer(&package(
        &json!({"by": "Else", "uses": uses, "settings": questions()}),
    ));
    assert_eq!(offer[3], "Takes the place of Fair 1 by Somebody");
    let other =
        "This one is by Else, not by Somebody. What was set and allowed before does not go along";
    assert_eq!(offer[4], other);
    let marked = |line: &&String| line.starts_with("New in") || line.starts_with("Stays off");
    assert_eq!(offer.iter().find(marked), None);
    party.press("enter");
    party.settle();
    party.press("enter");
    assert_eq!(party.line_of("Lamps").below, "5");
    for name in ["Microphone", "Devices at home"] {
        assert_eq!(party.line_of(name).end, "Yes");
    }
}

#[test]
fn what_was_taken_back_stays_so_after_a_version_that_does_not_ask() {
    let mut party = Party::start(two_songs(), None, english());
    party.give_all();
    let uses = json!({"microphone": true});
    party.add_plugin(&package(&json!({"uses": uses})));
    party.press("enter down left escape");
    party.add_plugin(&package(&json!({"version": "2"})));
    let offer = party.offer(&package(&json!({"version": "3", "uses": uses})));
    assert!(
        offer.iter().any(|line| line.starts_with("Stays off")),
        "{offer:?}"
    );
    party.press("enter");
    party.settle();
    party.press("enter");
    assert_eq!(party.line_of("Microphone").end, "No");
}

#[test]
fn a_look_that_is_turned_off_while_it_opens_stays_off() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.press(&command("shift-x"));
    let window = party.window.clone();
    party.cx.update(|_, cx| {
        let plugins = window.read(cx).plugins.clone();
        plugins.update(cx, |plugins, cx| {
            let hash = plugins.added()[0].hash.clone();
            assert_eq!(plugins.toggle_all(cx).ok(), Some(false));
            assert!(plugins.is_busy());
            plugins.set_on(&hash, false, cx);
        });
    });
    party.settle();
    assert!(!party.looks_other());
    assert_eq!(party.line_of("Fair").end, "Off");
}

#[test]
fn a_copy_that_is_gone_is_not_counted() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.add_plugin(&made::plugin("1", "abc", &[]));
    let copies = party.folder.0.join("data/plugins");
    let reader = party
        .copies()
        .into_iter()
        .find(|name| name.ends_with(".wasm"));
    fs::remove_file(copies.join(reader.unwrap())).unwrap();
    let mut party = again(party, english());
    assert_eq!(party.plugins_row(), "1 of 1 on");
    let window = party.window.clone();
    let reported = |cx: &App| window.read(cx).plugins.read(cx).count_for_report(cx);
    assert_eq!(party.cx.read(reported), 1);
}

#[test]
fn what_was_added_is_selected() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({"id": "zoo", "name": "Zoo"})));
    party.add_plugin(&package(&json!({"id": "ant", "name": "Ant"})));
    party.press("enter");
    assert_eq!(party.page(PluginsPage::shown_title), "Ant");
    party.press("escape down");
    // It stays with its plugin when another one comes before it.
    party.add_plugin(&made::named_plugin("Bee", "1", "abc", &[]));
    assert_eq!(party.texts(), ["Ant", "Bee", "Zoo", "Add a plugin"]);
    party.press("enter");
    assert_eq!(party.page(PluginsPage::shown_title), "Bee");
}

#[test]
fn a_file_that_is_chosen_after_the_page_is_closed_asks_nobody() {
    let mut party = Party::start(two_songs(), None, english());
    party.open_plugins();
    party.press("enter");
    party.press(&command(","));
    let file = party.write_plugin("offered", &package(&json!({})));
    party.choose_file(file);
    party.settle();
    party.open_plugins();
    assert_eq!(party.page(PluginsPage::shown_offer), [""; 0]);
}

#[test]
fn a_reader_that_was_given_up_tries_again_when_its_file_is_added_again() {
    let folder = two_songs();
    for number in 0..5 {
        fs::write(folder.songs().join(format!("{number}.abc")), "m").unwrap();
    }
    let mut party = with_reader(folder, english());
    let file = made::plugin("1", "abc", &[]);
    party.add_plugin(&file);
    let given_up = Some(words::GIVEN_UP.english.to_owned());
    party.wait_until(|party| party.said_there() == given_up);
    party.add_plugin(&file);
    party.wait_until(|party| party.songs_there("Moon"));
    assert_eq!(party.said_there(), None);
}

#[test]
fn a_copy_that_cannot_be_kept_leaves_nothing() {
    let folder = Folder::new();
    let copy = folder.0.join("plugins/copy.wasm");
    // No system puts a file in the place of a folder.
    fs::create_dir_all(copy.join("inside")).unwrap();
    assert!(crate::plugins::keep(b"plugin", &copy).is_err());
    assert_eq!(fs::read_dir(folder.0.join("plugins")).unwrap().count(), 1);
}

/// Flashing is dangerous for some people. On X11 a repeat looks like a press.
#[test]
fn a_key_that_is_held_down_turns_a_look_on_or_off_once() {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    assert!(party.looks_other());
    for marks_repeats in [true, false] {
        for name in ["left", "right"] {
            let is_on = party.looks_other();
            assert_eq!(
                party.changes_while_held(name, marks_repeats, Party::looks_other),
                1
            );
            assert_eq!(party.looks_other(), !is_on);
            party.let_go_of(name);
        }
    }
    // Two quick presses are two changes.
    party.press("right right");
    assert!(party.looks_other());
}

#[test]
fn only_numbers_and_choices_repeat_on_the_page_of_a_plugin() {
    let mut party = Party::start(two_songs(), None, english());
    party.give_all();
    let settings = json!([
        {"id": "speed", "name": "Speed", "kind": "number", "from": 0, "to": 100, "step": 1, "start": 0},
        {"id": "place", "name": "Place", "kind": "choice", "start": "near",
         "choices": [{"id": "near", "name": "Near"}, {"id": "far", "name": "Far"}]},
        {"id": "lamps", "name": "Lamps", "kind": "switch", "start": true},
    ]);
    let fields = json!({"settings": settings, "uses": {"microphone": true}, "script": "script.js"});
    party.add_plugin(&package(&fields));
    party.press("enter");
    let rows = [
        (words::USE_PLUGIN.english, 1),
        ("Speed", 12),
        ("Place", 12),
        ("Lamps", 1),
        ("Microphone", 1),
        (words::REMOVE_PLUGIN.english, 0),
    ];
    for (row, changes) in rows {
        for marks_repeats in [true, false] {
            let line = |party: &mut Party| party.line_of(row);
            assert_eq!(
                party.changes_while_held("right", marks_repeats, line),
                changes,
                "{row}"
            );
            party.let_go_of("right");
        }
        party.press("down");
    }
}

/// With the look on, and holds Left until it is off. Then another window has the keyboard for a moment, where nobody
/// hears that the key is let go.
fn left_held_before_another_window() -> Party {
    let mut party = Party::start(two_songs(), None, english());
    party.add_plugin(&package(&json!({})));
    party.cx.update(|window, _| window.activate_window());
    party.cx.run_until_parked();
    party.changes_while_held("left", false, Party::looks_other);
    assert!(!party.looks_other());
    party.cx.deactivate_window();
    party.cx.update(|window, _| window.activate_window());
    party.cx.run_until_parked();
    party
}

#[test]
fn a_press_counts_after_another_window_had_the_keyboard() {
    let mut party = left_held_before_another_window();
    let changes = party.changes_while_held("left", false, Party::looks_other);
    assert_eq!(changes, 1);
}

#[test]
fn a_key_that_is_still_down_after_another_window_had_the_keyboard_changes_nothing() {
    let mut party = left_held_before_another_window();
    party.cx.simulate_event(KeyDownEvent {
        keystroke: key("left"),
        is_held: true,
        prefer_character_input: false,
    });
    assert!(!party.looks_other());
}

/// Nobody sees the settings then.
#[test]
fn left_and_right_change_nothing_under_the_countdown() {
    let mut party = Party::start(two_songs(), None, room_at(eve("22:00:00")));
    party.add_plugin(&package(&json!({})));
    party.press(&command("t"));
    assert!(party.is_held());
    party.press("left");
    assert!(party.looks_other());
    party.press(&command("t"));
    assert!(!party.is_held());
    party.press("left");
    assert!(!party.looks_other());
}
