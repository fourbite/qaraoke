//! Who sings: the field for the name, taking turns, and where the name shows.

use super::*;

const AEK: &str = "พี่เอ";

/// The text in the field, the names below it, and the selected one.
type Naming = (String, Vec<String>, Option<String>);

impl Party {
    fn read<T>(&mut self, read: impl FnOnce(&MainWindow, &App) -> T) -> T {
        let window = self.window.clone();
        self.cx.read(|cx| read(window.read(cx), cx))
    }

    fn naming(&mut self) -> Option<Naming> {
        self.read(|window, cx| window.picker.read(cx).naming(cx))
    }

    fn names(&mut self) -> Vec<String> {
        self.naming().expect("the field is open").1
    }

    /// The songs that wait, each with its singer.
    fn singers(&mut self) -> Vec<(String, Option<String>)> {
        self.read(|window, cx| {
            let host = window.host.read(cx);
            let waiting = host.waiting().iter();
            let songs = waiting.map(|entry| (host.title(&entry.path), entry.singer.clone()));
            songs.collect()
        })
    }

    /// Says who sings the selected song of the queue.
    pub(super) fn name(&mut self, name: &str) {
        self.press(&command("n"));
        self.cx.simulate_input(name);
        self.press("enter");
        assert_eq!(self.naming(), None);
    }

    fn center(&mut self, row: &'static str) -> gpui::Point<Pixels> {
        self.cx.run_until_parked_with_frame();
        self.cx.debug_bounds(row).unwrap().center()
    }

    fn click(&mut self, row: &'static str) {
        let row = self.center(row);
        self.cx.simulate_click(row, Modifiers::none());
    }

    fn singer_on_stage(&mut self) -> Option<String> {
        self.read(|window, cx| {
            let stage = window.stage.as_ref()?.read(cx);
            stage.singer().map(str::to_owned)
        })
    }
}

fn song(title: &str, singer: &str) -> (String, Option<String>) {
    let singer = (!singer.is_empty()).then(|| singer.to_owned());
    (title.to_owned(), singer)
}

/// Moon is on, and the others wait. The keys are at the first of them.
fn party_with_queue(titles: &[&str]) -> Party {
    let mut party = Party::new(four_songs());
    wait_with(&mut party, titles);
    party
}

fn wait_with(party: &mut Party, titles: &[&str]) {
    party.sing("Moon");
    party.add_to_queue(titles);
    party.press("escape tab");
}

fn shifted_n() -> String {
    command("shift-n")
}

#[test]
fn a_name_is_typed_once_and_stays_for_the_next_songs() {
    let mut party = party_with_queue(&["Star", "Rain"]);
    party.press("down");
    party.name(AEK);
    assert_eq!(party.singers(), [song("Star", ""), song("Rain", AEK)]);
    // The search did not get it, and gets the next letter.
    assert_eq!(party.searched(), "");
    party.add_to_queue(&["Sun"]);
    assert_eq!(party.singers()[2], song("Sun", AEK));

    // Another one is chosen, and then nobody.
    party.press("escape tab up up");
    party.name("Malee");
    party.add_to_queue(&["Star"]);
    assert_eq!(party.singers()[3], song("Star", "Malee"));
    party.press("escape tab");
    party.press(&command("n"));
    party.press("backspace enter");
    party.add_to_queue(&["Star"]);
    assert_eq!(party.singers()[4], song("Star", ""));
    assert_eq!(
        party
            .singers()
            .iter()
            .filter(|song| song.1.is_none())
            .count(),
        2
    );
}

