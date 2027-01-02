//! Runs of two minutes, with a speaker that plays to memory and a clock that the test moves.

#[path = "../../../qaraoke-engine/tests/common/mod.rs"]
#[allow(dead_code)]
mod sounds;

use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32},
};

use gpui::{AsyncApp, Entity, TestAppContext, TestBackgroundExecutorExt};
use qaraoke::{
    microphones::{Listener, Microphones, Permission},
    speakers::{Device, Speaker, Speakers},
};
use qaraoke_engine::{
    Heard, InputError, OutputError, Renderer, SoundDevice, SoundFont, connect, listen,
};
use qaraoke_library::SongSettings;
use qaraoke_song::Channel;

use qaraoke::reader::{Plugins, read_song};

use super::*;
use crate::schedule::{Action, schedule};
use sounds::{RATE, sound_font_bytes};

const LENGTH: Duration = Duration::from_secs(120);

/// One buffer of the speaker.
const BUFFER: Duration = Duration::from_millis(20);

#[derive(Default)]
struct Room {
    renderer: Option<Renderer>,
    now: Duration,
    is_lost: bool,
    /// No speaker opens.
    is_unplugged: bool,
    /// How many speakers are open.
    open: usize,
}

#[derive(Clone, Default)]
struct MemorySpeakers(Arc<Mutex<Room>>);

struct MemoryDevice(Arc<Mutex<Room>>, SoundDevice);

impl MemoryDevice {
    fn new(MemorySpeakers(room): &MemorySpeakers, about: SoundDevice) -> Self {
        room.lock().unwrap().open += 1;
        Self(room.clone(), about)
    }
}

impl Speakers for MemorySpeakers {
    fn open(&self, _: Option<&str>, sound_font: &SoundFont) -> Result<Speaker, OutputError> {
        let (renderer, controls) = connect(sound_font, RATE)?;
        let mut room = self.0.lock().unwrap();
        if room.is_unplugged {
            return Err(OutputError::NoDevice);
        }
        (room.renderer, room.is_lost) = (Some(renderer), false);
        drop(room);
        let about = SoundDevice {
            id: "memory".to_owned(),
            name: "Memory".to_owned(),
        };
        Ok(Speaker {
            controls,
            device: Box::new(MemoryDevice::new(self, about)),
        })
    }

    fn list(&self) -> Vec<SoundDevice> {
        Vec::new()
    }
}

impl Drop for MemoryDevice {
    fn drop(&mut self) {
        self.0.lock().unwrap().open -= 1;
    }
}

impl Device for MemoryDevice {
    fn now(&self) -> Duration {
        self.0.lock().unwrap().now
    }

    fn is_lost(&self) -> bool {
        self.0.lock().unwrap().is_lost
    }

    fn about(&self) -> &SoundDevice {
        &self.1
    }

    fn buffer_size(&self) -> Option<u32> {
        Some((BUFFER.as_millis() as u32 * RATE) / 1000)
    }
}

/// It is always there, and hears nothing.
struct OneMicrophone;

struct Silence;

impl Listener for Silence {
    fn start(&self) -> Result<(), InputError> {
        Ok(())
    }

    fn is_lost(&self) -> bool {
        false
    }
}

impl Microphones for OneMicrophone {
    fn list(&self) -> Vec<SoundDevice> {
        let (id, name) = ("one".to_owned(), "The one".to_owned());
        vec![SoundDevice { id, name }]
    }

    fn permission(&self) -> Permission {
        Permission::Given
    }

    fn ask(&self) -> async_channel::Receiver<bool> {
        unreachable!("the permission is there")
    }

    fn open(&self, _: &str) -> Result<(Box<dyn Listener>, Heard), InputError> {
        Ok((Box::new(Silence), listen(RATE).1))
    }
}

#[test]
fn a_microphone_is_found_by_its_name() {
    let find = |name| find(&OneMicrophone, name);
    assert_eq!(find(None), Ok(None));
    assert_eq!(find(Some("The one")), Ok(Some("one".to_owned())));
    assert!(find(Some("one")).unwrap_err().ends_with("called one"));
}

