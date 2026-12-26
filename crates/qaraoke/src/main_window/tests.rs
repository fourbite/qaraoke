//! Uses the whole window as a person does, with real files and a speaker that plays to memory.

#[path = "../../../qaraoke-engine/tests/common/mod.rs"]
#[allow(dead_code)]
mod sounds;

use std::{
    fs,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use gpui::{AppContext, EntityInputHandler, TestAppContext, VisualTestContext};
use qaraoke_engine::{OutputError, Renderer, SoundFont, connect};
use qaraoke_library::{News, OpenError, ScanProgress};

use super::*;
use crate::{
    off_screen::OffScreenApp,
    player::{Device, Speaker, Trouble},
};
use sounds::{RATE, midi, sound_font_bytes};

/// Long enough for a busy computer. Only a broken test waits for all of it.
const PATIENCE: Duration = Duration::from_secs(60);

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// A folder for one test, gone at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-app-{}-{number}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        fs::create_dir_all(folder.songs()).unwrap();
        fs::write(folder.sound_font(), sound_font_bytes()).unwrap();
        folder
    }

    fn songs(&self) -> PathBuf {
        self.0.join("songs")
    }

    fn sound_font(&self) -> PathBuf {
        self.0.join("sounds.sf2")
    }

    /// A song of this many milliseconds, with its words after half a second.
    fn add_song(&self, title: &str, artist: &str, length: u32) {
        let text = |text: String| [&[0xFF, 1, text.len() as u8], text.as_bytes()].concat();
        let (title_event, artist_event) = (text(format!("@T{title}")), text(format!("@T{artist}")));
        let words = text(format!("la {title}"));
        let song = midi(&[
            (0, &title_event),
            (0, &artist_event),
            (0, &[0x90, 60, 100]),
            (500, &words),
            (length, &[0x80, 60, 0]),
            (length, &[0xFF, 0x2F, 0]),
        ]);
        fs::write(self.songs().join(title).with_extension("kar"), song).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What the speaker of the test has. It plays only when the test says so.
#[derive(Default)]
struct Room {
    renderer: Option<Renderer>,
    now: Duration,
    is_lost: bool,
    /// The next try to open a speaker fails.
    is_unplugged: bool,
    opened: usize,
}

struct TestSpeaker(Arc<Mutex<Room>>);

impl Device for TestSpeaker {
    fn now(&self) -> Duration {
        self.0.lock().unwrap().now
    }

    fn is_lost(&self) -> bool {
        self.0.lock().unwrap().is_lost
    }
}

fn open_speaker(room: &Arc<Mutex<Room>>) -> OpenSpeaker {
    let room = room.clone();
    Arc::new(move |sound_font: &SoundFont| {
        let mut open = room.lock().unwrap();
        if open.is_unplugged {
            return Err(OutputError::NoDevice);
        }
        let (renderer, controls) = connect(sound_font, RATE)?;
        open.renderer = Some(renderer);
        open.is_lost = false;
        open.opened += 1;
        Ok(Speaker {
            controls,
            device: Box::new(TestSpeaker(room.clone())),
        })
    })
}

struct Party {
    cx: VisualTestContext,
    window: Entity<MainWindow>,
    room: Arc<Mutex<Room>>,
    folder: Folder,
}

impl Party {
    /// The app with the songs of the folder, and with sound.
    fn new(folder: Folder) -> Self {
        let sound_font = folder.sound_font();
        let mut party = Self::start(folder, Some(sound_font), Arc::default());
        party.add_folder();
        party
    }

    fn start(folder: Folder, sound_font: Option<PathBuf>, room: Arc<Mutex<Room>>) -> Self {
        let mut party = Self::open(folder, sound_font, room);
        party.wait_until(|party| party.picker(|picker| picker.has_library()));
        party
    }

    fn open(folder: Folder, sound_font: Option<PathBuf>, room: Arc<Mutex<Room>>) -> Self {
        let cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .build();
        // The library works on threads of its own.
        cx.executor().allow_parking();
        let start = Start {
            data_folder: folder.0.join("data"),
            sound_font,
            open_speaker: open_speaker(&room),
        };
        let opening = cx.update(|cx| {
            open(cx, |window, cx| {
                cx.new(|cx| MainWindow::new(start, window, cx))
            })
        });
        cx.run_until_parked();
        drop(opening);
        let window = cx.windows()[0];
        let root = window.downcast::<MainWindow>().unwrap();
        let window = root.entity(&cx).unwrap();
        let cx = VisualTestContext::from_window(root.into(), &cx);
        Self {
            cx,
            window,
            room,
            folder,
        }
    }

    fn wait_until(&mut self, check: impl Fn(&mut Self) -> bool) {
        let end = Instant::now() + PATIENCE;
        loop {
            self.cx.run_until_parked();
            if check(self) {
                return;
            }
            assert!(Instant::now() < end, "it never happened");
            std::thread::sleep(ms(2));
            self.cx.advance_clock(ms(100));
        }
    }

    fn picker<T>(&mut self, read: impl FnOnce(&Picker) -> T) -> T {
        let window = self.window.clone();
        self.cx.read(|cx| read(window.read(cx).picker.read(cx)))
    }

    fn titles(&mut self) -> Vec<String> {
        self.picker(Picker::titles)
    }

    fn selected(&mut self) -> Option<String> {
        self.picker(Picker::selected_title)
    }

    fn notice(&mut self) -> Option<String> {
        self.picker(Picker::notice_text)
    }

    fn searched(&mut self) -> String {
        let window = self.window.clone();
        self.cx
            .read(|cx| window.read(cx).search.read(cx).text().to_owned())
    }

    fn is_on_stage(&mut self) -> bool {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).is_on_stage)
    }

    fn song_on(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let song = window.read(cx).player.read(cx).song();
            song.map(|song| song.title.clone())
        })
    }

    fn position(&mut self) -> Duration {
        let player = self.cx.read({
            let window = self.window.clone();
            move |cx| window.read(cx).player.clone()
        });
        self.cx
            .update(|_, cx| player.update(cx, |player, _| player.place().position))
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }

    fn add_folder(&mut self) {
        self.press(if cfg!(target_os = "macos") {
            "cmd-o"
        } else {
            "ctrl-o"
        });
        let songs = self.folder.songs();
        self.cx.platform().simulate_path_prompt_response(|options| {
            assert!(options.directories && !options.files);
            Some(vec![songs])
        });
        self.wait_until(|party| {
            party
                .notice()
                .is_some_and(|text| text.starts_with("เพิ่มแล้ว"))
        });
    }

    /// Lets the speaker play, and the app do what it does in that time.
    fn play(&mut self, time: Duration) {
        for _ in 0..time.as_millis() / 10 {
            let mut room = self.room.lock().unwrap();
            let now = room.now;
            let mut samples = [0.0; RATE as usize / 100 * 2];
            if let Some(renderer) = &mut room.renderer {
                renderer.render(&mut samples, 2, now);
            }
            room.now += ms(10);
            drop(room);
            self.cx.advance_clock(ms(10));
        }
        self.cx.run_until_parked();
    }

    fn sing(&mut self, title: &str) {
        self.press("escape escape escape");
        self.cx.simulate_input(title);
        self.press("enter");
        let title = title.to_owned();
        self.wait_until(|party| party.song_on().as_ref() == Some(&title));
        self.play(ms(10));
    }
}