#[test]
fn names_are_offered_while_typing_and_esc_leaves_the_song_as_it_is() {
    let mut party = party_with_queue(&["Star"]);
    for name in ["Aom", "Bee", "Malee", "Mali", "Somchai", AEK] {
        party.name(name);
        // The last one that was used is the first one that is offered, and each has another time.
        party.cx.advance_clock(ms(1000));
    }
    party.press(&command("n"));
    let (text, names, selected) = party.naming().unwrap();
    // The name of the song hides no other, and the first letter takes its place.
    assert_eq!((text.as_str(), names.len(), selected), (AEK, 5, None));
    party.cx.simulate_input("mal");
    let (text, mut names, _) = party.naming().unwrap();
    names.sort();
    assert_eq!(text, "mal");
    assert_eq!(names, ["Malee", "Mali"]);
    assert_eq!(party.titles().len(), 4, "the search is another one");

    // Down goes to the names, not further than the last, and up goes back to the field.
    let names = party.names();
    let selected = |party: &mut Party| party.naming().unwrap().2;
    party.press("down");
    assert_eq!(selected(&mut party).as_ref(), Some(&names[0]));
    party.press("down down down");
    assert_eq!(selected(&mut party).as_ref(), Some(&names[1]));
    party.press("up up up");
    assert_eq!(selected(&mut party), None);
    party.press("down escape");
    assert_eq!(party.naming(), None);
    assert_eq!(party.singers(), [song("Star", AEK)]);

    party.press(&command("n"));
    party.cx.simulate_input("mal");
    party.press("down down enter");
    assert_eq!(party.singers(), [song("Star", &names[1])]);
}

#[test]
fn the_field_is_edited_like_the_search_and_other_keys_do_nothing_there() {
    let mut party = party_with_queue(&["Star", "Rain"]);
    party.press(&command("n"));
    party.cx.simulate_input("abc");
    party.press("left backspace home delete");
    assert_eq!(party.naming().unwrap().0, "c");
    party.press("tab");
    party.press(&command("down"));
    party.press(&command("d"));
    party.press(&command("2"));
    party.press(&shifted_n());
    // Without a selected name, this key does not take the song out of the queue either.
    party.press(&command("backspace"));
    assert_eq!(party.naming().unwrap().0, "c");
    assert_eq!(party.queue(), ["Star", "Rain"]);
    assert!(!party.read(|window, cx| window.host.read(cx).takes_turns()));
    assert!(!party.read(|window, cx| window.host.read(cx).has_favourites()));
    party.press("escape");
    // Without the queue there is no song to name.
    party.press("tab");
    party.press(&command("n"));
    assert_eq!(party.naming(), None);
}

#[test]
fn a_name_is_deleted_everywhere_after_one_question() {
    let mut party = party_with_queue(&["Star", "Rain"]);
    party.name("Malee");
    party.press("down");
    party.name(AEK);
    let asks = |party: &mut Party| party.picker(Picker::asks_to_delete);
    party.press(&command("n"));
    party.cx.simulate_input(AEK);
    party.press("down");
    // However long the key is held down, somebody has to press it again.
    party.hold_down(&command("backspace"));
    assert!(asks(&mut party));
    party.press("up");
    assert!(!asks(&mut party));
    party.press("down");
    party.press(&command("backspace"));
    assert_eq!(party.names(), [AEK]);
    party.press(&command("backspace"));
    // It is not in the field any more, where Enter would take it again.
    let expected = (String::new(), vec!["Malee".to_owned()], None);
    assert_eq!(party.naming(), Some(expected));
    party.press("escape");
    assert_eq!(party.singers(), [song("Star", "Malee"), song("Rain", "")]);
    party.add_to_queue(&["Sun"]);
    assert_eq!(party.singers()[2], song("Sun", ""));
}

#[test]
fn singers_take_turns_and_the_key_acts_once() {
    let mut party = party_with_queue(&["Star", "Rain", "Sun"]);
    for name in [AEK, AEK, "Malee"] {
        party.name(name);
        party.press("down");
    }
    let says_so = |party: &mut Party| {
        party.cx.run_until_parked_with_frame();
        party.cx.debug_bounds("turns").is_some()
    };
    assert!(!says_so(&mut party));
    party.hold_down(&shifted_n());
    assert!(says_so(&mut party));
    assert_eq!(party.queue(), ["Star", "Sun", "Rain"]);
    // The selection went with its song, and one that is moved stays where it is put.
    party.press("down");
    party.press(&format!("{0} {0}", command("up")));
    assert_eq!(party.queue(), ["Rain", "Sun", "Star"]);
    // The key works from the songs too. The order stays.
    party.press("tab");
    party.press(&shifted_n());
    assert!(!says_so(&mut party));
    assert_eq!(party.queue(), ["Rain", "Sun", "Star"]);
    party.add_to_queue(&["Sun"]);
    assert_eq!(party.queue(), ["Rain", "Sun", "Star", "Sun"]);
}

