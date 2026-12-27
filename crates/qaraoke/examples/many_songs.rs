//! Makes a library of made-up songs in a temporary folder and measures how it behaves with it.
//!
//! `cargo run --release -p qaraoke --example many_songs`, with `-- 1000` for another number of songs,
//! and with `-- 10000 window` to see them. Keys are then held down in the window while the first scan
//! runs and after it, and the times of the frames are printed.

mod common;

use std::{
    cell::RefCell,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

use gpui::{AppContext, Keystroke, QuitMode, Window};
use qaraoke::{
    main_window::{self, MainWindow, Start},
    reader::Reader,
    speakers::{Speaker, Speakers},
    system::System,
};
use qaraoke_engine::{OutputDevice, OutputError, SoundFont};
use qaraoke_library::{Library, News};

/// Notes in one song, about as many as in a real one.
const NOTES: usize = 3000;

fn main() -> Result<(), Box<dyn Error>> {
    let count = std::env::args().nth(1).map_or(Ok(10_000), |n| n.parse())?;
    let folder = std::env::temp_dir().join(format!("qaraoke-many-songs-{}", std::process::id()));
    let result = match std::env::args().nth(2).as_deref() {
        Some("window") => show(&folder, count),
        _ => measure(&folder, count),
    };
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    result
}

fn measure(folder: &Path, count: usize) -> Result<(), Box<dyn Error>> {
    let songs = folder.join("songs");
    let plain = folder.join("plain");
    write_files(&songs, count, "kar", &made_up_song())?;
    write_files(&plain, count, "mid", b"")?;

    let (signal, changed) = mpsc::channel();
    let mut library = Library::open(&folder.join("data"), Reader::default(), move || {
        let _ = signal.send(());
    })?;
    for (name, folder) in [("songs", &songs), ("plain .mid files", &plain)] {
        library.add_folder(folder);
        let start = Instant::now();
        let times = scan(&mut library, &changed);
        println!("{count} {name}: first scan in {:.2?}", start.elapsed());
        times.report();
    }
    library.scan();
    let start = Instant::now();
    let times = scan(&mut library, &changed);
    println!("both again: {:.2?}", start.elapsed());
    times.report();

    let searches = ["", "เ", "เพลง 99", "no such song"].map(|text| {
        let start = Instant::now();
        let found = library.search(text).len();
        println!(
            "search for {text:?}: {found} songs in {:.2?}",
            start.elapsed()
        );
        start.elapsed()
    });
    report("a search takes", searches.to_vec());
    Ok(())
}

/// How long the keys are held down in the window.
const HOLD: Duration = Duration::from_secs(15);

struct NoSpeakers;

impl Speakers for NoSpeakers {
    fn open(&self, _: Option<&str>, _: &SoundFont) -> Result<Speaker, OutputError> {
        Err(OutputError::NoDevice)
    }

    fn list(&self) -> Vec<OutputDevice> {
        Vec::new()
    }
}

fn show(folder: &Path, count: usize) -> Result<(), Box<dyn Error>> {
    let (songs, data) = (folder.join("songs"), folder.join("data"));
    write_files(&songs, count, "kar", &made_up_song())?;
    // Closed at once, so that the first scan is left for the window.
    Library::open(&data, Reader::default(), || {})?.add_folder(&songs);

    let start = Start {
        data_folder: data,
        sound_font: None,
        bundled_sound_font: None,
        speakers: Arc::new(NoSpeakers),
        system: System::default(),
    };
    let (frames, folder) = (Rc::default(), folder.to_owned());
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            let window = main_window::open(cx, move |window, cx| {
                hold_keys(frames, folder, window);
                cx.new(|cx| MainWindow::new(start, window, cx))
            });
            cx.spawn(async move |_| window.await.expect("the window opens"))
                .detach();
            cx.activate(true);
        });
    Ok(())
}

/// Presses a key in every frame: down through the songs, and now and then a letter or Esc.
fn hold_keys(frames: Rc<RefCell<Vec<Instant>>>, folder: PathBuf, window: &Window) {
    window.on_next_frame(move |window, cx| {
        let count = frames.borrow().len();
        frames.borrow_mut().push(Instant::now());
        if frames.borrow()[0].elapsed() > HOLD {
            common::report_frames(&frames.borrow());
            // The app ends the process on some systems, so nothing after it can clean up.
            let _ = fs::remove_dir_all(&folder);
            return cx.quit();
        }
        let key = match count % 60 {
            20 => "9",
            40 => "escape",
            _ => "down",
        };
        window.dispatch_keystroke(Keystroke::parse(key).expect("a key"), cx);
        hold_keys(frames, folder, window);
    });
}

#[derive(Default)]
struct Times {
    /// To save a change of the queue.
    saves: Vec<Duration>,
    /// To take in what is new and search again, as the picker does.
    updates: Vec<Duration>,
}

impl Times {
    fn report(self) {
        report("a change of the queue is saved after", self.saves);
        report("the interface takes in what is new in", self.updates);
    }
}

/// Changes the queue again and again until the scan ends.
fn scan(library: &mut Library, changed: &Receiver<()>) -> Times {
    let mut times = Times::default();
    loop {
        let is_over = |news: &News| matches!(news, News::ScanFinished(_));
        let start = Instant::now();
        let is_over = library.update().iter().any(is_over);
        library.search("");
        times.updates.push(start.elapsed());
        if is_over {
            return times;
        }
        let start = Instant::now();
        library.edit_queue(|queue| {
            let first = queue.add(Path::new("/a song.kar"));
            queue.remove(first);
        });
        library.flush();
        times.saves.push(start.elapsed());
        let _ = changed.recv_timeout(Duration::from_millis(20));
        while changed.try_recv().is_ok() {}
    }
}

fn report(what: &str, mut times: Vec<Duration>) {
    times.sort();
    if let (Some(middle), Some(longest)) = (times.get(times.len() / 2), times.last()) {
        println!(
            "  {what} {middle:.2?}, at most {longest:.2?} ({} times)",
            times.len()
        );
    }
}

fn write_files(folder: &Path, count: usize, kind: &str, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    (0..count).try_for_each(|number| {
        let path: PathBuf = folder.join(format!("เพลง {number}.{kind}"));
        fs::write(path, bytes)
    })
}

/// A `.kar` file with notes and one line of words. The title is missing, so each has that of its file.
fn made_up_song() -> Vec<u8> {
    let mut track = Vec::new();
    for index in 0..NOTES {
        let note = 48 + (index % 24) as u8;
        track.extend([0, 0x90, note, 100, 60, 0x80, note, 0]);
    }
    track.extend([0, 0xFF, 0x2F, 0]);
    let mut words = Vec::new();
    for syllable in ["ร้อง", "เพลง", "ด้วย", "กัน"] {
        words.extend([60, 0xFF, 1, syllable.len() as u8]);
        words.extend(syllable.as_bytes());
    }
    words.extend([0, 0xFF, 0x2F, 0]);

    let mut file = b"MThd\0\0\0\x06\0\x01\0\x02\0\x78".to_vec();
    for track in [track, words] {
        file.extend(b"MTrk");
        file.extend((track.len() as u32).to_be_bytes());
        file.extend(track);
    }
    file
}
