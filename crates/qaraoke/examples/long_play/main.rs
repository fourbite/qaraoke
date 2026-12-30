//! Plays made-up songs for hours, as at a party, and says whether anything went wrong.
//!
//! `packaging/sound-font.sh` once, and then `cargo run --release -p qaraoke --example long_play`. It plays
//! for two hours through the speaker of the system, and changes the songs, the queue and the speaker on a
//! schedule. `-- --volume 0` for silence, `--minutes 10` for a shorter run, `--seed 2` for another
//! schedule. The end of the report says yes or no, and so does the exit code.
//! In a run of only a few minutes it can be that no song comes to its end, and then it is a no.
//! `--speaker NAME` stays on that one, whatever the system uses. `--launches no` opens no window at the start.
//!
//! The songs play without a window, so the screen may be locked once they do. Before that, the app is
//! started with its window to measure it, and needs a screen that is on.

#[path = "../common/songs.rs"]
mod songs;

mod launch;
mod memory;
mod party;
mod report;
mod schedule;
mod speakers;
#[cfg(test)]
mod tests;

use std::{
    cell::RefCell,
    env,
    error::Error,
    fs, io, panic,
    path::{Path, PathBuf},
    process::{self, ExitCode},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime},
};

use gpui::AppContext;
use qaraoke::{
    reader::Reader,
    speakers::SystemSpeakers,
    system::{self, System},
};
use qaraoke_library::{Library, News};

use party::{Party, Setup};
use report::{Numbers, Report};
use speakers::Removable;

/// The clocks of the system may differ by this much without having stopped.
const CLOCKS: Duration = Duration::from_secs(5);

/// What somebody types, one key after the other.
const SEARCHES: [&str; 4] = ["เพลง 99", "song 1234", "นักร้อง 7", "no such song"];

struct Options {
    minutes: u64,
    seed: u64,
    /// What the system calls the only one that may play.
    speaker: Option<String>,
    /// Whether the app is started with its window before the songs.
    launches: bool,
    songs: usize,
    volume: u8,
    sound_font: PathBuf,
    report: PathBuf,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            minutes: 120,
            seed: 1,
            speaker: None,
            launches: true,
            songs: 10_000,
            volume: 100,
            sound_font: "target/packaging/GeneralUser-GS.sf2".into(),
            report: "target/long-play.txt".into(),
        }
    }
}

impl Options {
    fn new(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        while let Some(name) = args.next() {
            let value = args.next().ok_or(format!("{name} needs a value"))?;
            match name.as_str() {
                "--speaker" => options.speaker = Some(value),
                "--launches" => options.launches = yes_or_no(&value)?,
                "--sound-font" => options.sound_font = value.into(),
                "--report" => options.report = value.into(),
                _ => options.set_number(&name, &value)?,
            }
        }
        Ok(options)
    }

    fn set_number(&mut self, name: &str, value: &str) -> Result<(), String> {
        let number: u32 = value
            .parse()
            .map_err(|_| format!("not a number: {value}"))?;
        match name {
            "--minutes" => self.minutes = number.max(2).into(),
            "--seed" => self.seed = number.into(),
            "--songs" => self.songs = number.max(1) as usize,
            "--volume" => self.volume = number.min(100) as u8,
            _ => return Err(format!("there is no {name}")),
        }
        Ok(())
    }
}

fn yes_or_no(value: &str) -> Result<bool, String> {
    match value {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err(format!("neither yes nor no: {value}")),
    }
}

/// What needs a screen or a speaker. The tests have others.
struct Computer {
    measure_app: fn(&Path, &Path, &mut Report) -> io::Result<Numbers>,
    play: fn(Setup, Rc<RefCell<Report>>),
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if let Some((data_folder, sound_font)) = launch::is_asked(&args) {
        launch::run(data_folder, sound_font);
        return Ok(ExitCode::SUCCESS);
    }
    let computer = Computer {
        measure_app: |data, sounds, report| {
            launch::app(data, sounds).and_then(|app| launch::measure(app, report))
        },
        play,
    };
    start(args, &computer)
}