#[test]
fn a_song_that_cannot_be_reached_costs_its_singer_no_turn() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain", "Sun"]);
    party.press("escape tab");
    for name in [AEK, "Malee", AEK] {
        party.name(name);
        party.press("down");
    }
    party.press(&shifted_n());
    assert_eq!(party.queue(), ["Star", "Rain", "Sun"]);
    take_away(&party.folder, "Star");
    party.press(&command("right"));
    party.wait_for("Rain");
    // The one that was passed over is next again, and then the other one of the same singer.
    assert_eq!(party.queue(), ["Star", "Sun"]);
    party.press(&command("right"));
    party.wait_for("Sun");
}

#[test]
fn the_break_and_the_stage_say_who_sings_and_the_history_keeps_it() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Star", "Rain"]);
    party.press("escape tab");
    party.name(AEK);
    party.press("tab escape");
    assert!(party.is_on_stage());
    assert_eq!(party.singer_on_stage(), None);
    let shows = |party: &mut Party| {
        party.cx.run_until_parked_with_frame();
        party.cx.debug_bounds("next singer").is_some()
    };
    party.wait_until(|party| {
        party.play(ms(100));
        party.song_on().is_none()
    });
    assert!(shows(&mut party));
    let next = |party: &mut Party| {
        party.read(|window, cx| window.host.read(cx).next_singer().map(str::to_owned))
    };
    assert_eq!(next(&mut party).as_deref(), Some(AEK));
    party.press("enter");
    party.wait_for("Star");
    assert_eq!(party.singer_on_stage().as_deref(), Some(AEK));

    // The one after it has no name, and neither the break nor the stage says one.
    party.wait_until(|party| {
        party.play(ms(100));
        party.song_on().is_none()
    });
    assert!(!shows(&mut party));
    party.press("enter");
    party.wait_for("Rain");
    assert_eq!(party.singer_on_stage(), None);

    // Nothing about the singer is in the log.
    let logged = party.logged();
    assert!(!logged.is_empty());
    for event in logged {
        assert!(!event.to_string().contains(AEK), "{event}");
    }
    drop_party(party, |folder| {
        let database = rusqlite::Connection::open(folder.0.join("data/library.db")).unwrap();
        let mut rows = database
            .prepare("SELECT singer FROM history ORDER BY id")
            .unwrap();
        let rows = rows.query_map([], |row| row.get(0)).unwrap();
        let singers: Vec<Option<String>> = rows.map(Result::unwrap).collect();
        assert_eq!(singers, [None, Some(AEK.to_owned())]);
    });
}

#[test]
fn a_song_that_somebody_chose_has_the_last_name() {
    let mut party = party_with_queue(&["Star", "Rain"]);
    party.name(AEK);
    party.press("tab");
    party.sing("Sun");
    assert_eq!(party.singer_on_stage().as_deref(), Some(AEK));
    // A name that is deleted leaves the stage too.
    party.press("escape escape tab");
    party.press(&command("n"));
    party.press("down");
    party.press(&format!("{0} {0}", command("backspace")));
    assert_eq!(party.singer_on_stage(), None);
}

