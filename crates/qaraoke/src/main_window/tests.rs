//! Uses the whole window as a person does, with real files and a speaker that plays to memory.

#[path = "../../../qaraoke-engine/tests/common/mod.rs"]
#[allow(dead_code)]
mod sounds;

mod background;
mod backups;
mod displays;
mod first_run;
mod folders;
mod guess;
mod held_keys;
mod language;
mod look;
mod lyrics;
#[cfg(target_os = "macos")]
mod menu;
mod microphone;
mod moving;
mod new_year;
mod offers;
mod other_music;
mod own_songs;
mod pauses;
mod phones;
mod plugins;
mod plugins_page;
mod report;
mod score;
mod scripts;
mod singers;
mod speaker;
mod summary;
mod taps;
mod taste;
mod title_bar;
mod updates;
mod watch;
mod window_size;

use std::{
    fs,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use gpui::{
    AppContext, EntityInputHandler, Pixels, Size, TestAppContext, TestBackgroundExecutorExt,
    VisualTestContext,
};
use jiff::{SignedDuration, ZonedDateTime};
use qaraoke_engine::{OutputError, Renderer, SoundDevice, SoundFont, connect};
use qaraoke_library::{News, OpenError, ScanProgress};

use super::*;
use crate::{
    countdown,
    off_screen::OffScreenApp,
    player::Trouble,
    report::Report,
    speakers::{Device, Speaker},
};
use sounds::{RATE, midi, sound_font_bytes};

/// Long enough for a busy computer. Only a broken test waits for all of it.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the other tests wait once one waited in vain. The run has failed by then, and what is broken often
/// breaks many tests: a minute for each of them takes longer than a mutant may.
const PATIENCE_AFTER_THAT: Duration = Duration::from_secs(10);

/// Whether a test of this run waited in vain.
static WAITED_IN_VAIN: AtomicBool = AtomicBool::new(false);

const fn ms(ms: u64) -> Duration {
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

    /// The SoundFont inside the app. While there is none, the app runs outside of a bundle.
    fn bundled_sound_font(&self) -> PathBuf {
        self.0.join("bundled.sf2")
    }

    /// The folder with the licenses inside the app.
    fn licenses(&self) -> PathBuf {
        self.0.join("Licenses")
    }

    fn logs(&self) -> PathBuf {
        self.0.join("logs")
    }

    /// A song of this many milliseconds, with its words after half a second.
    fn add_song(&self, title: &str, artist: &str, length: u32) {
        self.add_song_with(title, artist, length, &[&format!("la {title}")]);
    }

    /// The same with these lines, one each half second.
    fn add_song_with(&self, title: &str, artist: &str, length: u32, lines: &[&str]) {
        write_song(&self.songs(), title, artist, length, lines);
    }
}

fn write_song(folder: &Path, title: &str, artist: &str, length: u32, lines: &[&str]) {
    let text = |text: String| [&[0xFF, 1, text.len() as u8], text.as_bytes()].concat();
    let (title_event, artist_event) = (text(format!("@T{title}")), text(format!("@T{artist}")));
    let lines: Vec<_> = lines.iter().map(|line| text(format!("/{line}"))).collect();
    let start: [&[u8]; 3] = [&title_event, &artist_event, &[0x90, 60, 100]];
    let mut events: Vec<_> = start.map(|event| (0, event)).into();
    let times = (1..).map(|half| half * 500);
    events.extend(times.zip(lines.iter().map(Vec::as_slice)));
    events.extend([&[0x80, 60, 0][..], &[0xFF, 0x2F, 0]].map(|event| (length, event)));
    fs::write(folder.join(title).with_extension("kar"), midi(&events)).unwrap();
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The speaker and the computer of the test. Sound is played, and time passes on the clock, only when
/// the test says so.
struct Room {
    /// The one of the computer.
    language: Language,
    /// The time on the wall. Without one there is no countdown.
    time: Option<ZonedDateTime>,
    /// How many times something keeps the display on.
    display_holds: usize,
    renderer: Option<Renderer>,
    microphones: microphone::Desk,
    now: Duration,
    is_lost: bool,
    /// The names of the speakers that are connected, which are their ids too. The system uses the first.
    devices: Vec<&'static str>,
    /// The next try to open a speaker fails.
    is_unplugged: bool,
    opened: usize,
    /// How many speakers were let go.
    closed: usize,
    /// How many were still open when the app had ended. After that a test lets go of all that is left, and a real app
    /// does not.
    left_open: Option<usize>,
    /// Letting go of a speaker takes until this is false again.
    hangs: Arc<AtomicBool>,
    logged: Vec<Event>,
    updates: Result<Arc<dyn Updates>, NoUpdates>,
    network: phones::TestNetwork,
    /// How the last run ended, until the app starts.
    unfinished: Option<Unfinished>,
    /// What the files of the log give.
    report: Report,
    /// Whether the log can be deleted.
    is_log_free: bool,
    /// How many times it was.
    log_deletions: usize,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            language: Language::Thai,
            time: None,
            display_holds: 0,
            renderer: None,
            microphones: microphone::Desk::default(),
            now: Duration::ZERO,
            is_lost: false,
            devices: vec!["Laptop"],
            is_unplugged: false,
            opened: 0,
            closed: 0,
            left_open: None,
            hangs: Arc::default(),
            logged: Vec::new(),
            updates: Err(NoUpdates::Built),
            network: phones::TestNetwork::default(),
            unfinished: None,
            report: Report::default(),
            is_log_free: true,
            log_deletions: 0,
        }
    }
}

struct TestSpeaker {
    room: Arc<Mutex<Room>>,
    about: SoundDevice,
}

struct DisplayHold(Arc<Mutex<Room>>);

impl Drop for DisplayHold {
    fn drop(&mut self) {
        self.0.lock().unwrap().display_holds -= 1;
    }
}

fn system(room: &Arc<Mutex<Room>>) -> System {
    let (clock, display, log) = (room.clone(), room.clone(), room.clone());
    let (problems, deleted) = (room.clone(), room.clone());
    System {
        language: room.lock().unwrap().language,
        clock: Rc::new(move || clock.lock().unwrap().time.clone()),
        reduces_motion: |_| Task::ready(true),
        keep_display_on: Rc::new(move || {
            display.lock().unwrap().display_holds += 1;
            Box::new(DisplayHold(display.clone()))
        }),
        about_display: displays::about,
        log: Rc::new(move |event| log.lock().unwrap().logged.push(event)),
        find_report: Arc::new(move || problems.lock().unwrap().report.clone()),
        delete_log: Rc::new(move || {
            let mut room = deleted.lock().unwrap();
            room.log_deletions += 1;
            let (done, is_done) = async_channel::bounded(1);
            done.try_send(room.is_log_free).unwrap();
            is_done
        }),
    }
}

impl Drop for TestSpeaker {
    fn drop(&mut self) {
        let hangs = self.room.lock().unwrap().hangs.clone();
        // With an end, so that a test fails when this keeps its own thread busy.
        let start = Instant::now();
        while hangs.load(Ordering::Relaxed) && start.elapsed() < ms(20_000) {
            std::thread::sleep(ms(10));
        }
        self.room.lock().unwrap().closed += 1;
    }
}

impl Device for TestSpeaker {
    fn now(&self) -> Duration {
        self.room.lock().unwrap().now
    }

    fn is_lost(&self) -> bool {
        self.room.lock().unwrap().is_lost
    }

    fn about(&self) -> &SoundDevice {
        &self.about
    }

    fn buffer_size(&self) -> Option<u32> {
        Some(2048)
    }
}

fn device(name: &str) -> SoundDevice {
    SoundDevice {
        id: name.to_owned(),
        name: name.to_owned(),
    }
}

struct TestSpeakers(Arc<Mutex<Room>>);

impl Speakers for TestSpeakers {
    fn open(&self, id: Option<&str>, sound_font: &SoundFont) -> Result<Speaker, OutputError> {
        let mut room = self.0.lock().unwrap();
        let chosen = room.devices.iter().find(|name| Some(**name) == id);
        let name = chosen.or(room.devices.first()).copied();
        let name = name.filter(|_| !room.is_unplugged);
        let about = device(name.ok_or(OutputError::NoDevice)?);
        let (renderer, controls) = connect(sound_font, RATE)?;
        room.renderer = Some(renderer);
        room.is_lost = false;
        room.opened += 1;
        Ok(Speaker {
            controls,
            device: Box::new(TestSpeaker {
                room: self.0.clone(),
                about,
            }),
        })
    }

    fn list(&self) -> Vec<SoundDevice> {
        let room = self.0.lock().unwrap();
        room.devices.iter().map(|name| device(name)).collect()
    }
}

/// The lowest part of the picker.
struct Foot {
    said: Option<String>,
    is_trouble: bool,
    hints: Vec<Text>,
    busy: Option<String>,
}

