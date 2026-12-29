//! The lyrics on another display, while the first window keeps the picker.

use gpui::{AnyWindowHandle, DisplayId, PlatformDisplay};
use qaraoke_library::SongList;

use super::{
    new_year::{eve, room_at},
    *,
};
use crate::displays::About;

pub(super) const TV: u64 = 2;
const PROJECTOR: u64 = 3;

pub(super) fn about(display: &dyn PlatformDisplay) -> About {
    let name = match u64::from(display.id()) {
        TV => Some("TV"),
        PROJECTOR => Some("Projector"),
        _ => None,
    };
    About {
        key: display.uuid().unwrap().to_string(),
        name: name.map(str::to_owned),
    }
}

fn move_key() -> String {
    command("shift-f")
}

impl Party {
    pub(super) fn connect(&mut self, display: u64) {
        let display = DisplayId::new(display);
        self.cx.platform().simulate_display_added(display, None);
        self.cx.run_until_parked();
    }

    pub(super) fn disconnect(&mut self, display: u64) {
        let display = DisplayId::new(display);
        self.cx.platform().simulate_display_removed(display);
        self.cx.run_until_parked();
    }

    /// With the lyrics on the television.
    pub(super) fn with_tv(folder: Folder) -> Self {
        let mut party = Self::new(folder);
        party.move_to_tv();
        party
    }

    pub(super) fn move_to_tv(&mut self) {
        self.connect(TV);
        self.press(&move_key());
        assert_eq!(self.lyrics_on(), Some(TV));
    }

    /// The window of the lyrics, if they have their own.
    pub(super) fn second(&mut self) -> Option<AnyWindowHandle> {
        let first = self.first();
        let windows = self.cx.windows();
        assert!(windows.len() <= 2);
        windows.into_iter().find(|window| *window != first)
    }

    fn first(&mut self) -> AnyWindowHandle {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).first_window)
    }

    fn lyrics_on(&mut self) -> Option<u64> {
        let second = self.second()?;
        let display = |window: &mut Window, cx: &mut App| window.display(cx).unwrap().id().into();
        let display = self.cx.update(|_, cx| {
            second
                .update(cx, |_, window, cx| display(window, cx))
                .unwrap()
        });
        Some(display)
    }

    /// Gives the keys to the stage, or to the break.
    pub(super) fn go_to_stage(&mut self) {
        for _ in 0..3 {
            if self.keys() == Keys::Picker {
                self.press("escape");
            }
        }
        assert!(matches!(self.keys(), Keys::Stage | Keys::Break));
    }

    /// Presses a key in the window of the lyrics.
    pub(super) fn press_there(&mut self, keys: &str) {
        let second = self.second().unwrap();
        let mut there = VisualTestContext::from_window(second, &self.cx);
        there.simulate_keystrokes(keys);
    }

    /// Whether something with this name is drawn in the first window, and in the other one.
    pub(super) fn sees(&mut self, name: &'static str) -> [bool; 2] {
        self.cx.run_until_parked_with_frame();
        let second = self.second().unwrap();
        let mut there = VisualTestContext::from_window(second, &self.cx);
        [
            self.cx.debug_bounds(name).is_some(),
            there.debug_bounds(name).is_some(),
        ]
    }

    pub(super) fn keys(&mut self) -> Keys {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).keys())
    }

    fn display_row(&mut self) -> [String; 2] {
        if self.settings().is_none() {
            self.press(&command(","));
        }
        let page = self.settings().unwrap();
        self.cx.read(|cx| {
            let page = page.read(cx);
            let ends = page.ends_of_rows(cx);
            let place = ends.iter().position(|end| end[0] == words::LYRICS_ON.thai);
            let place = place.unwrap();
            [page.rows(cx)[place].clone(), ends[place][1].to_owned()]
        })
    }
}

#[test]
fn one_display_has_no_choice_and_says_why() {
    let mut party = Party::new(two_songs());
    party.press(&move_key());
    assert_eq!(party.second(), None);
    let row = [words::ONLY_DISPLAY.thai, ""];
    assert_eq!(party.display_row(), row);
    party.select_setting(row[0]);
    party.press("right left enter");
    assert_eq!(party.second(), None);
    assert_eq!(party.display_row(), row);
}

