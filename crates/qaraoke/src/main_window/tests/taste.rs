//! Favourites, the history, and the lists of the picker.

use qaraoke_library::SongList;

use super::*;

impl Party {
    fn shows(&mut self, key: &str) -> Vec<String> {
        self.press(&command(key));
        self.titles()
    }

    fn sung(&mut self) -> Vec<String> {
        self.listed(SongList::Lately)
    }

    pub(super) fn listed(&mut self, list: SongList) -> Vec<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let songs = window.read(cx).host.read(cx).search_in(list, "");
            songs.iter().map(|song| song.title.clone()).collect()
        })
    }

    /// Presses a key and does not let go of it for a while.
    pub(super) fn hold(&mut self, name: &str) {
        for is_held in [false, true, true, true] {
            self.cx.simulate_event(KeyDownEvent {
                keystroke: key(name),
                is_held,
                prefer_character_input: false,
            });
        }
        self.cx.run_until_parked();
    }

    /// When each song of the history was sung, in seconds since 1970.
    fn times(folder: &Folder) -> Vec<i64> {
        let database = rusqlite::Connection::open(folder.0.join("data/library.db")).unwrap();
        let mut rows = database.prepare("SELECT sung_at FROM history").unwrap();
        let rows = rows.query_map([], |row| row.get(0)).unwrap();
        rows.map(rusqlite::Result::unwrap).collect()
    }
}

fn song_of(seconds: u32) -> Party {
    let folder = Folder::new();
    folder.add_song("Long", "", seconds * 1000);
    folder.add_song("Other", "", 60_000);
    let mut party = Party::new(folder);
    party.sing("Long");
    party
}

#[test]
fn the_selected_song_becomes_a_favourite_and_none_again() {
    let mut party = Party::new(four_songs());
    assert_eq!(party.selected().as_deref(), Some("Moon"));
    party.press("down");
    let second = party.selected().unwrap();
    party.press(&command("d"));
    assert_eq!(
        party.listed(SongList::Favourites),
        std::slice::from_ref(&second)
    );
    // It is still the selected one.
    assert_eq!(party.selected(), Some(second));
    party.press(&command("d"));
    assert!(party.listed(SongList::Favourites).is_empty());
}

#[test]
fn a_held_key_changes_a_favourite_once() {
    let mut party = Party::new(two_songs());
    party.hold(&command("d"));
    assert_eq!(party.listed(SongList::Favourites), ["Moon"]);
    party.sing("Sun");
    party.hold(&command("d"));
    assert_eq!(party.listed(SongList::Favourites), ["Moon", "Sun"]);
}

#[test]
fn the_song_on_the_stage_becomes_a_favourite_and_the_stage_says_so() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press(&command("d"));
    assert_eq!(party.listed(SongList::Favourites), ["Moon"]);
    assert_eq!(party.value(), Some(words::favourite(true).thai));
    party.press(&command("d"));
    assert!(party.listed(SongList::Favourites).is_empty());
    assert_eq!(party.value(), Some(words::favourite(false).thai));
}

#[test]
fn a_song_that_waits_can_be_a_favourite() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain"]);
    party.press("tab down");
    party.press(&command("d"));
    assert_eq!(party.listed(SongList::Favourites), ["Rain"]);
}

#[test]
fn the_key_for_favourites_does_nothing_where_nobody_sees_the_song() {
    let mut party = Party::new(two_songs());
    party.press(&command("e"));
    party.press(&command("d"));
    party.press(&command("e"));
    party.press(&command(","));
    party.press(&command("d"));
    party.press("escape");
    // Under the countdown, and on the page of a song.
    party.set_time("2026-12-28T20:00:00+07:00[Asia/Bangkok]".parse().unwrap());
    party.press(&command("t"));
    assert!(party.is_held());
    party.press(&command("d"));
    party.press(&command("t"));
    party.sing("Moon");
    party.press(&command("i"));
    assert!(party.choices().is_some());
    party.press(&command("d"));
    party.press("escape");
    party.press(&command("right"));
    party.wait_until(Party::is_idle);
    party.press(&command("d"));
    assert!(!party.is_idle());
    assert!(party.listed(SongList::Favourites).is_empty());
}

#[test]
fn a_song_counts_when_more_than_half_of_it_was_heard() {
    let mut party = song_of(20);
    party.play(ms(9500));
    assert!(party.sung().is_empty());
    party.play(ms(1500));
    assert_eq!(party.sung(), ["Long"]);
    // The rest of it does not count again.
    party.wait_until(|party| {
        party.play(ms(500));
        party.song_on().is_none()
    });
    assert_eq!(party.sung(), ["Long"]);
    let folder = party.folder.0.clone();
    drop_party(party, |now| {
        assert_eq!(now.0, folder);
        assert_eq!(Party::times(&now).len(), 1);
    });
}