/// A shortcut with the main modifier of the system.
fn command(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{modifier}-{key}")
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
        party.wait_until(Self::has_library);
        party
    }

    fn open(folder: Folder, sound_font: Option<PathBuf>, room: Arc<Mutex<Room>>) -> Self {
        // Nothing is drawn here, so there is no renderer that must wait for its turn.
        let cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .build();
        Self::open_in(&cx, folder, sound_font, room)
    }

    fn open_in(
        cx: &TestAppContext,
        folder: Folder,
        sound_font: Option<PathBuf>,
        room: Arc<Mutex<Room>>,
    ) -> Self {
        // The library works on threads of its own.
        cx.executor().allow_parking();
        // The room is locked only for one line at a time, because the system looks into it too.
        let network = room.lock().unwrap().network.clone();
        let updates = room.lock().unwrap().updates.clone();
        let unfinished = room.lock().unwrap().unfinished.take();
        let start = Start {
            data_folder: folder.0.join("data"),
            sound_font,
            bundled_sound_font: Some(folder.bundled_sound_font()).filter(|file| file.exists()),
            licenses: Some(folder.licenses()),
            logs: Some(folder.logs()),
            unfinished,
            speakers: Arc::new(TestSpeakers(room.clone())),
            microphones: Arc::new(microphone::TestMicrophones(room.clone())),
            updates,
            network: Arc::new(network),
            system: system(&room),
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
        let window = root.entity(cx).unwrap();
        let cx = VisualTestContext::from_window(root.into(), cx);
        Self {
            cx,
            window,
            room,
            folder,
        }
    }

    fn wait_until(&mut self, check: impl Fn(&mut Self) -> bool) {
        let start = Instant::now();
        loop {
            self.cx.run_until_parked();
            if check(self) {
                return;
            }
            let waited = start.elapsed();
            if waited >= PATIENCE {
                WAITED_IN_VAIN.store(true, Ordering::Relaxed);
                panic!("it never happened");
            }
            let is_short = WAITED_IN_VAIN.load(Ordering::Relaxed);
            assert!(
                !is_short || waited < PATIENCE_AFTER_THAT,
                "it did not happen in the short time after another test waited in vain"
            );
            std::thread::sleep(ms(2));
            self.cx.advance_clock(ms(100));
        }
    }

    fn picker<T>(&mut self, read: impl FnOnce(&Picker) -> T) -> T {
        let window = self.window.clone();
        self.cx.read(|cx| read(window.read(cx).picker.read(cx)))
    }

    fn logged(&self) -> Vec<Event> {
        self.room.lock().unwrap().logged.clone()
    }

    fn has_library(&mut self) -> bool {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).has_library(cx))
    }

    fn empty_list_text(&mut self) -> Option<Text> {
        let window = self.window.clone();
        self.cx
            .read(|cx| window.read(cx).picker.read(cx).empty_list_text(cx))
    }

    fn foot(&mut self) -> Foot {
        let window = self.window.clone();
        let (said, hints, busy) = self.cx.read(|cx| window.read(cx).picker.read(cx).foot(cx));
        let is_trouble = said.as_ref().is_some_and(|(_, is_trouble)| *is_trouble);
        Foot {
            said: said.map(|(text, _)| text),
            is_trouble,
            hints,
            busy,
        }
    }

    /// The songs that wait, in their order.
    fn queue(&mut self) -> Vec<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            let waiting = host.waiting().iter();
            waiting.map(|entry| host.title(&entry.path)).collect()
        })
    }

    /// Searches for each song and adds it with the Enter key.
    fn add_to_queue(&mut self, titles: &[&str]) {
        for title in titles {
            self.cx.simulate_input(title);
            self.press("enter");
        }
    }

    fn player(&mut self) -> Entity<Player> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).player.clone())
    }

    fn remembered_sound_font(&mut self) -> Option<PathBuf> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let host = window.read(cx).host.read(cx);
            host.setting(SOUND_FONT).map(PathBuf::from)
        })
    }

    fn use_sound_font(&mut self) {
        let (player, font) = (self.player(), self.folder.sound_font());
        self.cx.update(|_, cx| {
            player.update(cx, |player, cx| {
                player.use_sound_font(vec![font], Trouble::BadSoundFont, cx);
            });
        });
    }

    /// Lets the song end, and the next one start.
    fn wait_for(&mut self, title: &str) {
        self.wait_until(|party| party.song_on().as_deref() == Some(title));
        self.play(ms(10));
    }

    fn titles(&mut self) -> Vec<String> {
        self.picker(Picker::titles)
    }

    fn selected(&mut self) -> Option<String> {
        self.picker(Picker::selected_title)
    }

    fn notice(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx
            .read(|cx| window.read(cx).picker.read(cx).notice_text(cx))
    }

    fn searched(&mut self) -> String {
        let window = self.window.clone();
        self.cx
            .read(|cx| window.read(cx).search.read(cx).text().to_owned())
    }

    fn is_on_stage(&mut self) -> bool {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).screen == Screen::Stage)
    }

    fn song_on(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let song = window.read(cx).player.read(cx).song();
            song.map(|song| song.title.clone())
        })
    }

    fn position(&mut self) -> Duration {
        let player = self.player();
        self.cx
            .update(|_, cx| player.update(cx, |player, _| player.place().position))
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }

    /// Puts a key down and holds it for a second, without letting it go. Gives how often `read` changed. On X11 nothing
    /// marks a repeat.
    fn changes_while_held<T: PartialEq>(
        &mut self,
        name: &str,
        marks_repeats: bool,
        read: impl Fn(&mut Self) -> T,
    ) -> usize {
        let window = self.window.clone();
        self.cx.update(|_, cx| {
            window.update(cx, |window, _| {
                window.held_key.are_repeats_marked = marks_repeats;
            });
        });
        let mut last = read(self);
        let mut changes = 0;
        for repeat in 0..12 {
            self.cx.simulate_event(KeyDownEvent {
                keystroke: key(name),
                is_held: marks_repeats && repeat > 0,
                prefer_character_input: false,
            });
            self.cx
                .advance_clock(ms(if repeat == 0 { 660 } else { 30 }));
            let next = read(self);
            changes += usize::from(next != last);
            last = next;
        }
        changes
    }

    fn let_go_of(&mut self, name: &str) {
        self.cx.simulate_event(KeyUpEvent {
            keystroke: key(name),
        });
    }

    fn add_folder(&mut self) {
        self.press(&command("o"));
        let songs = self.folder.songs();
        self.cx.platform().simulate_path_prompt_response(|options| {
            assert!(options.directories && options.multiple && !options.files);
            Some(vec![songs])
        });
        self.wait_until(|party| {
            let is_told = |text: String| text.starts_with("เพิ่มแล้ว") || text.starts_with("Added");
            party.notice().is_some_and(is_told)
        });
    }

    /// Lets the speaker play, and the app do what it does in that time.
    fn play(&mut self, time: Duration) {
        self.listen(time);
    }

    /// Plays, and gives the left side of what is heard.
    fn listen(&mut self, time: Duration) -> Vec<f32> {
        let mut heard = Vec::new();
        for _ in 0..time.as_millis() / 10 {
            let mut room = self.room.lock().unwrap();
            let now = room.now;
            let mut samples = [0.0; RATE as usize / 100 * 2];
            // One that is gone asks for no sound.
            let is_lost = room.is_lost;
            if let Some(renderer) = room.renderer.as_mut().filter(|_| !is_lost) {
                renderer.render(&mut samples, 2, now);
            }
            room.microphones.speak(now);
            room.now += ms(10);
            let time = room.time.take();
            room.time = time.map(|time| time.checked_add(SignedDuration::from_millis(10)).unwrap());
            drop(room);
            heard.extend(samples.iter().step_by(2));
            self.cx.advance_clock(ms(10));
        }
        self.cx.run_until_parked();
        heard
    }

    /// Ends the song and the break after it. The next song is on its way then, and its file is read only
    /// when the test lets the app work again.
    fn open_next(&mut self) {
        let (window, player) = (self.window.clone(), self.player());
        self.cx
            .update(|_, cx| player.update(cx, |player, cx| player.stop(cx)));
        self.cx.update(|_, cx| {
            let between_songs = window.read(cx).between_songs.clone();
            between_songs.unwrap().update(cx, Break::start_now);
        });
    }

    fn sing(&mut self, title: &str) {
        self.press("escape escape escape");
        self.cx.simulate_input(title);
        self.press(&command("enter"));
        self.wait_for(title);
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
    assert!(!party.picker(Picker::has_trouble));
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
fn a_song_that_came_while_the_app_was_closed_is_told() {
    let folder = two_songs();
    drop_party(Party::new(folder), |folder| {
        folder.add_song("Star", "", 1000);
        let mut party = Party::start(folder, None, Arc::default());
        party.wait_until(|party| party.notice().is_some());
        assert_eq!(party.notice().as_deref(), Some("เพิ่มแล้ว 1 เพลง"));
    });
}

#[test]
fn each_key_moves_or_selects() {
    let mut party = Party::new(two_songs());
    party.press("down up");
    assert_eq!(party.selected().as_deref(), Some("Moon"));
    // The letter that is typed next goes to the cursor, or over what is selected.
    for (keys, text) in [
        ("left", "abxc"),
        ("home", "xabc"),
        ("home right", "axbc"),
        ("left end", "abcx"),
        ("shift-left", "abx"),
        ("home shift-right", "xbc"),
        ("left shift-home", "xc"),
        ("home shift-end", "x"),
    ] {
        party.press("escape");
        party.cx.simulate_input("abc");
        party.press(keys);
        party.cx.simulate_input("x");
        assert_eq!(party.searched(), text, "{keys}");
    }
}

#[test]
fn an_empty_list_says_what_to_do() {
    let mut party = Party::start(two_songs(), None, Arc::default());
    party.wait_until(|party| party.empty_list_text() == Some(words::NO_SONGS));
    assert!(party.foot().hints.is_empty());
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("add folder").is_some());
    party.cx.simulate_input("mo");
    party.cx.run_until_parked_with_frame();
    assert!(party.cx.debug_bounds("add folder").is_none());
    assert_eq!(party.empty_list_text(), Some(words::NOTHING_FOUND));
    assert_eq!(party.foot().hints, [words::CLEAR_SEARCH]);
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press("escape");
    assert_eq!(party.foot().hints.last(), Some(&words::CLEAR_SEARCH));
    party.press("escape");
    assert_eq!(party.foot().hints.last(), Some(&words::TO_STAGE));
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
    for name in [&command("enter"), "down", &command("enter")] {
        party.cx.dispatch_keystroke(window, key(name));
    }
    party.wait_until(Party::is_on_stage);
    party.play(ms(100));
    assert_eq!(party.song_on().as_deref(), Some("Sun"));
    assert_eq!(party.position(), ms(100));
}

fn key(name: &str) -> gpui::Keystroke {
    gpui::Keystroke::parse_with_os(name, gpui::OperatingSystem::Mac).unwrap()
}