#[test]
fn the_settings_move_the_lyrics_to_another_display_and_back() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.connect(TV);
    party.connect(PROJECTOR);
    let row = |text: &str| [text.to_owned(), words::ARROW_KEYS.to_owned()];
    assert_eq!(party.display_row(), row("จอเดียวกัน"));
    party.select_setting("จอเดียวกัน");
    for (key, name, display) in [
        ("right", "TV", Some(TV)),
        ("right", "Projector", Some(PROJECTOR)),
        ("right", "จอเดียวกัน", None),
        ("left", "Projector", Some(PROJECTOR)),
        ("left", "TV", Some(TV)),
        ("left", "จอเดียวกัน", None),
    ] {
        party.press(key);
        assert_eq!(party.display_row(), row(name));
        assert_eq!(party.lyrics_on(), display, "{name}");
    }
    party.play(ms(500));
    assert_eq!(party.position(), ms(510));
}

#[test]
fn the_window_of_the_lyrics_fills_its_display() {
    let mut party = Party::new(two_songs());
    party.cx.update(|window, _| window.activate_window());
    party.connect(TV);
    party.press(&move_key());
    let second = party.second().unwrap();
    let (viewport, first_is_active) = party.cx.update(|window, cx| {
        let viewport = second.update(cx, |_, window, _| window.viewport_size());
        (viewport.unwrap(), window.is_window_active())
    });
    assert_eq!(viewport, size(px(1920.), px(1080.)));
    // Somebody who moves the lyrics goes on in the picker.
    assert!(first_is_active);
}

#[test]
fn a_song_goes_on_when_its_display_goes_and_comes_back() {
    let mut party = Party::with_tv(two_songs());
    party.sing("Moon");
    party.play(ms(500));
    let position = party.position();
    let opened = party.room.lock().unwrap().opened;
    assert_eq!(party.sees("search"), [true, false]);

    party.disconnect(TV);
    assert_eq!(party.second(), None);
    assert_eq!(party.keys(), Keys::Stage);
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("search").is_none());
    party.play(ms(500));
    assert_eq!(party.position(), position + ms(500));

    party.connect(TV);
    assert_eq!(party.lyrics_on(), Some(TV));
    assert_eq!(party.sees("search"), [true, false]);
    party.play(ms(500));
    assert_eq!(party.position(), position + ms(1000));
    assert_eq!(party.room.lock().unwrap().opened, opened);
}

#[test]
fn each_display_keeps_its_choice() {
    let party = Party::with_tv(two_songs());
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        assert_eq!(party.second(), None);
        party.connect(PROJECTOR);
        assert_eq!(party.second(), None);
        party.connect(TV);
        assert_eq!(party.lyrics_on(), Some(TV));
        // Another choice while both are there is one about both.
        party.press(&move_key());
        assert_eq!(party.second(), None);
        party.press(&move_key());
        assert_eq!(party.lyrics_on(), Some(PROJECTOR));
        party.disconnect(PROJECTOR);
        assert_eq!(party.second(), None);
        // There is nothing that could come back into the first window.
        assert!(!party.is_on_stage());
    });
}

#[test]
fn the_lyrics_never_cover_the_picker() {
    let mut party = Party::with_tv(two_songs());
    let bounds = Bounds::new(gpui::point(px(0.), px(0.)), size(px(1280.), px(800.)));
    let move_first = |party: &mut Party, to| {
        party
            .cx
            .update(|window, _| window.set_bounds(bounds, Some(DisplayId::new(to))));
        party.cx.run_until_parked();
    };
    move_first(&mut party, TV);
    assert_eq!(party.second(), None);
    move_first(&mut party, 1);
    assert_eq!(party.lyrics_on(), Some(TV));
}