fn start(args: Vec<String>, computer: &Computer) -> Result<ExitCode, Box<dyn Error>> {
    let options = Options::new(args.into_iter())?;
    if !options.sound_font.exists() {
        return Err("there is no SoundFont: run packaging/sound-font.sh first".into());
    }
    let folder = env::temp_dir().join(format!("qaraoke-long-play-{}", process::id()));
    let result = run(options, &folder, computer);
    fs::remove_dir_all(&folder)?;
    Ok(if result? {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn run(options: Options, folder: &Path, computer: &Computer) -> Result<bool, Box<dyn Error>> {
    // Made first, so that it can be removed whatever happens.
    fs::create_dir_all(folder)?;
    let speakers = Removable::new(SystemSpeakers).only(options.speaker.as_deref())?;
    // A display that sleeps draws nothing, and a computer that sleeps plays nothing.
    let _awake = (System::default().keep_display_on)();
    let mut report = Report::new(&options.report)?;
    let build = if cfg!(debug_assertions) {
        ". This is a debug build, so its numbers say little"
    } else {
        ""
    };
    report.line(&format!(
        "Qaraoke {} on {}, {} minutes, seed {}, {} songs{build}",
        env!("CARGO_PKG_VERSION"),
        system::name(),
        options.minutes,
        options.seed,
        options.songs,
    ));

    let data_folder = folder.join("data");
    let search = prepare(
        &folder.join("songs"),
        &data_folder,
        options.songs,
        &mut report,
    )?;
    let mut numbers = if options.launches {
        (computer.measure_app)(&data_folder, &options.sound_font, &mut report)?
    } else {
        Numbers {
            without_launches: true,
            ..Numbers::default()
        }
    };
    numbers.search = Some(search);

    count_panics();
    let length = Duration::from_secs(options.minutes * 60);
    let setup = Setup {
        data_folder,
        sound_font: options.sound_font,
        volume: options.volume,
        seed: options.seed,
        length,
        speakers: Arc::new(speakers),
        memory: memory::used,
        panics: || PANICS.load(Ordering::Relaxed),
    };
    let report = Rc::new(RefCell::new(report));
    let clocks = (SystemTime::now(), Instant::now());
    (computer.play)(setup, report.clone());
    let mut report = report.borrow_mut();
    look_for_sleep(clocks.0.elapsed()?, clocks.1.elapsed(), &mut report);
    Ok(report.finish(length, numbers))
}

/// The clock of the sound stands still while the computer sleeps, so only the time of day can tell.
fn look_for_sleep(by_day: Duration, by_sound: Duration, report: &mut Report) {
    let slept = by_day.abs_diff(by_sound);
    if slept > CLOCKS {
        report.error(by_sound, &format!("the computer slept for {slept:.0?}"));
    }
}

/// Makes the library, and measures the longest search in it.
fn prepare(
    songs: &Path,
    data_folder: &Path,
    count: usize,
    report: &mut Report,
) -> Result<Duration, Box<dyn Error>> {
    songs::write_songs(songs, count)?;
    let start = Instant::now();
    let (signal, changed) = mpsc::channel();
    let mut library = Library::open(data_folder, Reader::default(), move || {
        let _ = signal.send(());
    })?;
    library.add_folder(songs);
    let is_over = |news: &News| matches!(news, News::ScanFinished(_));
    while !library.update().iter().any(is_over) {
        changed.recv()?;
    }
    let found = library.search("").len();
    report.line(&format!("{found} songs added in {:.1?}", start.elapsed()));
    if found != count {
        return Err("some of the songs are not in the library".into());
    }

    let mut longest = Duration::ZERO;
    for text in SEARCHES {
        for (at, letter) in text.char_indices() {
            let start = Instant::now();
            std::hint::black_box(library.search(&text[..at + letter.len_utf8()]));
            longest = longest.max(start.elapsed());
        }
    }
    report.line(&format!("the longest search took {longest:.1?}"));
    library.flush();
    Ok(longest)
}

fn play(setup: Setup, report: Rc<RefCell<Report>>) {
    gpui_platform::headless().run(move |cx| {
        let party = cx.new(|cx| Party::new(setup, report, cx));
        cx.spawn(async move |cx| {
            while !party.read_with(cx, |party, _| party.is_over()) {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

static PANICS: AtomicUsize = AtomicUsize::new(0);

/// Also counts the ones that are caught, because the app would only write them to its log.
fn count_panics() {
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        PANICS.fetch_add(1, Ordering::Relaxed);
        before(info);
    }));
}