#[test]
fn a_jump_and_the_same_part_again_are_not_heard() {
    let mut party = song_of(40);
    // The first 12 seconds twice, and then a jump over 15.
    party.play(ms(12_000));
    party.press("left left left");
    party.play(ms(12_000));
    party.press("right right right");
    party.play(ms(5000));
    assert!(party.sung().is_empty());
    // Nothing is heard in a pause.
    party.press("space");
    party.play(ms(30_000));
    assert!(party.sung().is_empty());
    party.press("space");
    party.play(ms(5000));
    assert_eq!(party.sung(), ["Long"]);
}

#[test]
fn a_song_that_came_to_its_end_counts_and_one_that_was_left_does_not() {
    let mut party = song_of(20);
    party.press("right right right");
    party.wait_until(|party| {
        party.play(ms(500));
        party.song_on().is_none()
    });
    assert_eq!(party.sung(), ["Long"]);
    party.sing("Other");
    party.play(ms(5000));
    party.press(&command("right"));
    party.wait_until(|party| party.song_on().is_none());
    assert_eq!(party.sung(), ["Long"]);
}

#[test]
fn a_song_that_counts_is_kept_with_the_time_when_the_app_closes() {
    let room = Arc::new(Mutex::new(Room {
        time: Some("2026-12-28T20:00:00+07:00[Asia/Bangkok]".parse().unwrap()),
        ..Room::default()
    }));
    let folder = Folder::new();
    folder.add_song("Long", "", 20_000);
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room.clone());
    party.add_folder();
    party.sing("Long");
    party.play(ms(11_000));
    let now = room.lock().unwrap().time.clone().unwrap();
    let now = now.timestamp().as_second();
    assert_eq!(party.logged(), [Event::SpeakerOpened(Some(2048))]);
    drop_party(party, |folder| {
        let times = Party::times(&folder);
        assert!(
            matches!(times[..], [at] if (now - 2..=now).contains(&at)),
            "{times:?}"
        );
        let mut party = Party::start(folder, None, Arc::default());
        assert_eq!(party.shows("3"), ["Long"]);
    });
}

#[test]
fn the_picker_has_lists_and_searches_in_the_open_one() {
    let mut party = Party::new(two_songs());
    party.press(&command("d"));
    party.sing("Sun");
    party.wait_until(|party| {
        party.play(ms(500));
        party.song_on().is_none()
    });
    party.press("escape");
    assert_eq!(party.shows("2"), ["Moon"]);
    assert_eq!(party.shows("3"), ["Sun"]);
    assert_eq!(party.shows("4"), ["Sun"]);
    assert_eq!(party.shows("1"), ["Moon", "Sun"]);

    party.press(&command("2"));
    assert_eq!(party.picker(Picker::shown_list), SongList::Favourites);
    party.cx.simulate_input("sun");
    assert!(party.titles().is_empty());
    assert_eq!(party.empty_list_text(), Some(words::NOTHING_FOUND));
    // The text stays, and the song is in another list.
    assert_eq!(party.shows("1"), ["Sun"]);
    // From the queue or the skipped files, the key leads to the songs.
    party.press(&command("e"));
    assert!(party.picker(Picker::skipped_files).is_some());
    assert_eq!(party.shows("3"), ["Sun"]);
    assert!(party.picker(Picker::skipped_files).is_none());
}

/// What `MapVirtualKeyExW` gives for the keys 1 to 6 on the two Thai layouts. Linux has the ones that are no letters.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_lists_open_with_a_thai_layout() {
    let mut party = Party::new(two_songs());
    for keys in [["ๅ", "/", "-", "ภ", "ถ", "ุ"], ["=", "๒", "๓", "๔", "๕", "ู"]] {
        for (key, list) in keys.into_iter().zip(SongList::ALL) {
            party.press(&command(key));
            assert_eq!(party.picker(Picker::shown_list), list, "{key}");
        }
    }
}

#[test]
fn a_text_from_the_last_search_does_not_hide_the_list() {
    let mut party = Party::new(two_songs());
    party.press(&command("d"));
    party.sing("Sun");
    party.press("escape");
    assert_eq!(party.searched(), "Sun");
    assert_eq!(party.shows("2"), ["Moon"]);
    assert_eq!(party.searched(), "");
}