/// What a key can change.
fn state(party: &mut Party) -> impl PartialEq + std::fmt::Debug + use<> {
    let window = party.window.clone();
    let player = party.player();
    let (is_playing, pages, is_full_screen) = party.cx.update(|window_of_test, cx| {
        let song = player.read(cx).song();
        let is_playing = song.map(|song| song.is_playing);
        let window = window.read(cx);
        let pages = (window.settings.is_some(), window.report.is_some());
        (is_playing, pages, window_of_test.is_fullscreen())
    });
    // Each party has a folder of its own, whose path is in the settings.
    let own = party.folder.0.display().to_string();
    let setting = party.selected_setting().map(|row| row.replace(&own, ""));
    (
        (party.keys(), party.song_on(), party.song_settings()),
        (party.position(), party.searched(), party.queue()),
        (party.selected(), is_playing, pages, is_full_screen),
        (party.is_held(), party.value(), setting),
        (
            party.listed(SongList::Favourites),
            party.picker(Picker::shown_list),
        ),
    )
}

#[test]
fn a_key_does_the_same_in_both_windows() {
    let stage = |party: &mut Party| {
        party.sing("Moon");
        party.go_to_stage();
    };
    let picker = |party: &mut Party| party.sing("Moon");
    let song = |party: &mut Party| {
        party.sing("Moon");
        party.go_to_stage();
        party.press(&command("i"));
    };
    let settings = |party: &mut Party| party.press(&command(","));
    let history = |party: &mut Party| {
        party.end_song_before(&[]);
        party.select_setting(words::CLEAR_HISTORY.thai);
    };
    let break_ = |party: &mut Party| {
        party.end_song_before(&["Star", "Rain"]);
        party.go_to_stage();
    };
    type Go = fn(&mut Party);
    let screens: [(Go, &[&str]); 6] = [
        (
            stage,
            &[
                "escape",
                "space",
                "up",
                "down",
                "left",
                "right",
                "shift-left",
                "tab",
                "x",
                "secondary-i",
                "secondary-,",
                "secondary-r",
                "secondary-t",
                "secondary-d",
                "secondary-1",
                "secondary-2",
                "secondary-3",
                "secondary-4",
                FULL_SCREEN,
            ],
        ),
        (
            picker,
            &[
                "escape",
                "down",
                "enter",
                "tab",
                "x",
                "secondary-enter",
                "secondary-,",
                "secondary-r",
                "secondary-d",
                "secondary-2 secondary-1",
                "secondary-2",
                "secondary-3",
                "secondary-4",
            ],
        ),
        (song, &["escape", "space", "tab", "down"]),
        (
            settings,
            &["escape", "down", "x", "secondary-d", "secondary-r"],
        ),
        (history, &["enter", "enter enter", "space", "enter down up"]),
        (break_, &["escape", "space", "enter", "x", "secondary-d"]),
    ];
    for (go, keys) in screens {
        for key in keys {
            let key = key.replace("secondary-", &command(""));
            let [here, there] = [Party::press, Party::press_there].map(|press| {
                let mut party = Party::with_tv(four_songs());
                go(&mut party);
                let before = format!("{:?}", state(&mut party));
                press(&mut party, &key);
                (before, format!("{:?}", state(&mut party)))
            });
            assert_eq!(here, there, "{key}");
        }
    }
}

#[test]
fn a_favourite_from_either_window_is_told_on_the_television() {
    for press in [Party::press, Party::press_there] {
        let mut party = Party::with_tv(two_songs());
        party.sing("Moon");
        party.go_to_stage();
        assert_eq!(party.sees("value"), [false, false]);
        press(&mut party, &command("d"));
        assert_eq!(party.listed(SongList::Favourites), ["Moon"]);
        assert_eq!(party.value(), Some(words::favourite(true).thai));
        assert_eq!(party.sees("value"), [false, true]);
    }
}

#[test]
fn the_window_of_the_lyrics_opens_the_lists_and_clears_the_history() {
    let mut party = Party::with_tv(four_songs());
    party.end_song_before(&[]);
    party.press_there(&command("3"));
    assert_eq!(party.titles(), ["Sun"]);
    party.select_setting(words::CLEAR_HISTORY.thai);
    party.press_there("enter");
    let question = words::CLEAR_HISTORY_QUESTION.thai;
    assert_eq!(party.selected_setting().as_deref(), Some(question));
    party.press_there("enter");
    assert!(party.listed(SongList::Lately).is_empty());
}

