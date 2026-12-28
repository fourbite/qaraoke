//! The page about the night: what it says, when it is there, and the picture of it.

use gpui::{DevicePixels, TestBackgroundExecutorExt};
use qaraoke_library::SongList;

use super::{
    displays::TV,
    new_year::{eve, room_at},
    *,
};

impl Party {
    pub(super) fn sing_through(&mut self, title: &str) {
        self.sing(title);
        self.wait_until(|party| {
            party.play(ms(500));
            party.song_on().is_none()
        });
    }

    /// The songs from now on are for this singer. It takes a song in the queue to say so.
    fn hand_over_to(&mut self, name: &str) {
        self.sing("Rest");
        self.add_to_queue(&["Rest"]);
        self.press("escape tab");
        self.press(&command("n"));
        self.cx.simulate_input(name);
        self.press("enter");
        self.press(&command("backspace"));
        self.press("escape");
        assert!(self.queue().is_empty());
    }

    pub(super) fn summary(&mut self) -> Option<Vec<String>> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let summary = window.read(cx).summary.as_ref()?;
            Some(summary.read(cx).texts(cx))
        })
    }

    /// Opens the page, reads it and closes it.
    fn look_back(&mut self) -> Vec<String> {
        self.press(&key_for_it());
        let texts = self.summary().expect("the page is open");
        self.press("escape");
        assert_eq!(self.summary(), None);
        texts
    }

    pub(super) fn was_saved(&mut self) -> Option<bool> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let summary = window.read(cx).summary.as_ref().unwrap();
            summary.read(cx).was_saved()
        })
    }

    /// Answers the question for the place of the picture.
    pub(super) fn put_picture(&mut self, file: Option<PathBuf>) {
        let platform = self.cx.platform();
        assert!(platform.did_prompt_for_new_path());
        platform.simulate_new_path_selection(|_| file);
    }

    fn clear_history(&mut self) {
        self.select_setting(words::CLEAR_HISTORY.thai);
        self.press("enter enter escape");
    }
}

pub(super) fn key_for_it() -> String {
    command("shift-s")
}

/// Moon and Sun are short, and Rest is too long to be sung in a test.
pub(super) fn short_songs() -> Folder {
    let folder = Folder::new();
    folder.add_song("Moon", "Somchai", 3000);
    folder.add_song("Sun", "", 2000);
    folder.add_song("Rest", "", 3_600_000);
    folder
}

fn party_at(folder: Folder, room: Arc<Mutex<Room>>) -> Party {
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room);
    party.add_folder();
    party
}

#[test]
fn the_page_says_what_was_sung_and_who_sang_most() {
    let mut party = party_at(short_songs(), room_at(eve("22:00:00")));
    party.press(&key_for_it());
    assert_eq!(party.summary(), Some(Vec::new()), "nothing was sung yet");
    party.press("enter escape");
    assert!(!party.cx.platform().did_prompt_for_new_path());

    party.sing_through("Sun");
    let title = [words::SUMMARY.thai, "31 ธันวาคม 2569"];
    let texts = party.look_back();
    // Nobody said who sings, and no song came twice.
    assert_eq!(texts, [title[0], title[1], "1 เพลง", "1 นาที"]);

    party.hand_over_to("พี่เอ");
    party.sing_through("Moon");
    party.sing_through("Moon");
    party.hand_over_to("Malee");
    party.sing_through("Sun");
    party.sing_through("Moon");
    party.sing_through("Moon");
    let texts = party.look_back();
    assert_eq!(texts[2], "6 เพลง");
    assert_eq!(texts[4], "ร้องเยอะที่สุด Malee 3 เพลง");
    assert_eq!(texts[5], "เพลงที่ร้องบ่อยที่สุด Moon 4 ครั้ง");
    assert_eq!(texts[6..], ["Somchai"]);
    party.cx.update(|_, cx| Language::English.show(cx));
    assert_eq!(party.look_back()[1], "31 December 2026");
}

#[test]
fn a_night_goes_over_midnight_and_ends_after_six_hours() {
    let mut party = party_at(short_songs(), room_at(eve("23:30:00")));
    party.sing_through("Moon");
    party.set_time("2027-01-01T05:29:00[Asia/Bangkok]".parse().unwrap());
    party.sing_through("Sun");
    let texts = party.look_back();
    assert_eq!(texts[1..3], ["31 ธันวาคม 2569", "2 เพลง"]);
    // It is still there the morning after, until somebody sings again.
    party.set_time("2027-01-01T11:31:00[Asia/Bangkok]".parse().unwrap());
    assert_eq!(party.look_back(), texts);
    party.sing_through("Sun");
    assert_eq!(party.look_back()[1..3], ["1 มกราคม 2570", "1 เพลง"]);
}