#[test]
fn a_list_that_is_empty_says_how_to_fill_it() {
    let mut party = Party::new(two_songs());
    for (key, text) in [
        ("2", words::NO_FAVOURITES),
        ("3", words::NOTHING_SUNG),
        ("4", words::NOTHING_SUNG),
        ("6", words::NONE_LONG_AGO),
    ] {
        assert!(party.shows(key).is_empty());
        assert_eq!(party.empty_list_text(), Some(text));
        // Enter does not sing the demo song.
        party.press("enter");
        assert_eq!(party.song_on(), None);
    }
}

#[test]
fn the_song_next_to_a_favourite_that_goes_is_selected() {
    let mut party = Party::new(two_songs());
    party.press(&command("d"));
    party.press("down");
    party.press(&command("d"));
    party.press(&command("2"));
    party.press("down");
    assert_eq!(party.selected().as_deref(), Some("Sun"));
    // It goes, and the one next to it takes its place.
    party.press(&command("d"));
    assert_eq!(party.titles(), ["Moon"]);
    assert_eq!(party.selected().as_deref(), Some("Moon"));
}

#[test]
fn a_song_that_counts_comes_into_the_open_list_and_the_selection_stays() {
    let folder = Folder::new();
    folder.add_song("First", "", 4000);
    folder.add_song("Second", "", 4000);
    let mut party = Party::new(folder);
    party.sing("First");
    party.play(ms(3000));
    party.sing("Second");
    party.press("escape");
    assert_eq!(party.shows("3"), ["First"]);
    party.play(ms(3000));
    assert_eq!(party.titles(), ["Second", "First"]);
    assert_eq!(party.selected().as_deref(), Some("First"));
}

#[test]
fn a_list_whose_songs_are_gone_does_not_say_that_it_is_new() {
    let mut party = song_of(4);
    party.press(&command("d"));
    party.play(ms(3000));
    let (window, songs) = (party.window.clone(), party.folder.songs());
    party.cx.read(|cx| {
        let host = window.read(cx).host.read(cx);
        host.library().unwrap().remove_folder(&songs);
    });
    party.wait_until(|party| party.listed(SongList::All).is_empty());
    party.press("escape");
    for key in ["2", "3", "4"] {
        assert!(party.shows(key).is_empty());
        assert_eq!(party.empty_list_text(), Some(words::SONGS_GONE));
    }
}

#[test]
fn the_history_can_be_cleared_with_the_mouse() {
    let mut party = song_of(4);
    party.play(ms(3000));
    party.select_setting(words::CLEAR_HISTORY.thai);
    party.press("up");
    let place = party
        .rows()
        .iter()
        .position(|row| row == words::CLEAR_HISTORY.thai);
    let row: &'static str = format!("setting {}", place.unwrap()).leak();
    party.cx.run_until_parked_with_frame();
    let row = party.cx.debug_bounds(row).unwrap().center();
    let double_click = |party: &mut Party| {
        party.cx.simulate_click(row, gpui::Modifiers::none());
        second_click(party, row);
        party.selected_setting()
    };
    let question = words::CLEAR_HISTORY_QUESTION.thai;
    assert_eq!(double_click(&mut party).as_deref(), Some(question));
    assert_eq!(party.sung(), ["Long"]);
    let nothing = words::NO_HISTORY.thai;
    assert_eq!(double_click(&mut party).as_deref(), Some(nothing));
    assert!(party.sung().is_empty());
}

#[test]
fn the_history_is_cleared_after_one_question_and_the_favourites_stay() {
    let mut party = Party::new(two_songs());
    let [clear, question, nothing] = [
        words::CLEAR_HISTORY,
        words::CLEAR_HISTORY_QUESTION,
        words::NO_HISTORY,
    ]
    .map(|text| text.thai);
    party.press(&command("d"));
    party.select_setting(nothing);
    party.press("enter");
    assert_eq!(party.selected_setting().as_deref(), Some(nothing));
    party.press("escape");
    party.sing("Sun");
    party.wait_until(|party| {
        party.play(ms(500));
        party.song_on().is_none()
    });

    party.select_setting(clear);
    // However long the key is held down, somebody has to press it again.
    party.hold("enter");
    assert_eq!(party.selected_setting().as_deref(), Some(question));
    party.press("down up");
    assert_eq!(party.selected_setting().as_deref(), Some(clear));
    party.press("enter escape");
    party.select_setting(clear);
    assert_eq!(party.sung(), ["Sun"]);
    party.press("enter enter");
    assert_eq!(party.selected_setting().as_deref(), Some(nothing));
    assert!(party.sung().is_empty());
    assert_eq!(party.listed(SongList::Favourites), ["Moon"]);
}