#[test]
fn letters_go_into_the_search_from_the_window_of_the_lyrics() {
    let mut party = Party::with_tv(two_songs());
    party.sing("Moon");
    party.go_to_stage();
    let second = party.second().unwrap();
    let mut there = VisualTestContext::from_window(second, &party.cx);
    there.simulate_input("ซัน");
    assert_eq!(party.searched(), "ซัน");
    assert_eq!(party.keys(), Keys::Picker);
}

#[test]
fn a_name_can_be_typed_in_the_window_of_the_lyrics() {
    let mut party = Party::with_tv(two_songs());
    party.sing("Moon");
    party.add_to_queue(&["Sun"]);
    party.press("escape tab");
    party.press_there(&command("n"));
    let second = party.second().unwrap();
    let mut there = VisualTestContext::from_window(second, &party.cx);
    there.simulate_input("Malee");
    party.press_there("enter");
    let window = party.window.clone();
    let singer = party.cx.read(|cx| {
        let host = window.read(cx).host.read(cx);
        host.waiting()[0].singer.clone()
    });
    assert_eq!(singer.as_deref(), Some("Malee"));
    // The next letters are for the search again.
    let mut there = VisualTestContext::from_window(second, &party.cx);
    there.simulate_input("mo");
    assert_eq!(party.searched(), "mo");
}

#[test]
fn the_same_key_brings_the_lyrics_back_from_every_screen() {
    let mut party = Party::with_tv(two_songs());
    party.hold_down(&move_key());
    assert_eq!(party.second(), None);
    party.press(&command(","));
    party.press(&move_key());
    assert_eq!(party.lyrics_on(), Some(TV));
    // The window that has the key is the one that closes.
    party.press_there(&move_key());
    assert_eq!(party.second(), None);
    // Without Shift it is another key.
    party.press(&command("f"));
    assert_eq!(party.second(), None);
}

#[test]
fn the_picker_says_which_keys_work_now() {
    let mut party = Party::with_tv(four_songs());
    let of_picker = party.foot().hints;
    party.end_song_before(&["Star"]);
    party.go_to_stage();
    let hints = [words::START_NOW, words::WAIT, words::TO_SONGS];
    assert_eq!(party.foot().hints, hints);
    party.press("space");
    assert_eq!(party.foot().hints[1], words::COUNT_ON);
    party.press("enter");
    party.wait_for("Star");
    assert_eq!(party.keys(), Keys::Stage);
    assert_eq!(party.foot().hints[0], words::PAUSE);
    // A click is for what is under it.
    party.cx.run_until_parked_with_frame();
    let row = party.cx.debug_bounds("song 0").unwrap();
    party.cx.simulate_click(row.center(), Default::default());
    assert_eq!(party.keys(), Keys::Picker);
    assert_ne!(party.foot().hints[0], words::PAUSE);
    assert_eq!(of_picker, [words::SING_NOW]);
}

#[test]
fn the_break_counts_the_same_seconds_on_both() {
    let mut party = Party::with_tv(four_songs());
    party.end_song_before(&["Star"]);
    assert_eq!(party.sees("seconds left"), [false, true]);
    assert_eq!(party.sees("song on"), [true, false]);
    for _ in 0..3 {
        party.cx.advance_clock(ms(1000));
        party.cx.run_until_parked();
        let window = party.window.clone();
        let left = party.cx.read(|cx| {
            let between_songs = window.read(cx).between_songs.clone().unwrap();
            between_songs.read(cx).seconds_left()
        });
        let (title, text) = party.bar().unwrap();
        assert_eq!(title, "Star");
        assert_eq!(text, words::starts_in(left).thai);
    }
}

#[test]
fn the_clock_is_on_both_and_any_key_leaves_only_the_first() {
    let mut party = Party::with_tv(two_songs());
    // There is nothing else to show there.
    assert_eq!(party.sees("idle"), [false, true]);
    party.leave_alone(IDLE_AFTER);
    assert_eq!(party.sees("idle"), [true, true]);
    let window = party.window.clone();
    let clocks = party.cx.read(|cx| {
        let window = window.read(cx);
        [window.idle.clone(), window.invitation.clone()].map(|it| it.map(|it| it.entity_id()))
    });
    assert_eq!(clocks[0], clocks[1]);
    party.press_there("down");
    assert_eq!(party.sees("idle"), [false, true]);
    party.sing("Moon");
    assert_eq!(party.sees("idle"), [false, false]);
}

