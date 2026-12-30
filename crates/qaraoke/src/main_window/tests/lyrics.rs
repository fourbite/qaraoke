//! Songs that are found by their lyrics.

use super::*;

/// Three songs that sing of the moon, and one of them says so in its title.
fn songs() -> Folder {
    let folder = Folder::new();
    folder.add_song_with("Moon", "", 60_000, &["up in the sky"]);
    let lines = ["Hello  my friend", "The MOON is up", "ร้องเพลงด้วยกันที่ริมน้ำ"];
    folder.add_song_with("Evening", "Malee", 60_000, &lines);
    folder.add_song_with("Night", "", 60_000, &["the moon", "went away"]);
    folder
}

impl Party {
    fn lines(&mut self) -> Vec<Option<String>> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).picker.read(cx).lines(cx))
    }

    fn look_for(&mut self, text: &str) -> Vec<(String, Option<String>)> {
        self.press("escape");
        self.cx.simulate_input(text);
        let titles = self.titles();
        titles.into_iter().zip(self.lines()).collect()
    }
}

fn found(title: &str, line: Option<&str>) -> (String, Option<String>) {
    (title.to_owned(), line.map(str::to_owned))
}

#[test]
fn a_song_found_by_its_lyrics_comes_last_with_the_line() {
    let mut party = Party::new(songs());
    let all = [
        found("Moon", None),
        found("Evening", Some("The MOON is up")),
        found("Night", Some("the moon")),
    ];
    assert_eq!(party.look_for("moon"), all);
    let evening = [found("Evening", Some("ร้องเพลงด้วยกันที่ริมน้ำ"))];
    assert_eq!(party.look_for("ริมน้ำ"), evening);
    assert_eq!(party.look_for("malee"), [found("Evening", None)]);
    assert_eq!(party.logged(), [Event::SpeakerOpened(Some(2048))]);
}

#[test]
fn a_song_found_by_its_lyrics_is_sung_with_enter() {
    let mut party = Party::new(songs());
    party.look_for("moon");
    party.press("down down up");
    assert_eq!(party.selected().as_deref(), Some("Evening"));
    party.press("enter");
    party.wait_for("Evening");
    assert!(party.is_on_stage());
}

#[test]
fn the_line_is_below_the_title_and_belongs_to_its_song() {
    let (mut party, mut screen) = drawn_party(songs());
    party.use_sound_font();
    party.add_folder();
    party.look_for("moon");
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let shown = picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds("song 0 line").is_none());
    let [title, line] = ["song 1", "song 1 line"].map(|name| part(&mut party, name));
    assert_eq!(title.bottom(), line.top());
    assert_eq!(title.size.height, line.size.height);
    assert_eq!(line.bottom(), part(&mut party, "song 2").top());
    assert!(shown.count(title, TEXT) > 50 && shown.count(line, MUTED) > 50);
    assert_eq!(shown.count(line, TEXT), 0);

    // A click on either of them selects the song, and both rows are bright.
    party.cx.simulate_click(line.center(), Modifiers::none());
    assert_eq!(party.selected().as_deref(), Some("Evening"));
    let shown = picture(&mut party, &mut screen);
    for row in [title, line] {
        assert!(shown.count(row, ACCENT) > 1000);
        assert!(shown.count(row, BACKGROUND) > 50);
    }
    second_click(&mut party, line.center());
    party.wait_for("Evening");
}

#[test]
fn both_rows_of_the_selected_song_are_always_in_sight() {
    let folder = Folder::new();
    for number in 10..40 {
        folder.add_song_with(&format!("Song {number}"), "", 4000, &["the moon"]);
    }
    let (mut party, _screen) = drawn_party(folder);
    party.add_folder();
    party.look_for("moon");
    let step = |party: &mut Party, key: &str, place: usize| {
        party.press(key);
        party.cx.run_until_parked_with_frame();
        let names: [&'static str; 2] = [
            format!("song {place}").leak(),
            format!("song {place} line").leak(),
        ];
        let [title, line] = names.map(|name| party.cx.debug_bounds(name).unwrap());
        let list = [
            party.cx.debug_bounds("list all"),
            party.cx.debug_bounds("foot"),
        ];
        let [top, bottom] = list.map(Option::unwrap);
        assert!(title.top() >= top.bottom(), "{place}");
        assert!(line.bottom() <= bottom.top(), "{place}");
    };
    for place in 1..30 {
        step(&mut party, "down", place);
    }
    for place in (0..29).rev() {
        step(&mut party, "up", place);
    }
}

/// Holding the key would fill the queue with the song.
#[test]
fn enter_that_is_held_down_adds_a_song_once() {
    let mut party = Party::new(songs());
    party.sing("Moon");
    party.press("escape escape");
    party.hold_down("enter");
    assert_eq!(party.queue().len(), 1);
}