#[test]
fn a_song_chosen_before_the_sound_is_ready_waits_for_it() {
    let folder = two_songs();
    drop_party(Party::new(folder), |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        party.use_sound_font();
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

/// Ends the app at once, whatever it still does in the background. As in the real app, nothing runs after this.
fn end_app(party: Party, closes_window: bool) -> Folder {
    let (folder, waited) = time_the_end(party, closes_window);
    assert!(
        waited < ms(5000),
        "it waited for something that never comes"
    );
    folder
}

/// The same, with the time that it took.
fn time_the_end(party: Party, closes_window: bool) -> (Folder, Duration) {
    let Party {
        mut cx,
        window,
        folder,
        room,
    } = party;
    // Otherwise the test gives up waiting after a random number of steps.
    cx.executor().set_block_on_ticks(1000..=1000);
    if closes_window {
        cx.update(|window, _| window.remove_window());
    }
    let start = cx.executor().now();
    if closes_window {
        // All that belongs to the window is gone before the app hears that it should quit.
        TestAppContext::update(&cx, |_| drop(window));
        TestAppContext::update(&cx, |cx| cx.shutdown());
    } else {
        TestAppContext::update(&cx, |cx| {
            drop(window);
            cx.shutdown();
        });
    }
    let left_open = speaker::open_speakers(&room);
    let mut room = room.lock().unwrap();
    room.left_open = Some(left_open);
    room.microphones.left_open = Some(room.microphones.open);
    drop(room);
    (folder, cx.executor().now() - start)
}

#[test]
fn a_sound_font_that_works_is_used_the_next_time() {
    let folder = two_songs();
    drop_party(Party::new(folder), |folder| {
        let room = Arc::<Mutex<Room>>::default();
        let mut party = Party::start(folder, None, room.clone());
        // The songs are there without adding the folder again.
        assert_eq!(party.titles(), ["Moon", "Sun"]);
        assert_eq!(party.selected().as_deref(), Some("Moon"));
        party.wait_until(|_| room.lock().unwrap().opened == 1);
        // The look for changes at the start found none, which is not worth a word.
        for _ in 0..50 {
            std::thread::sleep(ms(5));
            party.cx.advance_clock(ms(100));
        }
        assert_eq!(party.notice(), None);

        // A bad one is not kept.
        let bad = party.folder.songs().join("Moon.kar");
        drop_party(party, |folder| {
            let mut party = Party::start(folder, Some(bad), Arc::default());
            party.wait_until(|party| {
                party.notice() == Some(words::trouble(Trouble::BadSoundFont).thai)
            });
            drop_party(party, |folder| {
                let room = Arc::<Mutex<Room>>::default();
                let mut party = Party::start(folder, None, room.clone());
                party.wait_until(|_| room.lock().unwrap().opened == 1);
            });
        });
    });
}

#[test]
fn the_app_brings_its_own_sounds() {
    let folder = two_songs();
    fs::write(folder.bundled_sound_font(), sound_font_bytes()).unwrap();
    let mut party = Party::start(folder, None, Arc::default());
    party.add_folder();
    party.press("enter");
    party.wait_until(Party::is_on_stage);
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    // The app can be somewhere else the next time.
    assert_eq!(party.remembered_sound_font(), None);
}

#[test]
fn a_chosen_sound_font_goes_before_the_one_of_the_app() {
    let folder = two_songs();
    fs::write(folder.bundled_sound_font(), "damaged").unwrap();
    let chosen = folder.sound_font();
    drop_party(Party::new(folder), |folder| {
        let room = Arc::<Mutex<Room>>::default();
        let mut party = Party::start(folder, None, room.clone());
        party.wait_until(|_| room.lock().unwrap().opened == 1);

        // Its drive is not connected this time.
        fs::write(party.folder.bundled_sound_font(), sound_font_bytes()).unwrap();
        fs::remove_file(&chosen).unwrap();
        drop_party(party, |folder| {
            let room = Arc::<Mutex<Room>>::default();
            let mut party = Party::start(folder, None, room.clone());
            party.wait_until(|_| room.lock().unwrap().opened == 1);
            assert_eq!(party.remembered_sound_font(), Some(chosen));
        });
    });
}

#[test]
fn a_damaged_app_says_that_it_has_to_be_installed_again() {
    let folder = two_songs();
    fs::write(folder.bundled_sound_font(), "damaged").unwrap();
    let mut party = Party::start(folder, None, Arc::default());
    let text = words::trouble(Trouble::BadBundle).thai;
    party.wait_until(|party| party.foot().said.as_ref() == Some(&text));

    // A file that somebody asks for by name is not replaced by another one in silence.
    fs::write(party.folder.bundled_sound_font(), sound_font_bytes()).unwrap();
    let bad = party.folder.songs().join("Moon.kar");
    drop_party(party, |folder| {
        let mut party = Party::start(folder, Some(bad), Arc::default());
        let text = words::trouble(Trouble::BadSoundFont).thai;
        party.wait_until(|party| party.foot().said.as_ref() == Some(&text));
    });
}

#[test]
fn without_a_sound_font_the_app_says_so() {
    let folder = two_songs();
    let mut party = Party::start(folder, None, Arc::default());
    party.add_folder();
    party.press("enter");
    let text = words::trouble(Trouble::NoSoundFont).thai;
    party.wait_until(|party| party.notice().as_ref() == Some(&text));
    assert!(!party.is_on_stage());
}

#[test]
fn without_a_speaker_a_chosen_song_waits_for_the_next_try() {
    let mut party = Party::new(two_songs());
    party.room.lock().unwrap().is_lost = true;
    party.room.lock().unwrap().is_unplugged = true;
    party.cx.simulate_input("Moon");
    party.press("enter");
    let text = words::trouble(Trouble::NoOutput).thai;
    party.wait_until(|party| party.notice().as_ref() == Some(&text));
    assert_eq!(party.queue(), ["Moon"]);
    let [lost, not_opened] = [Trouble::OutputLost, Trouble::NoOutput].map(Event::Trouble);
    assert_eq!(
        party.logged(),
        [Event::SpeakerOpened(Some(2048)), lost, not_opened]
    );

    // The key that the sentence names.
    party.room.lock().unwrap().is_unplugged = false;
    party.press(&command("right"));
    party.wait_for("Moon");
    party.play(ms(100));
    assert_eq!(party.position(), ms(110));
    assert!(party.is_on_stage());
    assert_eq!(party.queue(), Vec::<String>::new());
}

#[test]
fn the_window_does_not_wait_for_a_speaker_that_is_let_go() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.room.lock().unwrap().is_lost = true;
    let (player, room) = (party.player(), party.room.clone());
    party.cx.update(|_, cx| {
        player.update(cx, Player::toggle_pause);
        assert_eq!(player.read(cx).trouble(), Some(Trouble::OutputLost));
        assert_eq!(room.lock().unwrap().closed, 0);
    });
    party.wait_until(|_| room.lock().unwrap().closed == 1);
}

#[test]
fn a_song_that_cannot_be_read_leaves_the_one_before_on() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    fs::write(party.folder.songs().join("Sun.kar"), "broken").unwrap();
    party.press("escape escape");
    party.cx.simulate_input("sun");
    party.press(&command("enter"));
    party.wait_until(|party| party.notice().is_some());
    let text = "Sun: เปิดเพลงนี้ไม่ได้ ไฟล์ดนตรีเสียหาย";
    assert_eq!(party.notice().as_deref(), Some(text));
    assert!(party.picker(Picker::has_trouble));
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
    second_click(&mut party, row);
    party.wait_until(Party::is_on_stage);
    assert_eq!(party.song_on().as_deref(), Some("Sun"));
}

#[test]
fn a_second_window_says_that_the_first_has_the_library() {
    let first = Party::new(two_songs());
    let error = OpenError::InUse;
    let data = Folder(first.folder.0.clone());
    let mut second = Party::open(data, None, Arc::default());
    let text = words::library_trouble(&error).thai;
    second.wait_until(|party| party.foot().said.as_deref() == Some(text));
    assert_eq!(second.logged(), [Event::LibraryInUse]);
    second.press("enter");
    assert_eq!(second.song_on(), None);
    // It is still the reason after a letter.
    second.cx.simulate_input("m");
    assert_eq!(second.foot().said.as_deref(), Some(text));
    assert!(second.foot().is_trouble);
    // Nobody knows whether there are songs.
    second.press("escape");
    assert_eq!(second.empty_list_text(), None);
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
    let text = words::news(&News::ScanFinished(progress)).thai;
    assert_eq!(party.notice(), Some(text));
}

fn four_songs() -> Folder {
    let folder = Folder::new();
    for title in ["Moon", "Rain", "Star"] {
        folder.add_song(title, "", 60_000);
    }
    folder.add_song("Sun", "", 1000);
    folder
}

/// Makes the file of a song useless.
fn break_song(folder: &Folder, title: &str) {
    fs::write(folder.songs().join(title).with_extension("kar"), "broken").unwrap();
}

/// A song that is still there for the library and cannot be opened.
fn take_away(folder: &Folder, title: &str) {
    fs::remove_file(folder.songs().join(title).with_extension("kar")).unwrap();
}

#[test]
fn the_first_song_is_sung_at_once_and_the_others_wait() {
    let mut party = Party::new(four_songs());
    assert_eq!(party.foot().hints, [words::SING_NOW]);
    party.add_to_queue(&["Moon"]);
    party.wait_for("Moon");
    assert!(party.is_on_stage());
    assert_eq!(party.queue(), Vec::<String>::new());

    // The next letter is a new search after each of them.
    party.add_to_queue(&["Star", "Rain", "Star"]);
    assert!(!party.is_on_stage());
    assert_eq!(party.queue(), ["Star", "Rain", "Star"]);
    let hints = party.foot().hints;
    assert_eq!(hints[..2], [words::ADD_TO_QUEUE, words::SING_NOW]);
    party.play(ms(500));
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    assert_eq!(party.position(), ms(510));
}

#[test]
fn the_queue_changes_with_the_keyboard_while_a_song_plays() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    // There is no queue to go to, and nothing to take out of it.
    party.press("escape tab");
    party.press(&format!("{} {}", command("backspace"), command("down")));
    party.add_to_queue(&["Star", "Rain", "Sun"]);
    assert_eq!(party.queue(), ["Star", "Rain", "Sun"]);

    // Outside the queue, its keys do nothing.
    party.press(&format!("{} {}", command("backspace"), command("down")));
    assert_eq!(party.queue(), ["Star", "Rain", "Sun"]);
    party.press("tab");
    party.press(&command("up"));
    assert_eq!(
        party.queue(),
        ["Star", "Rain", "Sun"],
        "nothing goes before the first"
    );
    party.press(&command("down"));
    assert_eq!(party.queue(), ["Rain", "Star", "Sun"]);
    // The selection went with it.
    party.press(&format!("{0} {0}", command("down")));
    assert_eq!(party.queue(), ["Rain", "Sun", "Star"]);
    party.press("up");
    party.press(&command("backspace"));
    assert_eq!(party.queue(), ["Rain", "Star"]);
    // The one behind it is selected now.
    party.press(&command("up"));
    assert_eq!(party.queue(), ["Star", "Rain"]);
    party.press(&format!("{0} {0}", command("backspace")));
    assert_eq!(party.queue(), Vec::<String>::new());
    assert!(!party.foot().hints.contains(&words::REMOVE));

    // The keys are back at the songs.
    party.press("escape");
    party.press("down enter");
    assert_eq!(party.queue(), ["Rain"]);
    party.play(ms(500));
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    assert_eq!(party.position(), ms(510));
}

#[test]
fn a_song_from_the_queue_can_be_sung_now() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain", "Sun"]);
    party.press("tab down enter");
    party.wait_for("Rain");
    assert!(party.is_on_stage());
    assert_eq!(party.queue(), ["Star", "Sun"]);
    party.press("escape");
    party.press(&command("enter"));
    party.wait_for("Sun");
    assert_eq!(party.queue(), ["Star"]);
}