#[test]
fn the_numbers_and_the_greeting_are_the_same_on_both() {
    let folder = two_songs();
    let sound_font = folder.sound_font();
    let mut screen = OffScreenApp::new();
    let mut party = Party::open_in(&screen, folder, Some(sound_font), room_at(eve("23:54:00")));
    party.wait_until(Party::has_library);
    party.add_folder();
    party.connect(TV);
    party.press(&move_key());
    party.sing("Moon");
    party.cx.simulate_resize(size(px(1920.), px(1080.)));
    let (first, second) = (party.first(), party.second().unwrap());
    let pixels = |party: &mut Party, screen: &mut OffScreenApp| {
        party.cx.run_until_parked_with_frame();
        [first, second].map(|window| {
            let image = screen.capture_screenshot(window).unwrap();
            image.pixels().to_vec()
        })
    };
    let [here, there] = pixels(&mut party, &mut screen);
    assert!(here != there, "the picker and the stage");
    for time in ["23:59:55", "23:59:59"] {
        party.set_time(eve(time));
        let [here, there] = pixels(&mut party, &mut screen);
        assert!(here == there, "{time}");
    }
    party.set_time("2027-01-01T00:00:05[Asia/Bangkok]".parse().unwrap());
    let [here, there] = pixels(&mut party, &mut screen);
    assert!(here == there, "the greeting");
}

#[test]
fn the_lyrics_get_every_frame_without_having_the_keys() {
    let mut party = Party::with_tv(two_songs());
    party.sing("Moon");
    let second = party.second().unwrap();
    // GPUI gives a window without the keys half of them by itself.
    let served = Rc::new(std::cell::Cell::new(0));
    for _ in 0..60 {
        party.cx.advance_clock(ms(16));
        let count = served.clone();
        party.cx.update(|_, cx| {
            let ask = |window: &mut Window| {
                window.on_next_frame(move |_, _| count.set(count.get() + 1));
            };
            second.update(cx, |_, window, _| ask(window)).unwrap();
        });
        let before = served.get();
        party.cx.run_until_parked_with_frame();
        assert_eq!(served.get(), before + 1);
    }
}

#[test]
fn the_next_key_after_a_song_was_chosen_is_for_the_next_song() {
    let mut party = Party::with_tv(four_songs());
    party.sing("Moon");
    assert_eq!(party.keys(), Keys::Picker);
    let key = party.song_settings();
    party.press("escape");
    let selected = party.selected();
    party.press("down");
    assert_ne!(party.selected(), selected);
    assert_eq!(party.song_settings(), key);
}

#[test]
fn both_windows_close_together() {
    type Close = fn(&mut Party);
    let ways: [Close; 2] = [
        |party| party.cx.update(|window, _| window.remove_window()),
        // Windows closes the window that has the keys with Alt + F4.
        |party| {
            let second = party.second().unwrap();
            VisualTestContext::from_window(second, &party.cx).simulate_close();
        },
    ];
    for close in ways {
        let mut party = Party::with_tv(two_songs());
        party.sing("Moon");
        close(&mut party);
        let Party {
            cx,
            window,
            folder: _folder,
            ..
        } = party;
        // Only the test still has the view.
        TestAppContext::update(&cx, |_| drop(window));
        cx.run_until_parked();
        assert!(cx.windows().is_empty());
    }
}

#[test]
fn a_window_that_still_opens_does_not_stay_behind() {
    let mut party = Party::with_tv(two_songs());
    party.disconnect(TV);
    let tv = DisplayId::new(TV);
    // It goes before the window is there.
    party.cx.platform().simulate_display_added(tv, None);
    party.cx.platform().simulate_display_removed(tv);
    party.cx.run_until_parked();
    assert_eq!(party.second(), None);
    assert_eq!(party.cx.windows().len(), 1);
}