/// The seconds of each entry of the history.
fn seconds(folder: &Folder) -> Vec<u32> {
    let database = rusqlite::Connection::open(folder.0.join("data/library.db")).unwrap();
    let mut rows = database.prepare("SELECT seconds FROM history").unwrap();
    let rows = rows.query_map([], |row| row.get(0)).unwrap();
    rows.map(rusqlite::Result::unwrap).collect()
}

#[test]
fn all_of_a_song_that_was_heard_counts_however_it_ends() {
    fn quit(cx: &mut VisualTestContext) {
        cx.quit();
    }
    fn close(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.remove_window());
    }
    for end in [quit, close] {
        let folder = Folder::new();
        folder.add_song("Long", "", 20_000);
        folder.add_song("Other", "", 20_000);
        let mut party = Party::new(folder);
        party.sing_through("Long");
        // Another song takes its place, and somebody goes on to nothing.
        party.sing("Long");
        party.play(ms(15_000));
        party.sing("Other");
        party.play(ms(12_000));
        party.press(&command("right"));
        party.wait_until(|party| party.song_on().is_none());
        // Less than half of it is not in the history.
        party.sing("Other");
        party.play(ms(5000));
        // The app ends in the middle of the last one.
        party.sing("Long");
        party.play(ms(17_000));
        let Party {
            mut cx,
            window,
            folder,
            ..
        } = party;
        end(&mut cx);
        TestAppContext::update(&cx, |_| drop(window));
        cx.run_until_parked();
        drop(cx);
        let heard = seconds(&folder);
        let expected = [20, 15, 12, 17];
        let is_close = |(heard, expected): (&u32, u32)| heard.abs_diff(expected) <= 1;
        assert_eq!(heard.len(), expected.len(), "{heard:?}");
        assert!(heard.iter().zip(expected).all(is_close), "{heard:?}");
    }
}

#[test]
fn the_page_opens_everywhere_but_on_the_stage() {
    let mut party = Party::new(four_songs());
    let opens = |party: &mut Party| {
        party.press(&key_for_it());
        let is_open = party.summary().is_some();
        party.press("escape");
        assert_eq!(party.summary(), None);
        is_open
    };
    assert!(opens(&mut party));
    party.press(&command("e"));
    assert!(opens(&mut party));
    assert!(party.picker(Picker::skipped_files).is_some());
    party.press(&command("e"));
    // The settings close for it.
    party.press(&command(","));
    assert!(opens(&mut party));
    assert!(party.settings().is_none());
    // So does the report, which can also be on top of it.
    party.press(&command("r"));
    party.press(&key_for_it());
    assert_eq!(party.keys(), Keys::Summary);
    party.press(&command("r"));
    assert_eq!(party.keys(), Keys::Report);
    party.press("escape");
    assert_eq!(party.keys(), Keys::Summary);
    party.press("escape");

    party.sing("Moon");
    party.press(&key_for_it());
    assert_eq!(party.summary(), None);
    assert!(party.is_on_stage());
    party.press(&command("i"));
    assert!(opens(&mut party));
    assert!(
        party.choices().is_some(),
        "the page of the song is there again"
    );
    party.press("escape escape");
    assert!(opens(&mut party));

    // The same key closes it, and it opens once however long it is held down.
    party.press(&key_for_it());
    party.press(&key_for_it());
    assert_eq!(party.summary(), None);
    party.hold(&key_for_it());
    assert!(party.summary().is_some());
    party.press("escape");
    // Under the countdown nobody sees it.
    party.press(&command("t"));
    party.set_time(eve("20:00:00"));
    party.press(&command("t"));
    assert!(party.is_held());
    party.press(&key_for_it());
    assert_eq!(party.summary(), None);
}

#[test]
fn keys_on_the_page_change_nothing_behind_it() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain"]);
    party.press("escape tab");
    party.press(&key_for_it());
    party.press("space tab up down left right");
    party.press(&command("backspace"));
    party.press(&command("d"));
    assert!(party.summary().is_some());
    assert_eq!(party.queue(), ["Star", "Rain"]);
    assert_eq!(party.searched(), "");
    assert!(party.listed(SongList::Favourites).is_empty());
    // A letter looks for a song.
    party.cx.simulate_input("s");
    assert_eq!((party.summary(), party.searched().as_str()), (None, "s"));
    // The settings are on top of the page.
    party.press(&key_for_it());
    party.press(&command(","));
    assert!(party.settings().is_some());
    party.press("escape");
    assert!(party.settings().is_none() && party.summary().is_some());
}