#[test]
fn typing_leaves_the_queue_for_the_search() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star"]);
    party.press("tab");
    assert!(party.foot().hints.contains(&words::REMOVE));
    party.cx.simulate_input("ร");
    assert_eq!(party.searched(), "ร");
    assert!(!party.foot().hints.contains(&words::REMOVE));
    party.press("tab tab");
    assert!(!party.foot().hints.contains(&words::REMOVE));
}

#[test]
fn the_next_song_starts_by_itself_and_keeps_the_screen() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Sun", "Star"]);
    party.press("escape escape");
    assert!(party.is_on_stage());
    party.play(ms(1400));
    party.wait_until(|party| party.queue() == ["Star"]);
    assert_eq!(party.song_on().as_deref(), Some("Sun"));
    assert!(party.is_on_stage());

    // Somebody who looks for a song goes on with that, and their text stays.
    party.cx.simulate_input("mo");
    party.play(ms(1400));
    party.wait_for("Star");
    assert!(!party.is_on_stage());
    party.cx.simulate_input("o");
    assert_eq!(party.searched(), "moo");
    assert_eq!(party.queue(), Vec::<String>::new());
    party.press("escape escape");
    assert!(party.is_on_stage());
}

#[test]
fn a_key_skips_to_the_next_song_on_both_screens() {
    let mut party = Party::new(four_songs());
    // There is nothing to skip.
    party.press(&command("right"));
    assert!(!party.is_on_stage());
    assert!(!party.foot().is_trouble);
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain"]);
    party.press(&command("right"));
    party.wait_for("Star");
    assert!(party.is_on_stage());
    party.press(&command("right"));
    party.wait_for("Rain");
    assert_eq!(party.queue(), Vec::<String>::new());
    // The last one ends.
    party.press(&command("right"));
    assert_eq!(party.song_on(), None);
    assert!(!party.is_on_stage());
}

#[test]
fn a_key_that_is_held_down_takes_one_song_from_the_queue() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain", "Sun"]);
    party.press("tab");
    let hold = |party: &mut Party, name| {
        for is_held in [false, true, true, true] {
            party.cx.simulate_event(KeyDownEvent {
                keystroke: key(&command(name)),
                is_held,
                prefer_character_input: false,
            });
            std::thread::sleep(ms(20));
            party.play(ms(20));
        }
    };
    hold(&mut party, "backspace");
    assert_eq!(party.queue(), ["Rain", "Sun"]);
    hold(&mut party, "right");
    party.wait_for("Rain");
    assert_eq!(party.queue(), ["Sun"]);
}

#[test]
fn the_party_goes_on_after_songs_that_do_not_open() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Moon", "Rain", "Star"]);
    party.press("escape escape");
    break_song(&party.folder, "Moon");
    take_away(&party.folder, "Rain");
    party.play(ms(1400));
    party.wait_for("Star");
    assert!(party.is_on_stage());
    // The broken one is gone. The other one may be back later.
    assert_eq!(party.queue(), ["Rain"]);
    party.press("escape");
    let text = party.notice().unwrap();
    assert!(text.starts_with("Rain: "), "{text}");

    // Nothing opens, so the song that is on goes on.
    party.press(&command("right"));
    party.wait_until(|party| party.foot().busy.is_none());
    party.play(ms(100));
    assert_eq!(party.song_on().as_deref(), Some("Star"));
    party.folder.add_song("Rain", "", 60_000);
    party.press(&command("right"));
    party.wait_for("Rain");
}

#[test]
fn the_queue_ends_when_none_of_its_songs_opens() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Moon", "Rain"]);
    party.press("escape escape");
    take_away(&party.folder, "Moon");
    take_away(&party.folder, "Rain");
    party.play(ms(1400));
    party.wait_until(|party| party.notice().is_some_and(|text| text.starts_with("Rain")));
    party.wait_until(|party| !party.is_on_stage());
    assert_eq!(party.song_on(), None);
    assert_eq!(party.queue(), ["Moon", "Rain"]);
}

#[test]
fn a_song_that_ends_while_another_opens_leaves_the_queue_to_that_one() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Moon"]);
    party.cx.simulate_input("rain");
    // The file is read only when the test lets the app work again.
    let window = party.cx.windows()[0];
    let end = |party: &mut Party| {
        let player = party.player();
        party
            .cx
            .update(|_, cx| player.update(cx, |player, cx| player.stop(cx)));
    };
    party.cx.dispatch_keystroke(window, key(&command("enter")));
    end(&mut party);
    party.wait_for("Rain");
    assert!(party.is_on_stage());
    assert_eq!(party.queue(), ["Moon"]);

    // When it does not open, the queue goes on.
    break_song(&party.folder, "Star");
    party.cx.simulate_input("star");
    party.cx.dispatch_keystroke(window, key(&command("enter")));
    end(&mut party);
    party.wait_for("Moon");
}

#[test]
fn the_queue_comes_back_with_the_song_that_was_cut_off() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain", "Sun"]);
    party.press(&command("right"));
    party.wait_for("Star");
    drop_party(party, |folder| {
        let room = Arc::<Mutex<Room>>::default();
        let mut party = Party::start(folder, None, room.clone());
        party.wait_until(|_| room.lock().unwrap().opened == 1);
        assert_eq!(party.queue(), ["Star", "Rain", "Sun"]);
        assert_eq!(party.song_on(), None);
        let hints = party.foot().hints;
        assert_eq!(hints[..2], [words::SING_QUEUE, words::ADD_TO_QUEUE]);
        party.play(ms(500));
        assert_eq!(party.song_on(), None);

        // Another song now does not lose the first one.
        party.sing("Moon");
        assert_eq!(party.queue(), ["Star", "Rain", "Sun"]);
        party.press(&command("right"));
        party.wait_for("Star");
        assert_eq!(party.queue(), ["Rain", "Sun"]);
    });
}

#[test]
fn a_song_that_waits_without_its_file_shows_its_name_and_can_go() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain"]);
    take_away(&party.folder, "Star");
    party.press("escape");
    party.add_folder();
    assert_eq!(party.titles(), ["Moon", "Rain", "Sun"]);
    assert_eq!(party.queue(), ["Star", "Rain"]);
    party.press("tab");
    party.press(&command("backspace"));
    assert_eq!(party.queue(), ["Rain"]);
}

#[test]
fn a_song_chosen_without_sound_waits_once() {
    let mut party = Party::start(four_songs(), None, Arc::default());
    party.add_folder();
    let text = words::trouble(Trouble::NoSoundFont).thai;
    for _ in 0..3 {
        party.press(&command("enter"));
        party.wait_until(|party| party.notice().as_ref() == Some(&text));
        assert_eq!(party.queue(), ["Moon"]);
    }
    party.use_sound_font();
    party.press(&command("right"));
    party.wait_for("Moon");
}

/// The keys come while the song is still being read, so nothing is there to see yet.
#[test]
fn a_song_that_opens_is_named_and_not_started_again() {
    let mut party = Party::new(four_songs());
    let window = party.cx.windows()[0];
    for name in ["enter", "enter", &command("enter")] {
        party.cx.dispatch_keystroke(window, key(name));
    }
    assert_eq!(party.foot().busy, Some(words::opening("Moon").thai));
    party.wait_for("Moon");
    assert_eq!(party.foot().busy, None);
    assert_eq!(party.queue(), Vec::<String>::new());

    // The first of two is still on its way, so the second one waits.
    party.press(&command("right"));
    party.press("home");
    party.cx.dispatch_keystroke(window, key("enter"));
    party.cx.dispatch_keystroke(window, key("down"));
    party.cx.dispatch_keystroke(window, key("enter"));
    party.wait_for("Moon");
    assert_eq!(party.queue(), ["Rain"]);
}

#[test]
fn a_song_does_not_take_the_screen_from_someone_who_types_again() {
    let mut party = Party::new(four_songs());
    let window = party.cx.windows()[0];
    party.cx.dispatch_keystroke(window, key("enter"));
    party.cx.dispatch_keystroke(window, key("s"));
    party.wait_for("Moon");
    assert!(!party.is_on_stage());
    party.cx.simulate_input("u");
    assert_eq!(party.searched(), "su");
}

#[test]
fn removing_the_song_that_opens_leads_to_the_next_one() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Moon", "Star"]);
    party.press("tab");
    let window = party.cx.windows()[0];
    party.open_next();
    assert_eq!(party.foot().busy, Some(words::opening("Moon").thai));
    party
        .cx
        .dispatch_keystroke(window, key(&command("backspace")));
    party.wait_for("Star");
    assert_eq!(party.queue(), Vec::<String>::new());
}

#[test]
fn a_song_that_finds_the_speaker_gone_starts_with_the_next_one() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.press("space");
    party.play(ms(500));
    // This is another shortcut, and not for us.
    party.press(&command("shift-right"));
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    party.press("escape escape");
    party.room.lock().unwrap().is_lost = true;
    let speakers = party.room.clone();
    let held = speakers.lock().unwrap().opened;
    // The song is read, and finds that the speaker is gone.
    party.press("down");
    party.press(&command("enter"));
    party.wait_until(|party| party.room.lock().unwrap().opened > held);
    party.wait_for("Rain");
    assert!(party.is_on_stage());
    // It took the place of the other one, as it does with a speaker that works.
    assert_eq!(party.queue(), Vec::<String>::new());
}

#[test]
fn a_double_click_sings_the_song_of_the_first_click() {
    let folder = Folder::new();
    folder.add_song("M", "", 60_000);
    folder.add_song("Z", "", 60_000);
    let mut party = Party::new(folder);
    party.cx.run_until_parked_with_frame();
    let row = party.cx.debug_bounds("song 0").unwrap().center();
    party.cx.simulate_click(row, gpui::Modifiers::none());
    // A scan finds a song that goes above it.
    party.folder.add_song("A", "", 60_000);
    party.add_folder();
    party.cx.run_until_parked_with_frame();
    assert_eq!(party.titles(), ["A", "M", "Z"]);
    second_click(&mut party, row);
    party.wait_for("M");
}

#[test]
fn the_queue_works_with_the_mouse() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain", "Sun"]);
    party.cx.run_until_parked_with_frame();
    let row = party.cx.debug_bounds("queued 1").unwrap().center();
    party.cx.simulate_click(row, gpui::Modifiers::none());
    assert!(party.foot().hints.contains(&words::REMOVE));
    second_click(&mut party, row);
    party.wait_for("Rain");
    assert_eq!(party.queue(), ["Star", "Sun"]);
}