fn two_songs() -> Folder {
    let folder = Folder::new();
    folder.add_song("Moon", "Somchai", 60_000);
    folder.add_song("Sun", "Malee", 2000);
    folder
}

#[test]
fn from_a_folder_to_a_song_with_sound() {
    let mut party = Party::new(two_songs());
    assert_eq!(party.notice().as_deref(), Some("เพิ่มแล้ว 2 เพลง"));
    assert_eq!(party.titles(), ["Moon", "Sun"]);
    party.cx.simulate_input("MAL");
    assert_eq!(party.titles(), ["Sun"]);
    party.press("enter");
    party.wait_until(Party::is_on_stage);
    assert_eq!(party.song_on().as_deref(), Some("Sun"));

    // The lyrics are where the speaker is, however long the computer took.
    party.cx.advance_clock(ms(700));
    assert_eq!(party.position(), ms(0));
    party.play(ms(700));
    assert_eq!(party.position(), ms(700));
}

#[test]
fn the_song_goes_on_behind_the_picker() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(1000));
    party.press("escape");
    assert!(!party.is_on_stage());
    party.play(ms(1000));
    assert_eq!(party.position(), ms(2010));
    assert_eq!(party.searched(), "Moon");

    // The first one clears the search.
    party.press("escape");
    assert_eq!(
        (party.searched().as_str(), party.is_on_stage()),
        ("", false)
    );
    party.press("escape");
    assert!(party.is_on_stage());
}