/// A folder for one test, gone at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-long-play-test-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Run {
    // First, so that the library is closed before its folder goes.
    party: Entity<Party>,
    cx: TestAppContext,
    room: MemorySpeakers,
    report: Rc<RefCell<Report>>,
    _folder: Folder,
}

impl Run {
    fn new(length: Duration) -> Self {
        Self::with_seed(1, length)
    }

    fn with_seed(seed: u64, length: Duration) -> Self {
        let folder = Folder::new();
        let data_folder = folder.0.join("data");
        let mut report = Report::default();
        prepare(&folder.0.join("songs"), &data_folder, [20, 5], &mut report).unwrap();
        let sound_font = folder.0.join("sounds.sf2");
        fs::write(&sound_font, sound_font_bytes()).unwrap();

        let room = MemorySpeakers::default();
        let report = Rc::new(RefCell::new(report));
        let setup = Setup {
            data_folder,
            sound_font,
            new_folder: folder.0.join("songs").join(NEW),
            new_songs: 5,
            volume: 100,
            scripts: 1,
            seed,
            length,
            speakers: Arc::new(Removable::new(room.clone())),
            microphones: Arc::new(OneMicrophone),
            microphone: Some("one".to_owned()),
            memory: || Some(100 << 20),
            panics: || 0,
        };
        let cx = TestAppContext::single();
        // The library works on threads of its own.
        cx.executor().allow_parking();
        let mut party_cx = cx.clone();
        let party = party_cx.new(|cx| Party::new(setup, report.clone(), cx));
        cx.run_until_parked();
        Self {
            party,
            cx,
            room,
            report,
            _folder: folder,
        }
    }

    /// Lets the speaker play for this long, or until the run is over.
    fn play(&mut self, time: Duration) {
        let mut samples = [0.0; RATE as usize / 50 * 2];
        for _ in 0..time.as_millis() / BUFFER.as_millis() {
            if self.party.read_with(&self.cx, |party, _| party.is_over()) {
                return;
            }
            let mut room = self.room.0.lock().unwrap();
            let now = room.now;
            if let Some(renderer) = &mut room.renderer {
                renderer.render(&mut samples, 2, now);
            }
            room.now += BUFFER;
            drop(room);
            self.pass(BUFFER);
        }
    }

    fn act(&mut self, action: Action) {
        self.party
            .update(&mut self.cx, |party, cx| party.act(action, cx));
    }

    fn position(&mut self) -> Duration {
        self.party.update(&mut self.cx, |party, cx| {
            party.player.update(cx, |player, _| player.place().position)
        })
    }

    fn settings(&self) -> SongSettings {
        self.party.read_with(&self.cx, |party, cx| {
            party.host.read(cx).song_settings().expect("a song is on")
        })
    }

    fn has_speaker(&self) -> bool {
        self.party.read_with(&self.cx, |party, cx| {
            party.player.read(cx).speaker().is_some()
        })
    }

    fn pass(&mut self, time: Duration) {
        self.cx.advance_clock(time);
        self.cx.run_until_parked();
    }

    /// Plays to the end. Gives the result and the report.
    fn finish(mut self, length: Duration) -> (bool, String) {
        self.play(length + Duration::from_secs(1));
        assert!(self.party.read_with(&self.cx, |party, _| party.is_over()));
        let numbers = Numbers {
            search: Some(Duration::ZERO),
            ..launched()
        };
        let mut report = self.report.borrow_mut();
        let is_good = report.finish(length, numbers);
        (is_good, report.text.clone())
    }
}

fn launched() -> Numbers {
    Numbers {
        picker: Some(Duration::ZERO),
        search: None,
        memory: Some(0),
        without_launches: false,
    }
}