#[test]
fn a_favourite_has_a_star_and_the_open_list_a_bright_name() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.use_sound_font();
    // Without songs there is nothing to choose from.
    let keys: &'static str = format!("hint {}", words::LIST_KEYS).leak();
    picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds("list all").is_none());
    assert!(party.cx.debug_bounds(keys).is_none());
    party.add_folder();
    // An empty list says how to leave it.
    party.press(&command("2"));
    picture(&mut party, &mut screen);
    assert!(party.cx.debug_bounds(keys).is_some());
    party.press(&command("1"));
    party.press("down");
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let shown = picture(&mut party, &mut screen);
    let first = part(&mut party, "song 0");
    assert_eq!(shown.count(first, ACCENT), 0);
    let names = [
        "list all",
        "list favourites",
        "list lately",
        "list most",
        "list never",
        "list long ago",
    ];
    let last = part(&mut party, names[5]);
    assert!(last.right() < px(960.) && last.top() == part(&mut party, names[0]).top());
    let bright = |party: &mut Party, shown: &Picture| {
        names.map(|name| shown.count(part(party, name), TEXT) > 0)
    };
    let only = |name| names.map(|other| other == name);
    assert_eq!(bright(&mut party, &shown), only("list all"));

    party.press("up");
    party.press(&command("d"));
    party.press("down");
    let shown = picture(&mut party, &mut screen);
    let star = shown.places(first, ACCENT);
    let left = star.iter().flatten().min().unwrap();
    assert!(*left as f32 > 0.9 * f32::from(first.size.width) * shown.scale);
    // Its lower part is wider than its top.
    let rows: Vec<_> = star.iter().filter(|row| !row.is_empty()).collect();
    assert!(rows[0].len() < rows[rows.len() / 3].len());

    let name = part(&mut party, "list favourites").center();
    party.cx.simulate_click(name, gpui::Modifiers::default());
    let shown = picture(&mut party, &mut screen);
    assert_eq!(bright(&mut party, &shown), only("list favourites"));
    assert_eq!(party.titles(), ["Moon"]);
}

#[test]
fn the_songs_to_choose_from_are_in_two_lists() {
    let folder = Folder::new();
    folder.add_song("Long", "", 4000);
    folder.add_song("Other", "", 60_000);
    let room = Arc::new(Mutex::new(Room {
        time: Some("2026-12-01T20:00:00+07:00[Asia/Bangkok]".parse().unwrap()),
        ..Room::default()
    }));
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room);
    party.add_folder();
    party.sing("Long");
    party.play(ms(3000));
    party.press("escape");
    assert_eq!(party.shows("5"), ["Other"]);
    assert!(party.shows("6").is_empty());
    party.set_time("2026-12-31T19:00:00+07:00[Asia/Bangkok]".parse().unwrap());
    assert!(party.shows("6").is_empty());
    party.set_time("2026-12-31T21:00:00+07:00[Asia/Bangkok]".parse().unwrap());
    assert_eq!(party.shows("6"), ["Long"]);
    // Once all were sung, the first of the two says so.
    party.press(&command("1"));
    party.sing("Other");
    party.play(ms(31_000));
    party.press("escape");
    assert!(party.shows("5").is_empty());
    assert_eq!(party.empty_list_text(), Some(words::ALL_SUNG));
}

#[test]
fn without_any_songs_the_list_of_new_ones_says_how_to_add_some() {
    let mut party = Party::new(Folder::new());
    assert!(party.shows("5").is_empty());
    assert_eq!(party.empty_list_text(), Some(words::NO_SONGS));
}

/// The day of the user begins at their midnight, which is 17:00 in London here.
#[test]
fn the_order_changes_at_midnight() {
    let folder = Folder::new();
    let titles: Vec<_> = (10..40).map(|number| format!("Song {number}")).collect();
    titles
        .iter()
        .for_each(|title| folder.add_song(title, "", 4000));
    let room = Arc::new(Mutex::new(Room {
        time: Some("2026-12-28T00:01:00+07:00[Asia/Bangkok]".parse().unwrap()),
        ..Room::default()
    }));
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room);
    party.add_folder();
    let morning = party.shows("5");
    party.set_time("2026-12-28T23:59:00+07:00[Asia/Bangkok]".parse().unwrap());
    assert_eq!(party.shows("5"), morning);
    party.set_time("2026-12-29T00:00:00+07:00[Asia/Bangkok]".parse().unwrap());
    let next = party.shows("5");
    assert_ne!(next, morning);
    assert_eq!(party.shows("1"), titles);
}