#[test]
fn a_letter_on_the_stage_starts_a_new_search_and_space_does_not() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press("space");
    assert!(party.is_on_stage());
    party.press("space");
    party.cx.simulate_input("ร");
    assert!(!party.is_on_stage());
    assert_eq!(party.searched(), "ร");
    party.press("space");
    party.cx.simulate_input("ก");
    assert_eq!(party.searched(), "ร ก");
    party.play(ms(500));
    assert_eq!(party.position(), ms(510));
}

#[test]
fn a_paused_stage_asks_for_no_frames() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(500));
    for _ in 0..3 {
        assert!(party.cx.run_frame(), "a playing song moves");
        party.cx.run_until_parked();
    }

    party.press("space");
    party.play(ms(1000));
    let position = party.position();
    // The frame that finds the song at rest is the last one, and one more may be on its way.
    party.cx.run_until_parked_with_frame();
    party.cx.run_until_parked_with_frame();
    for _ in 0..5 {
        assert!(!party.cx.run_frame());
        party.cx.advance_clock(ms(1000));
    }

    // Enter goes on, and does nothing to a song that plays.
    party.press("enter enter");
    // Also while the speaker has not heard of it yet.
    for _ in 0..3 {
        assert!(party.cx.run_frame());
        party.cx.run_until_parked();
    }
    party.play(ms(500));
    assert!(party.cx.run_frame());
    assert_eq!(party.position(), position + ms(500));
}

#[test]
fn the_end_of_a_song_leads_back_to_the_picker() {
    let mut party = Party::new(two_songs());
    party.sing("Sun");
    party.play(ms(1900));
    assert!(party.is_on_stage());
    party.play(ms(500));
    assert!(!party.is_on_stage());
    assert_eq!(party.song_on(), None);
    // There is no stage to go to.
    party.press("escape escape");
    assert!(!party.is_on_stage());
}

#[test]
fn the_song_chosen_last_is_the_one_that_plays() {
    let mut party = Party::new(two_songs());
    // The first song has no time to be read in between.
    let window = party.cx.windows()[0];
    for name in ["enter", "down", "enter"] {
        party.cx.dispatch_keystroke(window, key(name));
    }
    party.wait_until(Party::is_on_stage);
    party.play(ms(100));
    assert_eq!(party.song_on().as_deref(), Some("Sun"));
    assert_eq!(party.position(), ms(100));
}

fn key(name: &'static str) -> gpui::Keystroke {
    gpui::Keystroke::parse(name).unwrap()
}

#[test]
fn a_song_chosen_before_the_sound_is_ready_waits_for_it() {
    let folder = two_songs();
    drop_party(Party::new(folder), |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        let player = party.cx.read(|cx| party.window.read(cx).player.clone());
        let font = party.folder.sound_font();
        party.cx.update(|_, cx| {
            player.update(cx, |player, cx| player.use_sound_font(font, cx));
        });
        party.press("enter");
        party.wait_until(Party::is_on_stage);
        assert_eq!(party.song_on().as_deref(), Some("Moon"));
    });
}

/// Closes the app and starts again with the same files.
fn drop_party(party: Party, next: impl FnOnce(Folder)) {
    let Party {
        cx, window, folder, ..
    } = party;
    cx.quit();
    drop(window);
    drop(cx);
    next(folder);
}

#[test]
fn a_sound_font_that_works_is_used_the_next_time() {
    let folder = two_songs();
    drop_party(Party::new(folder), |folder| {
        let room = Arc::<Mutex<Room>>::default();
        let mut party = Party::start(folder, None, room.clone());
        // The songs are there without adding the folder again.
        assert_eq!(party.titles(), ["Moon", "Sun"]);
        party.wait_until(|_| room.lock().unwrap().opened == 1);

        // A bad one is not kept.
        let bad = party.folder.songs().join("Moon.kar");
        drop_party(party, |folder| {
            let mut party = Party::start(folder, Some(bad), Arc::default());
            party.wait_until(|party| party.notice() == Some(words::trouble(Trouble::BadSoundFont)));
            drop_party(party, |folder| {
                let room = Arc::<Mutex<Room>>::default();
                let mut party = Party::start(folder, None, room.clone());
                party.wait_until(|_| room.lock().unwrap().opened == 1);
            });
        });
    });
}