#[test]
fn the_page_goes_when_a_song_starts_whose_words_it_would_cover() {
    let mut party = Party::new(four_songs());
    party.end_song_before(&["Star", "Rain"]);
    party.press(&key_for_it());
    assert!(party.summary().is_some());
    // The break counts on behind it.
    party.wait_for("Star");
    assert_eq!(party.summary(), None);
    assert!(party.is_on_stage());
    // Behind the picker the song starts without its words.
    party.press("escape");
    assert!(!party.is_on_stage());
    party.press(&key_for_it());
    party.open_next();
    party.wait_for("Rain");
    assert!(party.summary().is_some());
}

#[test]
fn the_clock_does_not_cover_the_page() {
    let mut party = Party::new(two_songs());
    party.press(&key_for_it());
    party.leave_alone(ms(200_000));
    assert!(!party.is_idle() && party.summary().is_some());
    party.press("escape");
    party.leave_alone(ms(60_000));
    assert!(party.is_idle());
}

#[test]
fn the_idle_screen_names_the_key_after_three_songs() {
    let mut party = Party::new(short_songs());
    let names_it = |party: &mut Party| {
        party.press("escape escape escape");
        party.leave_alone(ms(60_000));
        assert!(party.is_idle());
        party.cx.run_until_parked_with_frame();
        party.cx.debug_bounds("look back").is_some()
    };
    party.sing_through("Sun");
    party.sing_through("Moon");
    assert!(!names_it(&mut party));
    let before = party.cx.debug_bounds("idle").unwrap().size;
    party.sing_through("Sun");
    assert!(names_it(&mut party));
    // The clock has the same place with it and without it.
    assert_eq!(party.cx.debug_bounds("idle").unwrap().size, before);
    party.press(&key_for_it());
    assert!(!party.is_idle());
    assert_eq!(party.summary().unwrap()[2], "3 เพลง");
    party.press("escape");
    party.clear_history();
    assert!(!names_it(&mut party));
}

#[test]
fn the_page_is_empty_after_the_history_was_cleared() {
    let mut party = Party::new(short_songs());
    party.sing_through("Sun");
    party.press(&key_for_it());
    assert_eq!(party.summary().unwrap().len(), 4);
    party.clear_history();
    assert_eq!(party.summary(), Some(Vec::new()));
    party.press("enter");
    assert!(!party.cx.platform().did_prompt_for_new_path());
}

#[test]
fn the_picture_is_what_the_page_shows() {
    let (mut party, mut screen) = drawn_party(short_songs());
    party.use_sound_font();
    party.add_folder();
    party.hand_over_to("พี่เอ");
    party.sing_through("Moon");
    party.sing_through("Moon");
    party.press(&key_for_it());
    let file = party.folder.0.join("night.png");
    party.press("enter enter");
    party.put_picture(Some(file.clone()));
    assert!(!party.cx.platform().did_prompt_for_new_path(), "asked once");
    party.wait_until(|party| party.was_saved().is_some());
    assert_eq!(party.was_saved(), Some(true));
    let saved = image::open(&file).unwrap().into_rgba8();
    assert_eq!(saved.dimensions(), (1920, 1080));

    // As large as in the file, it is drawn from the same pixels.
    party.cx.simulate_resize(size(px(960.), px(700.)));
    let shown = picture(&mut party, &mut screen);
    let page = party.cx.debug_bounds("summary").unwrap();
    let is_same_size = shown.image.size().width == DevicePixels(1920);
    assert!(is_same_size, "the test needs a window of this size");
    let top = (f32::from(page.center().y) * shown.scale) as usize - 540;
    let difference = |top: usize| {
        let shown = shown.image.pixels().iter().skip(top * 1920);
        let far = shown.zip(saved.pixels()).map(|(shown, saved)| {
            let [red, green, blue, _] = saved.0;
            let channels = shown.iter().zip([blue, green, red]);
            channels.map(|(a, b)| a.abs_diff(b)).max().unwrap()
        });
        far.max().unwrap()
    };
    // Half a pixel goes up or down.
    let differences = [top - 1, top, top + 1].map(difference);
    let least = differences.iter().min().unwrap();
    assert!(*least <= 2, "{differences:?}");
    // Only the pixels are in the file, and nothing else is left in the folder.
    let bytes = fs::read(&file).unwrap();
    for text in ["tEXt", "iTXt", "zTXt", "eXIf", "tIME"] {
        assert!(
            !bytes.windows(4).any(|part| part == text.as_bytes()),
            "{text}"
        );
    }
    assert!(!party.folder.0.join("night.png.qaraoke").exists());
}