#[test]
fn the_field_goes_with_its_song_and_when_somebody_searches() {
    let mut party = party_with_queue(&["Star", "Rain"]);
    party.press(&command("n"));
    party.press(&command("right"));
    party.wait_for("Star");
    assert_eq!(party.naming(), None);
    party.cx.simulate_input("su");
    assert_eq!(party.searched(), "su");

    // A song that starts leaves the field of another one open.
    let mut party = party_with_queue(&["Star", "Rain", "Sun"]);
    party.press("down down");
    party.press(&command("n"));
    party.cx.simulate_input("Ma");
    party.press(&command("right"));
    party.wait_for("Star");
    party.cx.simulate_input("lee");
    party.press("enter");
    assert_eq!(party.singers(), [song("Rain", ""), song("Sun", "Malee")]);

    party.press(&command("n"));
    party.press(&command(","));
    party.cx.simulate_input("x");
    assert_eq!(party.naming(), None);
    assert_eq!(party.searched(), "x");
}

#[test]
fn a_song_that_starts_does_not_take_the_screen_from_a_name() {
    let mut party = party_with_queue(&["Star", "Rain"]);
    let window = party.cx.windows()[0];
    // Nothing is read between these keys.
    for name in [&command("enter"), "down", &command("n")] {
        party.cx.dispatch_keystroke(window, key(name));
    }
    party.wait_for("Star");
    assert!(!party.is_on_stage());
    party.cx.simulate_input("Malee");
    party.press("enter");
    assert_eq!(party.singers(), [song("Rain", "Malee")]);
}

#[test]
fn the_names_and_the_songs_below_them_work_with_the_mouse() {
    let mut party = party_with_queue(&["Star", "Rain", "Sun"]);
    for name in ["Malee", AEK] {
        party.name(name);
    }
    party.press(&command("n"));
    // The field, its two names, and then the other songs.
    party.click("queued 0");
    let names = party.names();
    party.click("queued 2");
    assert_eq!(party.naming().unwrap().2.as_ref(), Some(&names[1]));
    let row = party.center("queued 2");
    second_click(&mut party, row);
    assert_eq!(party.singers()[0], song("Star", &names[1]));

    party.press(&command("n"));
    party.click("queued 4");
    assert_eq!(party.naming(), None);
    party.press(&command("backspace"));
    assert_eq!(party.queue(), ["Star", "Rain"]);
    party.press("up");
    party.press(&command("n"));
    party.click("song 0");
    assert_eq!(party.naming(), None);
    party.cx.simulate_input("s");
    assert_eq!(party.searched(), "s");
}

#[test]
fn a_name_is_drawn_before_the_title_and_the_field_takes_its_room() {
    let (mut party, mut screen) = drawn_party(four_songs());
    party.use_sound_font();
    party.add_folder();
    wait_with(&mut party, &["Star", "Rain"]);
    party.press("tab");
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let shown = picture(&mut party, &mut screen);
    let first = part(&mut party, "queued 0");
    assert_eq!(shown.count(first, ACCENT), 0);

    party.press("tab");
    party.name("Malee");
    party.press("tab");
    let shown = picture(&mut party, &mut screen);
    let ends = |color| {
        let places = shown.places(first, color);
        let places = places.into_iter().flatten();
        places.fold((usize::MAX, 0), |(left, right), at| {
            (left.min(at), right.max(at))
        })
    };
    let (name, title) = (ends(ACCENT), ends(TEXT));
    assert!(name.0 < name.1 && name.1 < title.0, "{name:?} {title:?}");

    // The field has a cursor and the search has none. The names are below it, and the rest below them.
    let search = part(&mut party, "search");
    assert!(shown.count(search, ACCENT) > 0);
    party.press("tab");
    party.press(&command("n"));
    party.cx.simulate_input("M");
    let shown = picture(&mut party, &mut screen);
    assert_eq!(shown.count(search, ACCENT), 0);
    assert!(shown.count(first, ACCENT) > 0);
    assert!(shown.count(part(&mut party, "queued 1"), TEXT) > 0);
    let last = part(&mut party, "queued 2");
    assert!(shown.count(last, TEXT) > 0);
    party.press("down");
    let shown = picture(&mut party, &mut screen);
    let name = part(&mut party, "queued 1");
    assert!(shown.count(name, ACCENT) > shown.count(name, BACKGROUND));
}