fn second_click(party: &mut Party, position: gpui::Point<Pixels>) {
    party.cx.simulate_event(gpui::MouseDownEvent {
        position,
        click_count: 2,
        ..Default::default()
    });
    party.cx.simulate_event(gpui::MouseUpEvent {
        position,
        click_count: 2,
        ..Default::default()
    });
}

#[test]
fn skipped_files_are_listed_with_their_reasons() {
    let folder = two_songs();
    fs::write(folder.songs().join("1001.mid"), "").unwrap();
    break_song(&folder, "Bad");
    let mut party = Party::new(folder);
    let skipped = |party: &mut Party| party.picker(Picker::skipped_files);
    assert_eq!(skipped(&mut party), None);
    party.press(&command("e"));
    let file = |name: &str, code| (name.to_owned(), words::reason(code));
    let files = [
        file("1001.mid", "words-missing"),
        file("Bad.kar", "not-midi"),
    ];
    assert_eq!(skipped(&mut party).unwrap(), files);
    assert_eq!(party.foot().hints, [words::TO_SONGS]);
    // Nothing here can be sung.
    party.press("down enter");
    party.press(&command("enter"));
    assert_eq!(party.foot().busy, None);

    // The list follows the next scan.
    fs::remove_file(party.folder.songs().join("1001.mid")).unwrap();
    party.add_folder();
    assert_eq!(skipped(&mut party).unwrap(), files[1..]);
    party.press("escape");
    assert_eq!(skipped(&mut party), None);
    party.cx.run_until_parked_with_frame();
    let hint = party.cx.debug_bounds("show skipped").unwrap().center();
    party.cx.simulate_click(hint, gpui::Modifiers::none());
    assert!(skipped(&mut party).is_some());
    party.cx.simulate_input("m");
    assert_eq!(skipped(&mut party), None);

    // The last one is a song again.
    party.folder.add_song("Bad", "", 1000);
    party.press(&command("e"));
    party.add_folder();
    party.cx.run_until_parked_with_frame();
    assert_eq!(skipped(&mut party).unwrap(), []);
}

#[test]
fn full_screen_turns_on_and_off_on_both_screens() {
    let mut party = Party::new(two_songs());
    let is_full = |party: &mut Party| {
        party.cx.run_until_parked();
        party.cx.update(|window, _| window.is_fullscreen())
    };
    assert!(!is_full(&mut party));
    party.press(FULL_SCREEN);
    assert!(is_full(&mut party));
    party.sing("Moon");
    assert!(party.is_on_stage() && is_full(&mut party));
    party.press(FULL_SCREEN);
    assert!(party.is_on_stage() && !is_full(&mut party));
}

#[test]
fn nothing_is_said_about_the_sound_before_the_library_is_open() {
    let mut party = Party::open(two_songs(), None, Arc::default());
    let has_library = party.has_library();
    assert_eq!(party.foot().said.is_some(), has_library);
    party.wait_until(Party::has_library);
    let text = Some(words::trouble(Trouble::NoSoundFont).thai);
    assert_eq!(party.foot().said, text);
    // With nothing to skip, there is nothing new to say either.
    party.press(&command("right"));
    assert_eq!(party.foot().said, text);
}

#[test]
fn a_chosen_song_that_does_not_open_leaves_the_others_waiting() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.add_to_queue(&["Star", "Rain"]);
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        // A scan that is late would find the song that breaks now.
        party.wait_until(|party| {
            party.picker(|picker| picker.scans_finished) == 1 && !party.foot().is_trouble
        });
        break_song(&party.folder, "Sun");
        party.cx.simulate_input("sun");
        party.press(&command("enter"));
        party.wait_until(|party| party.foot().is_trouble);
        assert_eq!(party.foot().busy, None);
        // The same for one from the queue.
        break_song(&party.folder, "Star");
        party.press("tab down enter");
        party.wait_until(|party| party.queue() == ["Moon", "Rain"]);
        assert_eq!(party.foot().busy, None);
        assert_eq!(party.song_on(), None);
    });
}

#[test]
fn without_sound_a_chosen_song_goes_before_the_others() {
    let mut party = Party::start(four_songs(), None, Arc::default());
    party.add_folder();
    party.add_to_queue(&["Moon", "Star"]);
    party.cx.simulate_input("rain");
    party.press(&command("enter"));
    party.wait_until(|party| party.queue().len() == 3);
    assert_eq!(party.queue(), ["Rain", "Moon", "Star"]);
}

#[test]
fn enter_on_the_next_song_while_it_opens_leaves_the_picker() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Moon"]);
    let window = party.cx.windows()[0];
    party.cx.simulate_input("moon");
    party.open_next();
    party.cx.dispatch_keystroke(window, key("enter"));
    party.wait_for("Moon");
    assert!(!party.is_on_stage());
    assert_eq!(party.queue(), Vec::<String>::new());
}

#[test]
fn a_damaged_library_is_told_as_trouble() {
    let folder = two_songs();
    let data = folder.0.join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("library.db"), "not a database ".repeat(100)).unwrap();
    let mut party = Party::start(folder, None, Arc::default());
    party.wait_until(|party| party.notice().is_some());
    let text = words::news(&News::DatabaseReplaced(PathBuf::new())).thai;
    assert_eq!(party.notice(), Some(text));
    assert!(party.foot().is_trouble);
    assert_eq!(party.logged(), [Event::LibraryReplaced]);
}

#[test]
fn the_foot_offers_more_while_there_is_room() {
    let folder = four_songs();
    fs::write(folder.songs().join("1001.mid"), "").unwrap();
    let mut party = Party::new(folder);
    let offers = |party: &mut Party| {
        party.cx.run_until_parked_with_frame();
        ["add folder", "show skipped"].map(|name| party.cx.debug_bounds(name).is_some())
    };
    assert_eq!(offers(&mut party), [true, true]);
    party.sing("Moon");
    party.press("escape escape");
    assert_eq!(offers(&mut party), [false, false]);
    // The news of a scan has a number of skipped files.
    party.add_folder();
    assert_eq!(offers(&mut party), [false, true]);
    party.add_to_queue(&["Star"]);
    party.press("escape");
    party.add_folder();
    party.press("tab");
    assert_eq!(offers(&mut party), [false, false]);
    party.press("tab");
    assert_eq!(offers(&mut party), [false, true]);
    party.room.lock().unwrap().is_lost = true;
    party.play(ms(300));
    assert!(party.foot().is_trouble);
    assert_eq!(offers(&mut party), [false, false]);
}

#[test]
fn esc_leaves_the_skipped_files_for_the_songs_while_one_plays() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press("escape escape");
    party.press(&command("e"));
    party.press("escape");
    assert!(!party.is_on_stage());
    assert_eq!(party.picker(Picker::skipped_files), None);
}

/// The window as it is drawn.
struct Picture {
    image: gpui::BgraImage,
    scale: f32,
}

const ACCENT: [u8; 3] = [0x24, 0xB2, 0xFF];
const DANGER: [u8; 3] = [0x69, 0x63, 0xFF];
const TEXT: [u8; 3] = [0xFF, 0xF3, 0xF5];
const MUTED: [u8; 3] = [0xB8, 0xA0, 0xA3];
const SURFACE: [u8; 3] = [0x22, 0x17, 0x17];
const BACKGROUND: [u8; 3] = [0x12, 0x0B, 0x0B];

impl Picture {
    /// For each row of pixels in a part of the window, the places from its left that have a colour.
    fn places(&self, part: Bounds<Pixels>, color: [u8; 3]) -> Vec<Vec<usize>> {
        let at = |length: Pixels| (length / px(1.) * self.scale).round() as usize;
        let width = self.image.size().width.0 as usize;
        let rows = self.image.pixels().chunks(width);
        let rows = rows.skip(at(part.top())).take(at(part.size.height));
        let (left, right) = (at(part.left()), at(part.right()).min(width));
        rows.map(|row| {
            let row = row[left..right].iter().enumerate();
            row.filter(|(_, bgra)| bgra[..3] == color)
                .map(|(place, _)| place)
                .collect()
        })
        .collect()
    }

    fn count(&self, part: Bounds<Pixels>, color: [u8; 3]) -> usize {
        self.places(part, color).iter().map(Vec::len).sum()
    }
}

/// A party that is drawn, at the smallest size of the window.
fn drawn_party(folder: Folder) -> (Party, OffScreenApp) {
    drawn_party_in(folder, Arc::default())
}

fn drawn_party_in(folder: Folder, room: Arc<Mutex<Room>>) -> (Party, OffScreenApp) {
    let screen = OffScreenApp::new();
    let mut party = Party::open_in(&screen, folder, None, room);
    party.wait_until(Party::has_library);
    party.cx.simulate_resize(size(px(960.), px(600.)));
    (party, screen)
}

fn picture(party: &mut Party, screen: &mut OffScreenApp) -> Picture {
    party.cx.run_until_parked();
    let window = party.cx.windows()[0];
    let image = screen.capture_screenshot(window).expect("a picture");
    let scale = image.size().width.0 as f32 / 960.;
    Picture { image, scale }
}

#[test]
fn the_picker_shows_the_songs_and_the_one_that_is_on() {
    let (mut party, mut screen) = drawn_party(two_songs());
    let title = party.cx.window_title();
    assert_eq!(title.as_deref(), Some("Qaraoke"));
    let shown = picture(&mut party, &mut screen);
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    // Without a SoundFont, there is a sentence in the colour of trouble, and nothing to sing.
    let foot = part(&mut party, "foot");
    assert!(shown.count(foot, DANGER) > 0);
    assert_eq!(shown.count(foot, TEXT), 0);

    party.use_sound_font();
    party.add_folder();
    party.sing("Moon");
    party.play(ms(15_000));
    party.press("escape escape");
    let shown = picture(&mut party, &mut screen);

    // Sizes come from the size of the text, which is a part of the height.
    let text_size = theme::text_size(size(px(960.), px(600.)));
    let height = |party: &mut Party, name| part(party, name).size.height / text_size;
    let is_close = |a: f32, b: f32| assert!((a - b).abs() < 0.1, "{a} and not {b}");
    is_close(height(&mut party, "search"), 2. + 1.5 * 1.5);
    is_close(height(&mut party, "song 0"), 1.5 + 0.5);
    is_close(height(&mut party, "foot"), 1.5 + 1.);
    is_close(
        height(&mut party, "song on"),
        1.5 + 0.5 + px(4.) / text_size,
    );
    let search = part(&mut party, "search");
    let first = part(&mut party, "song 0");
    // The names of the lists are between the two, with half a line of space on each side.
    is_close((first.top() - search.bottom()) / text_size, 0.5 + 1.5 + 0.5);

    let foot = part(&mut party, "foot");
    assert!(shown.count(foot, TEXT) > 0);
    // Moon is selected, and Sun is not.
    let second = part(&mut party, "song 1");
    let pixels = |part: Bounds<Pixels>| {
        ((part.size.width / px(1.)) * (part.size.height / px(1.)) * shown.scale.powi(2)) as usize
    };
    assert!(shown.count(first, ACCENT) > pixels(first) * 8 / 10);
    assert!(shown.count(first, BACKGROUND) > 0);
    assert_eq!(shown.count(second, ACCENT), 0);
    assert!(shown.count(second, TEXT) > 0);

    // A quarter of the song is over.
    let bar = part(&mut party, "song on");
    assert!(shown.count(bar, SURFACE) > pixels(bar) * 8 / 10);
    let progress = shown.places(bar, ACCENT)[1].len() as f32 / shown.scale;
    is_close(progress / 960., 0.25);
}