#[test]
fn without_a_sound_font_the_app_says_so() {
    let folder = two_songs();
    let mut party = Party::start(folder, None, Arc::default());
    party.add_folder();
    party.press("enter");
    let text = words::trouble(Trouble::NoSoundFont);
    party.wait_until(|party| party.notice().as_ref() == Some(&text));
    assert!(!party.is_on_stage());
}

#[test]
fn a_speaker_that_is_back_is_used_again() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.room.lock().unwrap().is_lost = true;
    party.room.lock().unwrap().is_unplugged = true;
    party.play(ms(300));
    assert!(!party.is_on_stage());
    assert_eq!(party.notice(), Some(words::trouble(Trouble::OutputLost)));
    party.press("enter");
    let text = words::trouble(Trouble::NoOutput);
    party.wait_until(|party| party.notice().as_ref() == Some(&text));

    party.room.lock().unwrap().is_unplugged = false;
    party.sing("Sun");
    party.play(ms(100));
    assert_eq!(party.position(), ms(110));
}

#[test]
fn a_speaker_that_is_lost_during_a_pause_is_noticed() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press("space");
    party.play(ms(1000));
    party.room.lock().unwrap().is_lost = true;
    party.press("space");
    assert!(!party.is_on_stage());
    assert_eq!(party.notice(), Some(words::trouble(Trouble::OutputLost)));
}

#[test]
fn a_song_that_cannot_be_read_leaves_the_one_before_on() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    fs::write(party.folder.songs().join("Sun.kar"), "broken").unwrap();
    party.press("escape escape");
    party.cx.simulate_input("sun");
    party.press("enter");
    party.wait_until(|party| party.notice().is_some());
    let text = words::trouble(Trouble::Song("not-midi"));
    assert_eq!(party.notice(), Some(text));
    party.play(ms(100));
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    assert_eq!(party.position(), ms(110));
}

#[test]
fn the_selection_stays_on_its_song_when_others_come() {
    let folder = Folder::new();
    folder.add_song("M", "", 1000);
    folder.add_song("Z", "", 1000);
    let mut party = Party::new(folder);
    party.press("up");
    assert_eq!(party.selected().as_deref(), Some("M"));
    party.press("down down down");
    assert_eq!(party.selected().as_deref(), Some("Z"));
    party.press("pageup");
    assert_eq!(party.selected().as_deref(), Some("M"));
    party.press("pagedown");

    party.folder.add_song("A", "", 1000);
    party.folder.add_song("N", "", 1000);
    party.add_folder();
    assert_eq!(party.titles(), ["A", "M", "N", "Z"]);
    assert_eq!(party.selected().as_deref(), Some("Z"));
    fs::remove_file(party.folder.songs().join("Z.kar")).unwrap();
    party.add_folder();
    assert_eq!(party.selected().as_deref(), Some("N"));
}

#[test]
fn the_search_is_edited_with_the_keyboard_alone() {
    let command = |key: &str| match cfg!(target_os = "macos") {
        true => format!("cmd-{key}"),
        false => format!("ctrl-{key}"),
    };
    let mut party = Party::new(Folder::new());
    party.cx.simulate_input("ที่รัก");
    // Two marks go one by one, and the arrows move over a letter with all of its marks.
    party.press("home right");
    party.press("backspace");
    assert_eq!(party.searched(), "ทีรัก");
    party.press("shift-right delete");
    assert_eq!(party.searched(), "ทีก");
    party.press(&format!("{} {}", command("a"), command("x")));
    assert_eq!(party.searched(), "");
    party.press(&format!("{0} {0}", command("v")));
    assert_eq!(party.searched(), "ทีกทีก");
    party.press("left shift-home");
    party.press(&command("c"));
    party.press(&format!("end shift-left shift-end left {}", command("v")));
    assert_eq!(party.searched(), "ทีกทีทีกทีก");
}

