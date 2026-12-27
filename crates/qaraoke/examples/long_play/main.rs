//! Plays made-up songs for hours, as at a party, and says whether anything went wrong.
//!
//! `packaging/sound-font.sh` once, and then `cargo run --release -p qaraoke --example long_play`. It plays
//! for two hours through the speaker of the system, and changes the songs, the queue and the speaker on a
//! schedule. `-- --volume 0` for silence, `--minutes 10` for a shorter run, `--seed 2` for another
//! schedule. The end of the report says yes or no, and so does the exit code.
//! In a run of only a few minutes it can be that no song comes to its end, and then it is a no.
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
    error::Error,
    fs, panic,
    path::{Path, PathBuf},
    process::ExitCode,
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
use report::Report;
use speakers::Removable;

/// The clocks of the system may differ by this much without having stopped.
const CLOCKS: Duration = Duration::from_secs(5);

/// What somebody types, one key after the other.
const SEARCHES: [&str; 4] = ["เพลง 99", "song 1234", "นักร้อง 7", "no such song"];

struct Options {
    minutes: u64,
    seed: u64,
    songs: usize,
    volume: u8,
    sound_font: PathBuf,
    report: PathBuf,
}

impl Options {
    fn new(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            minutes: 120,
            seed: 1,
            songs: 10_000,
            volume: 100,
            sound_font: "target/packaging/GeneralUser-GS.sf2".into(),
            report: "target/long-play.txt".into(),
        };
        while let Some(name) = args.next() {
            let value = args.next().ok_or(format!("{name} needs a value"))?;
            let number = || value.parse::<u32>().map_err(|_| format!("{name} {value}"));
            match name.as_str() {
                "--minutes" => options.minutes = number()?.max(2).into(),
                "--seed" => options.seed = number()?.into(),
                "--songs" => options.songs = number()?.max(1) as usize,
                "--volume" => options.volume = number()?.min(100) as u8,
                "--sound-font" => options.sound_font = value.into(),
                "--report" => options.report = value.into(),
                _ => return Err(format!("there is no {name}")),
            }
        }
        Ok(options)
    }
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [name, data_folder, sound_font] = args.as_slice()
        && name == launch::LAUNCH
    {
        launch::run(data_folder.into(), sound_font.into());
        return Ok(ExitCode::SUCCESS);
    }
    let options = Options::new(args.into_iter())?;
    let folder = std::env::temp_dir().join(format!("qaraoke-long-play-{}", std::process::id()));
    let result = run(options, &folder);
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    Ok(if result? {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn run(options: Options, folder: &Path) -> Result<bool, Box<dyn Error>> {
    if !options.sound_font.exists() {
        return Err("there is no SoundFont: run packaging/sound-font.sh first".into());
    }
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
    let mut numbers = launch::measure(&data_folder, &options.sound_font, &mut report)?;
    numbers.search = Some(search);

    count_panics();
    let length = Duration::from_secs(options.minutes * 60);
    let setup = Setup {
        data_folder,
        sound_font: options.sound_font,
        volume: options.volume,
        seed: options.seed,
        length,
        speakers: Arc::new(Removable::new(SystemSpeakers)),
        memory: memory::used,
        panics: || PANICS.load(Ordering::Relaxed),
    };
    let report = Rc::new(RefCell::new(report));
    let clocks = (SystemTime::now(), Instant::now());
    play(setup, report.clone());
    let mut report = report.borrow_mut();
    // The clock of the sound stands still while the computer sleeps, so it cannot tell.
    let slept = clocks.0.elapsed()?.abs_diff(clocks.1.elapsed());
    if slept > CLOCKS {
        report.error(length, &format!("the computer slept for {slept:.0?}"));
    }
    Ok(report.finish(length, numbers))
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