#[test]
fn the_list_with_the_keys_has_the_bright_row() {
    let folder = four_songs();
    fs::write(folder.songs().join("1001.mid"), "").unwrap();
    fs::write(folder.songs().join("1002.mid"), "").unwrap();
    let (mut party, mut screen) = drawn_party(folder);
    party.use_sound_font();
    party.add_folder();
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let shown = picture(&mut party, &mut screen);
    let queue = part(&mut party, "queue");
    // The heading, and the sentence below it.
    let rows = shown.places(queue, MUTED);
    assert!(rows[rows.len() / 8..].iter().any(|row| !row.is_empty()));

    party.sing("Moon");
    party.add_to_queue(&["Star"]);
    party.press("escape");
    let shown = picture(&mut party, &mut screen);
    let only = part(&mut party, "queued 0");
    assert!(shown.count(only, TEXT) > 0);
    // Half a line of space, the heading, and its own space.
    let text_size = theme::text_size(size(px(960.), px(600.)));
    let top = (only.top() - queue.top()) / text_size;
    assert!((top - 2.5).abs() < 0.1, "{top}");
    // The first one is number 1, which has one stroke where a 0 has two.
    let numbers = shown.places(only, MUTED);
    let strokes = numbers[numbers.len() / 2].chunk_by(|a, b| a + 1 == *b);
    assert_eq!(strokes.count(), 1);

    party.add_to_queue(&["Rain"]);
    party.press("escape");
    let has_accent = |party: &mut Party, screen: &mut OffScreenApp, names: [&'static str; 3]| {
        let shown = picture(party, screen);
        names.map(|name| shown.count(part(party, name), ACCENT) > 0)
    };
    let names = ["song 0", "queued 0", "queued 1"];
    let bright = has_accent(&mut party, &mut screen, names);
    assert_eq!(bright, [true, false, false]);
    party.press("tab down");
    let bright = has_accent(&mut party, &mut screen, names);
    assert_eq!(bright, [false, false, true]);
    party.press(&command("e"));
    let names = ["skipped 0", "skipped 1", "queued 1"];
    let bright = has_accent(&mut party, &mut screen, names);
    assert_eq!(bright, [true, false, false]);
}

#[test]
fn a_song_that_is_away_is_less_bright() {
    let folder = two_songs();
    drop_party(Party::new(folder), |folder| {
        fs::rename(folder.songs(), folder.0.join("away")).unwrap();
        let (mut party, mut screen) = drawn_party(folder);
        party.wait_until(|party| party.picker(Picker::are_all_away));
        let shown = picture(&mut party, &mut screen);
        let second = party.cx.debug_bounds("song 1").unwrap();
        assert_eq!(shown.count(second, TEXT), 0);
        assert_eq!(party.titles(), ["Moon", "Sun"]);
    });
}

/// The places of the text and of the cursor, which has the only full column of its colour.
fn search_places(party: &mut Party, screen: &mut OffScreenApp) -> (Vec<Vec<usize>>, Vec<usize>) {
    let shown = picture(party, screen);
    let search = party.cx.debug_bounds("search").unwrap();
    let cursor = shown.places(search, ACCENT);
    let middle = cursor[cursor.len() / 2].clone();
    (shown.places(search, TEXT), middle)
}

fn right_end(text: &[Vec<usize>]) -> usize {
    *text.iter().flatten().max().unwrap()
}

/// The longest line without a break. Letters have none as long as an underline.
fn longest_line(text: &[Vec<usize>]) -> usize {
    let lines = text.iter().flat_map(|row| row.chunk_by(|a, b| a + 1 == *b));
    lines.map(<[usize]>::len).max().unwrap_or(0)
}

#[test]
fn the_search_text_is_drawn_with_its_cursor_and_what_is_composed() {
    let (mut party, mut screen) = drawn_party(Folder::new());
    let (text, start) = search_places(&mut party, &mut screen);
    assert!(text.iter().all(Vec::is_empty), "the hint is less bright");
    assert!(!start.is_empty() && start.len() < 10, "{start:?}");
    // The hint starts a little behind the cursor and has no line below it.
    let shown = picture(&mut party, &mut screen);
    let search = party.cx.debug_bounds("search").unwrap();
    let hint = shown.places(search, MUTED);
    let hint_start = hint.iter().flatten().min().unwrap();
    let gap = hint_start - start.last().unwrap();
    assert!(gap > start.len(), "{gap}");
    assert!(longest_line(&hint) < (right_end(&hint) - hint_start) / 10);

    party.cx.simulate_input("oooo");
    let (text, cursor) = search_places(&mut party, &mut screen);
    let word = right_end(&text) - start[0];
    let distance = cursor[0].abs_diff(right_end(&text));
    assert!(distance < word / 4, "{distance} of {word}");
    assert_eq!(cursor.len(), start.len());
    let letter = longest_line(&text);
    party.press("left left");
    let (_, cursor) = search_places(&mut party, &mut screen);
    assert!((cursor[0] - start[0]).abs_diff(word / 2) < word / 8);

    // Only the composed part has a line below it.
    let search = party.cx.read(|cx| party.window.read(cx).search.clone());
    party.cx.update(|window, cx| {
        search.update(cx, |search, cx| {
            search.replace_and_mark_text_in_range(Some(1..3), "oo", None, window, cx);
        });
    });
    let (text, _) = search_places(&mut party, &mut screen);
    let line = longest_line(&text);
    assert!(line > letter * 2 && line < word * 3 / 4, "{line} of {word}");

    // A long text moves, so that its end and the cursor are there to see.
    party.press("escape");
    party.cx.simulate_input(&"o".repeat(150));
    let (text, cursor) = search_places(&mut party, &mut screen);
    // The right end of the box is left to the countdown.
    let bounds = party.cx.debug_bounds("search").unwrap();
    let space = countdown::corner(size(px(960.), px(600.)));
    let scale = picture(&mut party, &mut screen).scale;
    let width = ((bounds.size.width - space) / px(1.) * scale) as usize;
    let end = *cursor.last().unwrap() + 1;
    assert!(end.abs_diff(width) <= 2, "{end} of {width}");
    // The window of an input method goes there too.
    let last = party.cx.update(|window, cx| {
        search.update(cx, |search, cx| {
            search.bounds_for_range(149..150, bounds, window, cx)
        })
    });
    assert!(last.unwrap().right() <= bounds.right());
    let text_end = right_end(&text);
    assert!(text_end <= cursor[0] + 2, "{text_end} {cursor:?}");
}

#[test]
fn selected_text_has_another_background() {
    let (mut party, mut screen) = drawn_party(Folder::new());
    party.cx.simulate_input("oooo");
    let plain = picture(&mut party, &mut screen);
    let search = party.cx.debug_bounds("search").unwrap();
    let before = plain.count(search, SURFACE);
    party.press("shift-left shift-left");
    let shown = picture(&mut party, &mut screen);
    let two = before - shown.count(search, SURFACE);
    party.press("shift-home");
    let shown = picture(&mut party, &mut screen);
    let four = before - shown.count(search, SURFACE);
    assert!(two > 0 && four.abs_diff(two * 2) < two / 4, "{two} {four}");
}

/// Whether the speaker makes a sound now. Nothing else in the app goes on in that time.
fn hears(party: &Party) -> bool {
    let mut room = party.room.lock().unwrap();
    let now = room.now;
    let mut samples = [0.0; RATE as usize / 50 * 2];
    if let Some(renderer) = &mut room.renderer {
        renderer.render(&mut samples, 2, now);
    }
    samples.iter().any(|sample| *sample != 0.0)
}

#[test]
fn space_and_enter_make_no_sound_while_the_next_song_opens() {
    let mut party = Party::new(two_songs());
    for name in ["space", "enter"] {
        party.sing("Sun");
        party.add_to_queue(&["Moon"]);
        party.press("escape escape");
        assert!(party.is_on_stage());
        let window = party.cx.windows()[0];
        party.open_next();
        assert_eq!(party.foot().busy, Some(words::opening("Moon").thai));
        party.cx.dispatch_keystroke(window, key(name));
        assert!(!hears(&party), "{name}");
        party.wait_for("Moon");
        assert!(party.is_on_stage() && hears(&party), "{name}");
    }
}

#[test]
fn space_and_enter_do_not_stop_a_song_that_waits_for_the_speaker() {
    let mut party = Party::new(two_songs());
    for name in ["space", "enter"] {
        party.sing("Sun");
        party.add_to_queue(&["Moon"]);
        party.press("escape escape");
        // The speaker goes while the next song is read, so that one opens it again.
        let window = party.cx.windows()[0];
        party.open_next();
        party.use_sound_font();
        party.cx.dispatch_keystroke(window, key(name));
        assert_eq!(party.foot().said, None, "{name}");
        party.wait_for("Moon");
        assert_eq!(party.notice(), None, "{name}");
        assert!(party.is_on_stage() && hears(&party), "{name}");
    }
}

/// How the notes of [`add_band`] sound in their own key, in hertz: the one that is held, the ones
/// between the words, and the melody.
const HELD: f32 = 250.;
const BETWEEN: f32 = 500.;
const MELODY: f32 = 1000.;

/// A song of 20 seconds with a melody on channel 5 that goes with its words.
fn add_band(folder: &Folder, title: &str) {
    let title_event = [
        &[0xFF, 1, title.len() as u8 + 2, b'@', b'T'][..],
        title.as_bytes(),
    ]
    .concat();
    let mut events: Vec<(u32, &[u8])> = vec![
        (0, &title_event),
        (0, &[0x90, 59, 100]),
        (20_000, &[0x80, 59, 0]),
        (20_000, &[0xFF, 0x2F, 0]),
    ];
    for beat in (500..19_500).step_by(500) {
        events.extend([
            (beat, &[0xFF, 1, 3, b'l', b'a', b' '][..]),
            (beat, &[0x94, 83, 100]),
            (beat + 400, &[0x84, 83, 0]),
            (beat + 250, &[0x91, 71, 100]),
            (beat + 450, &[0x81, 71, 0]),
        ]);
    }
    let path = folder.songs().join(title).with_extension("kar");
    fs::write(path, midi(&events)).unwrap();
}