#[test]
fn the_whole_command_measures_plays_and_writes_the_report() {
    let folder = Folder::new();
    let (sound_font, file) = (
        folder.0.join("sounds.sf2"),
        folder.0.join("reports/one.txt"),
    );
    let args = [
        "--songs",
        "4",
        "--new-songs",
        "3",
        "--minutes",
        "2",
        "--volume",
        "20",
        "--report",
    ];
    let mut args: Vec<_> = args.map(str::to_owned).into();
    let paths = [
        file.to_str().unwrap(),
        "--sound-font",
        sound_font.to_str().unwrap(),
    ];
    args.extend(paths.map(str::to_owned));
    let computer = Computer {
        measure_app: |data, _, report| {
            // Only one program at a time can have the library open.
            Library::open(data, Reader::default(), || {}, |_| {}).unwrap();
            report.line("the app was started");
            Ok(launched())
        },
        play: |setup, report| {
            assert_eq!((setup.volume, setup.seed, setup.length), (20, 1, LENGTH));
            assert!((setup.panics)() < 1000);
            report.borrow_mut().line("the songs were played");
            true
        },
    };
    let error = start(args.clone(), &computer).unwrap_err().to_string();
    assert!(error.starts_with("there is no SoundFont"), "{error}");

    fs::write(sound_font, sound_font_bytes()).unwrap();
    // Nothing was played in truth.
    assert_eq!(start(args, &computer).unwrap(), ExitCode::FAILURE);
    let text = fs::read_to_string(file).unwrap();
    let parts = [
        "2 minutes, seed 1, 4 songs",
        "4 songs added in",
        "the longest search took",
        "3 new songs came in",
        "the app was started\nthe songs were played\n",
        "yes  Launch (N-1)",
        "yes  Search (N-2)",
        "NO   Played: 0 songs",
    ];
    for part in parts {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(text.ends_with("Result: NO, for 0:02:00\n"), "{text}");
}

#[test]
fn a_computer_that_slept_is_an_error() {
    let mut report = Report::default();
    let hour = Duration::from_secs(3600);
    look_for_sleep(hour + CLOCKS, hour, &mut report);
    look_for_sleep(hour, hour + CLOCKS, &mut report);
    assert_eq!(report.errors, 0);
    look_for_sleep(hour + CLOCKS + Duration::from_secs(1), hour, &mut report);
    assert_eq!(report.text, "1:00:00  ERROR: the computer slept for 6s\n");
}

#[test]
fn two_minutes_of_a_party_go_well() {
    let run = Run::new(LENGTH);
    let (is_good, text) = run.finish(LENGTH);
    assert!(is_good, "{text}");
    for (_, action) in schedule(1, LENGTH) {
        assert!(
            text.contains(&format!("{action:?}")),
            "{action:?} in {text}"
        );
    }
    // Nothing is done before its time.
    let (at, first) = schedule(1, LENGTH)[0];
    let line = |seconds| format!("0:00:{seconds:02}  {first:?}\n");
    let is_there = |seconds| text.contains(&line(seconds));
    assert!(
        is_there(at.as_secs()) || is_there(at.as_secs() + 1),
        "{text}"
    );
    assert!(text.contains("0:00:00  song 1 starts"), "{text}");
    assert!(
        text.contains("0:00:00  the speaker is open: Memory, 960 frames in a buffer\n"),
        "{text}"
    );
    assert!(text.contains("memory 100.0 MB"), "{text}");
    assert!(text.contains("yes  Microphone: "), "{text}");
    assert!(text.ends_with("Result: YES, for 0:02:00\n"), "{text}");
}

#[test]
fn a_run_that_is_stopped_lets_go_of_the_speaker() {
    let mut run = Run::new(LENGTH);
    let (stop, party) = (Stop::default(), run.party.clone());
    let asked = stop.clone();
    let is_over = move |cx: &AsyncApp| party.read_with(cx, |party, _| party.is_over());
    run.cx.update(|cx| stop.quit_when(is_over, cx));
    // Otherwise the end gives up waiting after a random number of steps.
    run.cx.executor().set_block_on_ticks(1000..=1000);
    run.play(Duration::from_secs(2));
    assert_eq!(run.room.0.lock().unwrap().open, 1);
    asked.ask();
    run.pass(Duration::from_millis(100));
    assert_eq!(run.room.0.lock().unwrap().open, 0);
}

#[test]
fn a_run_that_is_stopped_has_no_result() {
    let folder = Folder::new();
    let (sound_font, file) = (folder.0.join("sounds.sf2"), folder.0.join("one.txt"));
    fs::write(&sound_font, sound_font_bytes()).unwrap();
    let paths = [&file, &sound_font].map(|path| path.to_str().unwrap());
    let args = ["--report", paths[0], "--sound-font", paths[1]];
    let small = ["--songs", "2", "--new-songs", "1", "--launches", "no"];
    let args = [&args[..], &small].concat();
    let computer = Computer {
        measure_app: |_, _, _| panic!("the app was launched"),
        play: |_, _| false,
    };
    let error = start(args.into_iter().map(str::to_owned).collect(), &computer).unwrap_err();
    assert!(error.to_string().contains("was stopped"), "{error}");
    assert!(!fs::read_to_string(file).unwrap().contains("Result:"));
}

#[test]
fn every_action_does_what_it_says() {
    let second = Duration::from_secs(1);
    // The schedule leaves enough time for all of this.
    let late = |seed: &u64| schedule(*seed, LENGTH)[0].0 > 14 * second;
    let mut run = Run::with_seed((0..).find(late).unwrap(), LENGTH);
    run.play(second);

    run.act(Action::Key(-3));
    run.act(Action::Speed(50));
    run.act(Action::ToggleGuide);
    let settings = run.settings();
    assert_eq!((settings.key, settings.speed), (-3, 50));
    assert!(!settings.has_guide_melody);
    run.act(Action::ToggleGuide);
    assert!(run.settings().has_guide_melody);

    let before = run.position();
    run.act(Action::Forward(3));
    assert_eq!(run.position(), before + 15 * second);
    run.act(Action::Back(2));
    assert_eq!(run.position(), before + 5 * second);

    run.act(Action::Pause);
    run.play(second);
    let paused = run.position();
    run.play(2 * second);
    assert_eq!(run.position(), paused);
    run.act(Action::Play);
    run.play(second);
    assert!(run.position() > paused);

    run.act(Action::Unplug);
    run.play(second);
    assert!(!run.has_speaker());
    // A wireless one needs some time.
    run.room.0.lock().unwrap().is_unplugged = true;
    run.act(Action::PlugIn);
    run.play(2 * second);
    assert!(!run.has_speaker());
    run.room.0.lock().unwrap().is_unplugged = false;
    run.play(second);
    assert!(run.has_speaker());

    run.act(Action::Skip);
    run.play(second);
    let report = run.report.borrow();
    assert_eq!(
        (report.started, report.ended, report.errors),
        (2, 0, 0),
        "{}",
        report.text
    );
}

#[test]
fn songs_that_are_copied_in_are_found_and_go_again() {
    let mut run = Run::new(LENGTH);
    for count in [25, 20] {
        run.act(Action::ChangeSongs);
        let there = format!("{count} songs are there after");
        let end = Instant::now() + Duration::from_secs(60);
        while !run.report.borrow().text.contains(&there) {
            assert!(Instant::now() < end, "{}", run.report.borrow().text);
            run.play(Duration::from_millis(100));
        }
    }
    assert_eq!(run.report.borrow().errors, 0);
}

#[test]
fn songs_that_are_not_found_are_an_error() {
    let mut run = Run::new(LENGTH);
    run.play(Duration::from_secs(1));
    run.party.update(&mut run.cx, |party, _| {
        party.awaited = Some((21, Instant::now() - 2 * party::FINDING));
    });
    run.play(Duration::from_secs(1));
    let report = run.report.borrow();
    let error = "ERROR: 20 songs are there and not 21";
    assert!(report.text.contains(error), "{}", report.text);
}

/// The scan at the start of the app does not wait until a file stops changing.
#[test]
fn a_song_gets_its_name_when_it_is_whole() {
    let folder = Folder::new();
    let songs = folder.0.join("songs");
    fs::create_dir(&songs).unwrap();
    // Whatever is written into the file with this name can be seen under the other one.
    let (file, other) = (songs.join("Song 1.kar"), folder.0.join("other"));
    fs::write(&file, "before").unwrap();
    fs::hard_link(&file, &other).unwrap();
    songs::write_songs(&songs, 2).unwrap();
    assert!(fs::read(other).unwrap() == b"before", "written in place");
    assert!(read_song(&file, None, &Plugins::default(), &Default::default()).is_ok());
    assert_eq!(fs::read_dir(songs).unwrap().count(), 2);
}

#[test]
fn the_songs_are_like_real_ones() {
    let folder = Folder::new();
    songs::write_songs(&folder.0, 20).unwrap();
    for number in 0..20 {
        let (title, singer) = if number % 2 == 0 {
            (format!("เพลง {number}"), format!("นักร้อง {number}"))
        } else {
            (format!("Song {number}"), format!("Singer {number}"))
        };
        let file = folder.0.join(&title).with_extension("kar");
        let (song, melody) =
            read_song(&file, None, &Plugins::default(), &Default::default()).unwrap();
        assert_eq!((song.title, song.artist), (title, Some(singer)));
        let seconds = song.music.duration().as_secs();
        assert!((55..=150).contains(&seconds), "{seconds}");
        assert_eq!(melody.guess, Channel::from_number(1));
        assert_eq!(melody.channels.len(), 4);
        assert!(song.lyrics.len() > 15);
        // The words start with the second bar.
        let first = song.lyrics[0].first_start().as_millis();
        assert!((1500..3000).contains(&first), "{first}");
        let notes = song
            .music
            .events()
            .iter()
            .filter(|event| event.message.is_note());
        assert!(notes.count() > 1500);
    }
}

#[test]
fn a_panic_is_counted_also_when_it_is_caught() {
    count_panics();
    let before = PANICS.load(Ordering::Relaxed);
    let _ = panic::catch_unwind(|| panic!("made by the test"));
    assert!(PANICS.load(Ordering::Relaxed) > before);
}

#[test]
fn a_forced_dropout_makes_the_result_a_no() {
    let mut run = Run::new(LENGTH);
    run.play(Duration::from_secs(3));
    run.room.0.lock().unwrap().now += BUFFER;
    let (is_good, text) = run.finish(LENGTH);
    assert!(!is_good, "{text}");
    assert!(
        text.contains(
            "0:00:03  DROPOUT, so far 1 (1 late, 0 slow, 0 silent, 0 reported), 20.0ms gone\n"
        ),
        "{text}"
    );
    assert!(text.contains("NO   Dropouts (N-4): 1 "), "{text}");
    assert!(text.contains("yes  Errors: 0"), "{text}");
}

/// Opens what it is asked for, or the first one when that is away, as the system does.
#[derive(Clone, Default)]
struct TwoSpeakers(MemorySpeakers, Arc<AtomicBool>);

impl Speakers for TwoSpeakers {
    fn open(&self, id: Option<&str>, sound_font: &SoundFont) -> Result<Speaker, OutputError> {
        let mut all = self.list();
        let at = usize::from(id == Some("cable") && !self.1.load(Ordering::Relaxed));
        let Speaker { controls, .. } = self.0.open(id, sound_font)?;
        let device = Box::new(MemoryDevice::new(&self.0, all.remove(at)));
        Ok(Speaker { controls, device })
    }

    fn list(&self) -> Vec<SoundDevice> {
        let device = |(id, name): (&str, &str)| SoundDevice {
            id: id.to_owned(),
            name: name.to_owned(),
        };
        [("air", "Headphones"), ("cable", "Built-in")]
            .map(device)
            .into()
    }
}

#[test]
fn only_the_named_speaker_opens() {
    let sound_font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
    let two = TwoSpeakers::default();
    let named = |name| Removable::new(two.clone()).only(name);
    let error = named(Some("Built")).err().unwrap();
    assert_eq!(error, "there is no speaker called Built");

    let speakers = named(Some("Built-in")).unwrap();
    for asked in [None, Some("air")] {
        let speaker = speakers.open(asked, &sound_font).unwrap();
        assert_eq!(speaker.device.about().id, "cable");
    }
    // It does not open, and the one of the system takes its place.
    two.1.store(true, Ordering::Relaxed);
    let refused = speakers.open(None, &sound_font);
    assert!(matches!(refused, Err(OutputError::NoDevice)));

    let any = named(None).unwrap().open(Some("air"), &sound_font);
    assert_eq!(any.unwrap().device.about().id, "air");
}

#[test]
fn a_gap_is_told_once() {
    let room = MemorySpeakers::default();
    let speakers = Removable::new(room.clone());
    let sound_font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
    let _speaker = speakers.open(None, &sound_font).unwrap();
    let play = |at| {
        let mut samples = [0.0; RATE as usize / 50 * 2];
        let mut room = room.0.lock().unwrap();
        room.renderer.as_mut().unwrap().render(&mut samples, 2, at);
    };
    play(BUFFER);
    play(BUFFER * 4);
    assert_eq!(speakers.dropouts().1, [BUFFER * 2]);
    assert_eq!(speakers.dropouts().1, []);
    play(BUFFER * 8);
    let (count, gaps) = speakers.dropouts();
    assert_eq!((count.late, gaps), (2, vec![BUFFER * 3]));
}

#[test]
fn a_wrong_speaker_and_no_launches() {
    let folder = Folder::new();
    let sound_font = folder.0.join("sounds.sf2");
    fs::write(&sound_font, sound_font_bytes()).unwrap();
    let file = folder.0.join("report.txt");
    let args = |more: [&str; 2]| {
        let paths = [&file, &sound_font].map(|path| path.to_str().unwrap());
        let args = ["--report", paths[0], "--sound-font", paths[1]];
        let small = ["--songs", "2", "--new-songs", "1"];
        [&args[..], &small, &more]
            .concat()
            .into_iter()
            .map(str::to_owned)
            .collect()
    };
    let computer = Computer {
        measure_app: |_, _, _| panic!("the app was launched"),
        play: |_, _| true,
    };
    let error = start(args(["--speaker", "no such one"]), &computer).unwrap_err();
    assert_eq!(error.to_string(), "there is no speaker called no such one");
    assert!(!file.exists(), "the run has started");

    // Nothing was played in truth.
    let result = start(args(["--launches", "no"]), &computer).unwrap();
    assert_eq!(result, ExitCode::FAILURE);
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains("Launches were not measured"), "{text}");
}