#[test]
fn a_picture_that_is_not_saved_leaves_what_is_there() {
    let mut party = Party::new(short_songs());
    party.sing_through("Sun");
    party.press(&key_for_it());
    // Somebody thinks better of it.
    party.press("enter");
    party.put_picture(None);
    party.cx.run_until_parked();
    assert_eq!(party.was_saved(), None);

    party.press("enter");
    let nowhere = party.folder.0.join("nowhere");
    party.put_picture(Some(nowhere.join("night.png")));
    party.wait_until(|party| party.was_saved().is_some());
    assert_eq!(party.was_saved(), Some(false));
    assert!(!nowhere.exists());
    // Nothing of it is in the log.
    assert_eq!(party.logged(), [Event::SpeakerOpened]);

    // A folder cannot be replaced by a file.
    let folder = party.folder.0.join("folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("file"), "mine").unwrap();
    party.press("enter");
    assert_eq!(party.was_saved(), None);
    fs::write(folder.with_extension("png"), "mine too").unwrap();
    party.put_picture(Some(folder.clone()));
    party.wait_until(|party| party.was_saved().is_some());
    assert_eq!(party.was_saved(), Some(false));
    assert_eq!(fs::read(folder.join("file")).unwrap(), b"mine");
    assert_eq!(fs::read(folder.with_extension("png")).unwrap(), b"mine too");
    assert!(!party.folder.0.join("folder.qaraoke").exists());
}

#[test]
fn a_picture_without_an_ending_gets_one_and_is_saved_when_the_page_is_closed() {
    let mut party = Party::new(short_songs());
    party.sing_through("Sun");
    party.press(&key_for_it());
    party.press("enter");
    party.press("escape");
    let file = party.folder.0.join("night");
    party.put_picture(Some(file.clone()));
    party.wait_until(|_| file.with_extension("png").exists());
    assert!(!file.exists());
}

#[test]
fn a_picture_is_saved_before_the_app_ends() {
    for closes_window in [false, true] {
        let mut party = Party::new(short_songs());
        party.sing_through("Sun");
        party.press(&key_for_it());
        party.press("enter");
        party.cx.run_until_parked();
        let file = party.folder.0.join("night.png");
        party.put_picture(Some(file.clone()));
        // The place arrives, and the drawing is still to do.
        assert!(party.cx.executor().tick());
        assert!(!file.exists());
        // Otherwise the test gives up waiting after a random number of steps.
        party.cx.executor().set_block_on_ticks(1000..=1000);

        let Party {
            mut cx,
            window,
            folder,
            ..
        } = party;
        if closes_window {
            cx.update(|window, _| window.remove_window());
        }
        TestAppContext::update(&cx, |cx| {
            drop(window);
            cx.shutdown();
        });
        // Nothing runs after this in the real app.
        let saved = image::open(&file).expect("the picture is whole");
        assert_eq!((saved.width(), saved.height()), (1920, 1080));
        assert!(!folder.0.join("night.png.qaraoke").exists());
    }
}

#[test]
fn a_history_that_is_cleared_while_somebody_chooses_the_place_is_not_saved() {
    let mut party = Party::new(short_songs());
    party.sing_through("Sun");
    party.press(&key_for_it());
    party.press("enter");
    party.clear_history();
    let file = party.folder.0.join("night.png");
    party.put_picture(Some(file.clone()));
    party.wait_until(|party| party.was_saved().is_some());
    assert_eq!(party.was_saved(), Some(false));
    assert!(!file.exists());
}

#[test]
fn the_television_has_the_page_while_nobody_sings() {
    let mut party = Party::with_tv(four_songs());
    party.press(&key_for_it());
    assert_eq!(party.sees("foot"), [true, true]);
    assert_eq!(party.sees("idle"), [false, false]);
    for key in ["space", "tab"] {
        party.press_there(key);
        assert_eq!(party.keys(), Keys::Summary);
    }
    party.press_there("escape");
    assert_eq!(party.sees("idle"), [false, true]);

    // The words keep it otherwise.
    party.sing("Moon");
    party.press(&key_for_it());
    assert_eq!(party.keys(), Keys::Summary);
    let there = party.read_lyrics_view();
    assert!(there, "the stage is on the television");
    // They come into the first window when the television goes.
    party.disconnect(TV);
    assert_eq!(party.keys(), Keys::Stage);
    assert_eq!(party.summary(), None);
}

impl Party {
    /// Whether the other display has the stage and not the page.
    fn read_lyrics_view(&mut self) -> bool {
        self.sees("foot") == [true, false]
    }
}