fn band() -> Folder {
    let folder = Folder::new();
    add_band(&folder, "Band");
    folder.add_song("Moon", "", 60_000);
    folder
}

/// Whether each of these notes, in hertz, is in the next half second.
fn hears_notes<const N: usize>(party: &mut Party, notes: [f32; N]) -> [bool; N] {
    let heard = party.listen(ms(500));
    notes.map(|hertz| {
        let turn = hertz / RATE as f32 * std::f32::consts::TAU;
        let (mut x, mut y) = (0., 0.);
        for (at, sample) in heard.iter().enumerate() {
            let (sin, cos) = (turn * at as f32).sin_cos();
            (x, y) = (x + sample * cos, y + sample * sin);
        }
        x.hypot(y) / heard.len() as f32 > 0.01
    })
}

impl Party {
    /// The value at the top of the stage.
    fn value(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let stage = window.read(cx).stage.as_ref()?;
            stage.read(cx).value(cx)
        })
    }

    /// The choices on the page of the song, or `None` when it is not open.
    fn choices(&mut self) -> Option<Vec<String>> {
        let window = self.window.clone();
        self.cx
            .read(|cx| Some(window.read(cx).song_page.as_ref()?.read(cx).rows(cx)))
    }

    fn has_failed(&mut self) -> bool {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let page = window.read(cx).song_page.as_ref();
            page.is_some_and(|page| page.read(cx).has_failed())
        })
    }

    fn first_words(&mut self) -> Option<String> {
        let player = self.player();
        self.cx.read(|cx| {
            let song = player.read(cx).song()?;
            Some(song.lyrics[0].text().to_owned())
        })
    }

    /// Presses keys without giving anything in the background time to happen.
    fn press_at_once(&mut self, keys: &[&str]) {
        let window = self.cx.windows()[0];
        for name in keys {
            self.cx.dispatch_keystroke(window, key(name));
        }
    }
}

#[test]
fn up_and_down_change_the_key() {
    let mut party = Party::new(band());
    party.sing("Band");
    party.play(ms(500));
    assert_eq!(hears_notes(&mut party, [MELODY, 1122.5]), [true, false]);
    party.press("up up");
    assert_eq!(party.value().as_deref(), Some("คีย์ +2"));
    // A note that is on keeps its key.
    party.play(ms(500));
    assert_eq!(hears_notes(&mut party, [MELODY, 1122.5]), [false, true]);
    party.press("down down");
    assert_eq!(party.value().as_deref(), Some("คีย์ 0"));
    for (name, text) in [("down", "คีย์ -12"), ("up", "คีย์ +12")] {
        (0..30).for_each(|_| party.press(name));
        assert_eq!(party.value().as_deref(), Some(text));
    }
    // One press leaves the end again.
    party.press("down");
    assert_eq!(party.value().as_deref(), Some("คีย์ +11"));
}

#[test]
fn shift_left_and_right_change_the_speed() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press("shift-right");
    assert_eq!(party.value().as_deref(), Some("ความเร็ว 105%"));
    let before = party.position();
    party.play(ms(1000));
    assert_eq!(party.position() - before, ms(1050));
    for (name, text) in [
        ("shift-left", "ความเร็ว 50%"),
        ("shift-right", "ความเร็ว 150%"),
    ] {
        (0..30).for_each(|_| party.press(name));
        assert_eq!(party.value().as_deref(), Some(text));
    }
    party.press("shift-left");
    assert_eq!(party.value().as_deref(), Some("ความเร็ว 145%"));
}

#[test]
fn a_new_value_shows_for_two_seconds() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press("space up");
    party.play(ms(1500));
    // Each value has two seconds of its own.
    party.press("up");
    party.play(ms(1900));
    assert_eq!(party.value().as_deref(), Some("คีย์ +2"));
    party.play(ms(100));
    assert_eq!(party.value(), None);
}

#[test]
fn left_and_right_go_five_seconds_also_while_paused() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(1990));
    // The second press comes before the speaker has heard of the first.
    party.press("right right");
    assert_eq!(party.position(), ms(12_000));
    assert_eq!(party.value().as_deref(), Some("0:12 / 1:00"));
    party.play(ms(500));
    assert_eq!(party.position(), ms(12_500));
    party.press("left left left");
    assert_eq!(party.position(), ms(0));

    party.press("space right");
    assert_eq!(party.value().as_deref(), Some("หยุดอยู่ 0:05 / 1:00"));
    party.play(ms(500));
    assert_eq!(party.position(), ms(5000));
    party.press("space");
    party.play(ms(500));
    assert_eq!(party.position(), ms(5500));

    // Past the end, the song is over.
    (0..12).for_each(|_| party.press("right"));
    party.play(ms(500));
    assert_eq!(party.song_on(), None);
}

/// The speaker is at the end a moment before the app looks.
#[test]
fn going_back_at_the_very_end_plays_on() {
    let mut party = Party::new(two_songs());
    party.sing("Sun");
    party.play(ms(1900));
    let _ = (0..20).filter(|_| hears(&party)).count();
    party.press_at_once(&["left"]);
    party.play(ms(500));
    assert_eq!(party.song_on().as_deref(), Some("Sun"));
    assert_eq!(party.position(), ms(500));
    assert!(hears(&party));
}

#[test]
fn tab_turns_the_guide_melody_off_and_on() {
    let mut party = Party::new(band());
    party.sing("Band");
    party.play(ms(500));
    let notes = [HELD, BETWEEN, MELODY];
    assert_eq!(hears_notes(&mut party, notes), [true, true, true]);
    party.press("tab");
    assert_eq!(party.value().as_deref(), Some("เสียงนำ ปิด"));
    party.play(ms(500));
    assert_eq!(hears_notes(&mut party, notes), [true, true, false]);
    party.press("tab");
    assert_eq!(party.value().as_deref(), Some("เสียงนำ เปิด"));
    party.play(ms(500));
    assert_eq!(hears_notes(&mut party, notes), [true, true, true]);
}

#[test]
fn tab_that_is_held_down_turns_the_guide_melody_once() {
    let mut party = Party::new(band());
    party.sing("Band");
    // On the stage, then on the page of the song.
    for keys_to_get_there in [None, Some(command("i"))] {
        if let Some(keys) = keys_to_get_there {
            party.press(&keys);
        }
        party.hold_down("tab");
        party.play(ms(500));
        assert_eq!(hears_notes(&mut party, [MELODY]), [false]);
        party.hold_down("tab");
        party.play(ms(500));
        assert_eq!(hears_notes(&mut party, [MELODY]), [true]);
    }
    // With Shift it is another key.
    party.press("shift-tab");
    party.play(ms(500));
    assert_eq!(hears_notes(&mut party, [MELODY]), [true]);
}

#[test]
fn a_song_without_a_guide_melody_says_how_to_pick_one() {
    let mut party = Party::new(band());
    party.sing("Moon");
    party.press("tab");
    assert_eq!(party.value(), Some(words::no_guide().thai));
    party.press(&command("i"));
    let rows = party.choices().unwrap();
    assert_eq!(rows[3..], ["* อัตโนมัติ (ไม่พบ)", "ช่อง 1"]);
    // Nothing was turned off, so the channel that is picked is still heard.
    party.press("down down down down enter escape");
    let its_note = [264.9];
    assert_eq!(hears_notes(&mut party, its_note), [true]);
    party.press("tab");
    assert_eq!(party.value().as_deref(), Some("เสียงนำ ปิด"));
    party.play(ms(500));
    assert_eq!(hears_notes(&mut party, its_note), [false]);
}

#[test]
fn another_channel_can_be_the_guide_melody() {
    let mut party = Party::new(band());
    party.sing("Band");
    party.press("tab");
    party.press(&command("i"));
    let all = [
        "* อัตโนมัติ",
        "UTF-8",
        "Windows-874",
        "* อัตโนมัติ (ช่อง 5)",
        "ช่อง 1",
        "ช่อง 2",
        "ช่อง 5",
    ];
    assert_eq!(party.choices().unwrap(), all);
    assert!(!party.has_failed());
    party.press("down down down down down enter");
    let rows = party.choices().unwrap();
    assert_eq!([&rows[3], &rows[5]], ["อัตโนมัติ (ช่อง 5)", "* ช่อง 2"]);
    party.play(ms(500));
    let notes = [HELD, BETWEEN, MELODY];
    assert_eq!(hears_notes(&mut party, notes), [true, false, true]);
    // Back to the guess, and the keys of the page work like the ones of the stage.
    party.press("up up enter tab");
    party.play(ms(500));
    assert_eq!(hears_notes(&mut party, notes), [true, true, true]);
    party.press("space");
    let position = party.position();
    party.play(ms(500));
    assert_eq!(party.position(), position);
    party.press(&command("i"));
    assert_eq!((party.choices(), party.is_on_stage()), (None, true));
    party.press(&command("i"));
    party.cx.simulate_input("m");
    assert_eq!((party.choices(), party.is_on_stage()), (None, false));
}

#[test]
fn the_colour_follows_the_guide_melody_that_is_chosen() {
    let mut party = Party::new(band());
    party.sing("Band");
    party.press("tab");
    // The note of the melody starts with "la" and is 400 long. In channel 2 there is one 250 later.
    let colour = |party: &mut Party| {
        let window = party.window.clone();
        party.cx.read(|cx| {
            let stage = window.read(cx).stage.as_ref().unwrap().read(cx);
            let word = &stage.lyrics()[0].characters()[..2];
            word[1].reached - word[0].reached
        })
    };
    assert_eq!(colour(&mut party), ms(200));
    party.press(&command("i"));
    party.press("down down down down down enter");
    assert_eq!(colour(&mut party), ms(250));
    party.press("up up enter");
    assert_eq!(colour(&mut party), ms(200));
}