#[test]
fn a_speaker_that_goes_by_itself_is_an_error() {
    let mut run = Run::new(LENGTH);
    run.play(Duration::from_secs(2));
    run.room.0.lock().unwrap().is_lost = true;
    run.play(Duration::from_secs(2));
    let report = run.report.borrow();
    assert!(
        report.text.contains("ERROR: the speaker was lost"),
        "{}",
        report.text
    );
    assert_eq!(report.errors, 1, "{}", report.text);
}

#[test]
fn a_song_that_stands_still_is_an_error() {
    let mut run = Run::new(LENGTH);
    run.play(Duration::from_secs(2));
    // After a pause, somebody looks again.
    run.act(Action::Pause);
    run.act(Action::Play);
    // The device asks for no more sound.
    for _ in 0..8 {
        run.pass(Duration::from_millis(250));
    }
    let report = run.report.borrow();
    assert!(
        report.text.contains("ERROR: no song moves"),
        "{}",
        report.text
    );
}

#[test]
fn without_a_speaker_the_run_ends_with_an_error() {
    let folder = Folder::new();
    let report = Rc::new(RefCell::new(Report::default()));
    let setup = Setup {
        data_folder: folder.0.join("data"),
        sound_font: folder.0.join("missing.sf2"),
        new_folder: folder.0.join(NEW),
        new_songs: 0,
        volume: 0,
        scripts: 0,
        seed: 1,
        length: LENGTH,
        speakers: Arc::new(Removable::new(MemorySpeakers::default())),
        microphones: Arc::new(OneMicrophone),
        microphone: None,
        memory: || None,
        panics: || 0,
    };
    let mut cx = TestAppContext::single();
    cx.executor().allow_parking();
    let shared = report.clone();
    let party = cx.new(|cx| Party::new(setup, shared, cx));
    for _ in 0..62 {
        cx.advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    assert!(party.read_with(&cx, |party, _| party.is_over()));
    assert!(report.borrow().text.contains("ERROR: there is no sound"));
}

#[test]
fn a_seed_makes_the_same_schedule_again() {
    let night = Duration::from_secs(7200);
    let steps = schedule(1, night);
    assert_eq!(steps, schedule(1, night));
    assert_ne!(steps, schedule(2, night));
    assert!(steps.is_sorted_by_key(|(at, _)| *at));
    assert!(steps.last().unwrap().0 <= night);
    let count = |kind: Action| steps.iter().filter(|(_, action)| *action == kind).count();
    assert!(count(Action::Unplug) > 50);
    assert_eq!(count(Action::Unplug), count(Action::PlugIn));
    assert_eq!(count(Action::Pause), count(Action::Play));
    let has = |kind: fn(Action) -> bool| steps.iter().any(|(_, action)| kind(*action));
    assert!(has(|action| matches!(action, Action::Key(..-6))));
    assert!(has(|action| matches!(action, Action::Key(7..))));
    // Nothing would happen then.
    assert!(!has(|action| matches!(
        action,
        Action::Back(0) | Action::Forward(0)
    )));
}

#[test]
fn the_options_have_good_defaults_and_wrong_ones_are_refused() {
    let parse = |args: &[&str]| Options::new(args.iter().map(ToString::to_string));
    let options = parse(&[]).unwrap();
    assert_eq!(
        (options.minutes, options.seed, options.songs),
        (120, 1, 10_000)
    );
    assert_eq!((options.speaker, options.launches), (None, true));
    let options = parse(&["--speaker", "Built-in", "--launches", "no"]).unwrap();
    assert_eq!(options.speaker.as_deref(), Some("Built-in"));
    assert!(!options.launches);
    assert!(parse(&["--launches", "yes"]).unwrap().launches);
    assert_eq!(
        parse(&["--launches", "0"]).err().unwrap(),
        "neither yes nor no: 0"
    );
    assert_eq!(parse(&["--songs", "0"]).unwrap().songs, 1);
    let options = parse(&["--minutes", "10", "--volume", "0", "--seed", "7"]).unwrap();
    assert_eq!((options.minutes, options.volume, options.seed), (10, 0, 7));
    let options = parse(&["--microphone", "The one"]).unwrap();
    assert_eq!(options.microphone.as_deref(), Some("The one"));
    assert_eq!(
        parse(&["--minutes"]).err().unwrap(),
        "--minutes needs a value"
    );
    assert_eq!(
        parse(&["--minutes", "ten"]).err().unwrap(),
        "not a number: ten"
    );
    assert_eq!(parse(&["--loud", "1"]).err().unwrap(), "there is no --loud");
}

#[cfg(target_os = "macos")]
#[test]
fn memory_that_is_used_is_counted() {
    let before = memory::used().unwrap();
    let block = std::hint::black_box(vec![1u8; 64 << 20]);
    let after = memory::used().unwrap();
    assert!(after >= before + (60 << 20), "{before} and then {after}");
    drop(block);
}