/// Japanese and Chinese are typed in steps, also on the stage.
#[test]
fn text_from_an_input_method_is_searched_while_it_is_composed() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    let search = party.cx.read(|cx| party.window.read(cx).search.clone());
    party.cx.update(|window, cx| {
        search.update(cx, |search, cx| {
            search.replace_and_mark_text_in_range(None, "\u{10380}a", Some(2..3), window, cx);
            assert_eq!(search.marked_text_range(window, cx), Some(0..3));
            let selected = search.selected_text_range(false, window, cx).unwrap();
            assert_eq!((selected.range, selected.reversed), (2..3, false));
        });
    });
    party.cx.run_until_parked_with_frame();
    assert!(!party.is_on_stage());
    assert_eq!(party.titles(), Vec::<String>::new());

    party.cx.update(|window, cx| {
        search.update(cx, |search, cx| {
            let mut adjusted = None;
            let text = search.text_for_range(2..9, &mut adjusted, window, cx);
            assert_eq!((text.as_deref(), adjusted), (Some("a"), Some(2..3)));
            // The window of the input method goes below the letter.
            let area = Bounds::new(gpui::point(px(100.), px(50.)), size(px(500.), px(40.)));
            let bounds = search.bounds_for_range(2..3, area, window, cx).unwrap();
            assert!(bounds.left() > px(100.) && bounds.right() > bounds.left());
            assert_eq!((bounds.top(), bounds.bottom()), (px(50.), px(90.)));

            search.unmark_text(window, cx);
            assert_eq!(search.marked_text_range(window, cx), None);
            search.replace_text_in_range(Some(0..2), "S", window, cx);
            assert_eq!(search.text(), "Sa");
            search.replace_text_in_range(Some(1..2), "un", window, cx);
        });
    });
    party.cx.run_until_parked();
    assert_eq!(party.titles(), ["Sun"]);
}

#[test]
fn a_click_selects_a_song_and_a_second_one_sings_it() {
    let mut party = Party::new(two_songs());
    party.cx.run_until_parked_with_frame();
    let row = party.cx.debug_bounds("song 1").unwrap().center();
    party.cx.simulate_click(row, gpui::Modifiers::none());
    assert_eq!(party.selected().as_deref(), Some("Sun"));
    assert_eq!(party.song_on(), None);
    party.cx.simulate_event(gpui::MouseDownEvent {
        position: row,
        click_count: 2,
        ..Default::default()
    });
    party.cx.simulate_event(gpui::MouseUpEvent {
        position: row,
        click_count: 2,
        ..Default::default()
    });
    party.wait_until(Party::is_on_stage);
    assert_eq!(party.song_on().as_deref(), Some("Sun"));
}

#[test]
fn a_second_window_says_that_the_first_has_the_library() {
    let first = Party::new(two_songs());
    let error = OpenError::InUse;
    let data = Folder(first.folder.0.clone());
    let mut second = Party::open(data, None, Arc::default());
    let text = words::library_trouble(&error);
    second.wait_until(|party| party.notice().as_deref() == Some(text));
    second.press("enter");
    assert_eq!(second.song_on(), None);
}

#[test]
fn a_file_with_a_missing_part_is_counted() {
    let folder = two_songs();
    fs::write(folder.songs().join("1001.mid"), "").unwrap();
    let mut party = Party::new(folder);
    let progress = ScanProgress {
        songs: 2,
        added: 2,
        skipped: 1,
    };
    let text = words::news(&News::ScanFinished(progress));
    assert_eq!(party.notice(), Some(text));
}

/// Reads the drawn picture, because a window can open and still show nothing.
#[test]
fn the_window_has_a_name_and_shows_light_text_on_the_dark_background() {
    let folder = Folder::new();
    let mut cx = OffScreenApp::new();
    cx.executor().allow_parking();
    let start = Start {
        data_folder: folder.0.join("data"),
        sound_font: None,
        open_speaker: open_speaker(&Arc::default()),
    };
    cx.update(|cx| {
        open(cx, |window, cx| {
            cx.new(|cx| MainWindow::new(start, window, cx))
        })
    })
    .detach();
    cx.run_until_parked();
    let window = cx.windows()[0];
    let title = VisualTestContext::from_window(window, &cx).window_title();
    assert_eq!(title.as_deref(), Some("Qaraoke"));

    let image = cx.capture_screenshot(window).expect("a picture");
    let pixels = image.pixels();
    let last = pixels.last().unwrap();
    assert_eq!(last[..3], [0x12, 0x0B, 0x0B]);
    // Without a SoundFont, there is a sentence in the colour of trouble.
    for color in [[0xFF, 0xF3, 0xF5], [0x69, 0x63, 0xFF]] {
        assert!(pixels.iter().any(|bgra| bgra[..3] == color), "{color:?}");
    }
}