#[test]
fn the_page_of_a_song_goes_with_its_song() {
    let mut party = Party::new(four_songs());
    party.sing("Sun");
    party.add_to_queue(&["Moon"]);
    party.press("escape escape");
    party.press(&command("i"));
    assert!(party.choices().is_some());
    // The next one starts by itself.
    party.play(ms(2500));
    party.wait_for("Moon");
    assert_eq!((party.choices(), party.is_on_stage()), (None, true));

    party.add_to_queue(&["Rain"]);
    party.press("escape escape");
    party.press(&command("i"));
    party.press(&command("right"));
    party.wait_for("Rain");
    assert_eq!((party.choices(), party.is_on_stage()), (None, true));
    party.press(&command("i"));
    party.press(&command("right"));
    assert_eq!((party.choices(), party.is_on_stage()), (None, false));
}

#[test]
fn a_stage_without_a_song_changes_nothing() {
    let mut party = Party::new(two_songs());
    party.sing("Sun");
    party.add_to_queue(&["Moon"]);
    party.press("escape escape");
    let player = party.player();
    party
        .cx
        .update(|_, cx| player.update(cx, |player, cx| player.stop(cx)));
    let page = command("i");
    party.press_at_once(&["up", "shift-right", "tab", "left", "right", &page]);
    assert_eq!((party.value(), party.choices()), (None, None));
    party.wait_for("Moon");
    assert_eq!(party.position(), ms(10));
    party.press("up");
    assert_eq!(party.value().as_deref(), Some("คีย์ +1"));
}

/// Sings a song again and gives how fast it goes, whether the melody is there, and whether it is in
/// its own key.
fn sung_again(party: &mut Party, title: &str) -> (Duration, [bool; 2]) {
    party.wait_for(title);
    party.play(ms(990));
    let position = party.position();
    let notes = hears_notes(party, [HELD, HELD * 1.122_46]);
    (position, notes)
}

#[test]
fn what_was_changed_is_there_the_next_time() {
    let folder = band();
    // The held note starts in the key that the song has at its start.
    let changed = (ms(1100), [false, true]);
    let mut party = Party::new(folder);
    party.sing("Band");
    party.press("up up shift-right shift-right");
    // Chosen again while it is on.
    party.press("escape");
    party.press(&command("enter"));
    party.wait_until(|party| party.position() < ms(10) && party.is_on_stage());
    assert_eq!(sung_again(&mut party, "Band"), changed);

    party.sing("Moon");
    party.play(ms(1000));
    assert_eq!(party.position(), ms(1010));
    // From the queue.
    party.add_to_queue(&["Band"]);
    party.press(&command("right"));
    assert_eq!(sung_again(&mut party, "Band"), changed);
    party.press("tab");
    party.press(&command("i"));
    party.press("down down down down down enter");
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        party.press(&command("right"));
        assert_eq!(sung_again(&mut party, "Band"), changed);
        let up = 1.122_46;
        let notes = hears_notes(&mut party, [BETWEEN * up, MELODY * up]);
        assert_eq!(notes, [false, true]);
    });
}

#[test]
fn a_change_while_the_song_opens_again_is_not_lost() {
    let mut party = Party::new(band());
    party.sing("Band");
    party.press("escape");
    party.press_at_once(&[&command("enter"), "escape", "escape", "up", "up"]);
    assert_eq!(party.value().as_deref(), Some("คีย์ +2"));
    party.wait_until(|party| party.position() == ms(0));
    let (_, notes) = sung_again(&mut party, "Band");
    assert_eq!(notes, [false, true]);
}

/// Words that a guess takes for UTF-8, as Windows-874: เธก, and not ม.
const THREE_LETTERS: &[u8] = b"\xE0\xB8\xA1";

fn add_song_with_words(folder: &Folder, name: &str, words: &[u8]) {
    let words = [&[0xFF, 1, words.len() as u8], words].concat();
    let song = midi(&[
        (0, &[0x90, 60, 100]),
        (500, &words),
        (60_000, &[0x80, 60, 0]),
        (60_000, &[0xFF, 0x2F, 0]),
    ]);
    fs::write(folder.songs().join(name), song).unwrap();
}

#[test]
fn another_encoding_gives_the_song_its_words_and_the_sound_goes_on() {
    let folder = Folder::new();
    add_song_with_words(&folder, "Thai.kar", THREE_LETTERS);
    folder.add_song("Moon", "", 60_000);
    let mut party = Party::new(folder);
    party.sing("Thai");
    party.play(ms(990));
    assert_eq!(party.first_words().as_deref(), Some("ม"));
    party.press(&command("i"));
    party.press("down down enter");
    party.wait_until(|party| party.first_words().as_deref() == Some("เธก"));
    let rows = party.choices().unwrap();
    assert_eq!(rows[..3], ["อัตโนมัติ", "UTF-8", "* Windows-874"]);
    assert_eq!(party.position(), ms(1000));
    party.play(ms(500));
    assert_eq!(party.position(), ms(1500));
    assert!(hears(&party) && !party.has_failed());

    // The stage has the new words too, and they are there the next time.
    let stage = |party: &mut Party| {
        let window = party.window.clone();
        party.cx.read(|cx| {
            let stage = window.read(cx).stage.as_ref().unwrap();
            stage.read(cx).first_words().to_owned()
        })
    };
    assert_eq!(stage(&mut party), "เธก");
    party.sing("Moon");
    party.sing("Thai");
    assert_eq!(stage(&mut party), "เธก");
}

#[test]
fn only_the_encoding_that_was_chosen_last_counts_and_other_changes_stay() {
    let folder = Folder::new();
    add_song_with_words(&folder, "Thai.kar", THREE_LETTERS);
    folder.add_song("Moon", "", 60_000);
    let mut party = Party::new(folder);
    party.sing("Thai");
    party.press(&command("i"));
    // Back to the one in use, before the other one was read.
    party.press("down down");
    party.press_at_once(&["enter", "up", "up", "enter"]);
    party.play(ms(100));
    assert_eq!(party.first_words().as_deref(), Some("ม"));
    assert_eq!(party.choices().unwrap()[0], "* อัตโนมัติ");

    // While it is read, the key changes, and then another song comes.
    party.press("down down");
    party.press_at_once(&["enter", "escape", "up"]);
    party.sing("Moon");
    assert_eq!(party.first_words().as_deref(), Some("la Moon"));
    party.sing("Thai");
    assert_eq!(party.first_words().as_deref(), Some("เธก"));
    party.press("up");
    assert_eq!(party.value().as_deref(), Some("คีย์ +2"));
}

/// The words come while the song is on its way to the stage once more.
#[test]
fn a_song_that_opens_again_has_the_encoding_that_was_chosen_meanwhile() {
    let folder = Folder::new();
    add_song_with_words(&folder, "Thai.kar", THREE_LETTERS);
    let mut party = Party::new(folder);
    party.sing("Thai");
    party.play(ms(990));
    party.press(&command("i"));
    party.press("down down");
    party.press_at_once(&["enter", "escape", "escape", &command("enter")]);
    party.wait_until(|party| party.position() == ms(0));
    party.play(ms(100));
    assert_eq!(party.first_words().as_deref(), Some("เธก"));
}

/// The times of an NCN song belong to its letters, so with three times as many it cannot be read.
#[test]
fn an_encoding_that_does_not_fit_leaves_the_song_as_it_is() {
    let folder = Folder::new();
    let song = midi(&[
        (0, &[0x90, 60, 100]),
        (60_000, &[0x80, 60, 0]),
        (60_000, &[0xFF, 0x2F, 0]),
    ]);
    let numbers = (0..11).flat_map(|number: u16| number.to_le_bytes());
    let times = numbers.chain([0xFF]).collect();
    let words = "ดาว\r\n\r\n\r\n\r\nกกกกกกกกกก\r\n".as_bytes().to_vec();
    for (kind, bytes) in [("mid", song), ("lyr", words), ("cur", times)] {
        fs::write(folder.songs().join("1001").with_extension(kind), bytes).unwrap();
    }
    let mut party = Party::new(folder);
    party.press("enter");
    party.wait_for("ดาว");
    party.press(&command("i"));
    party.press("down down enter");
    party.wait_until(Party::has_failed);
    assert_eq!(party.first_words().as_deref(), Some("กกกกกกกกกก"));
    assert_eq!(party.choices().unwrap()[0], "* อัตโนมัติ");
    // Another choice, and the message is gone. This one is read again by the library.
    party.press("up enter");
    party.wait_until(|party| party.choices().unwrap()[1] == "* UTF-8");
    assert!(!party.has_failed());
    party.press("escape escape");
    party.press(&command("o"));
    let songs = party.folder.songs();
    party
        .cx
        .platform()
        .simulate_path_prompt_response(|_| Some(vec![songs]));
    party.wait_until(|party| party.notice().is_some());
    assert_eq!(party.titles(), ["ดาว"]);
}

#[test]
fn the_page_of_a_song_is_drawn() {
    let (mut party, mut screen) = drawn_party(band());
    party.use_sound_font();
    party.add_folder();
    party.sing("Band");
    party.press(&command("i"));
    party.press("down");
    let shown = picture(&mut party, &mut screen);
    let part = |party: &mut Party, name| party.cx.debug_bounds(name).unwrap();
    let rows = ["choice 0", "choice 1", "choice 2"].map(|name| part(&mut party, name));
    assert_eq!(
        rows.map(|row| shown.count(row, ACCENT) > 0),
        [false, true, false]
    );
    // The first one has a heading and is in use. The last one has nothing but its name.
    let has_muted = |row| shown.count(row, MUTED) > 0;
    assert_eq!([rows[0], rows[2]].map(has_muted), [true, false]);
    let words = part(&mut party, "words");
    assert!(shown.count(words, TEXT) > 0 && shown.count(words, MUTED) > 0);
    // Sizes come from the size of the text: the words are larger than the title above them.
    let text_size = theme::text_size(size(px(960.), px(600.)));
    let is_close = |a: Pixels, b: f32| assert!((a / text_size - b).abs() < 0.1, "{a} {b}");
    is_close(words.size.height, 2. + 1.5 + 1.5 * 1.5);
    is_close(rows[0].top() - words.bottom(), 0.5);
    is_close(part(&mut party, "foot").size.height, 1.5 + 1.);
    // Every choice of a usual song is in sight, above the foot.
    let last = part(&mut party, "choice 6");
    assert!(last.bottom() <= part(&mut party, "foot").top());
}

/// They belong to macOS. Elsewhere the system has its own keys for this.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_keys_of_the_mac_menus_do_nothing_here() {
    let mut party = Party::new(two_songs());
    party.cx.simulate_input("Mo");
    party.press("ctrl-q ctrl-w ctrl-m ctrl-h ctrl-alt-h");
    assert_eq!(party.searched(), "Mo");
    assert_eq!(party.cx.windows().len(), 1);
    assert!(party.cx.update(|_, cx| cx.get_menus().is_none()));
}
