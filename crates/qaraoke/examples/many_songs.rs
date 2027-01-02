//! Makes a library of made-up songs in a temporary folder and measures how it behaves with it.
//!
//! `cargo run --release -p qaraoke --example many_songs`, with `-- 1000` for another number of songs,
//! and with `-- 10000 window` to see them. Keys are then held down in the window while the first scan
//! runs and after it, and the times of the frames are printed.
//!
//! With `-- 10000 plugin` and `-- 10000 plugin window`, a plugin reads the songs.

mod common;
#[path = "common/plugin.rs"]
mod made;
#[path = "common/songs.rs"]
mod songs;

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
    microphones::SystemMicrophones,
    phones::HomeNetwork,
    reader::{Plugins, Reader},
    speakers::{Speaker, Speakers},
    system::System,
    updates::NoUpdates,
};
use qaraoke_engine::{OutputError, SoundDevice, SoundFont};
use qaraoke_library::{Library, News, Now, SongList};
use qaraoke_plugins::{Plugin, hash_of};

fn main() -> Result<(), Box<dyn Error>> {
    let count = std::env::args().nth(1).map_or(Ok(10_000), |n| n.parse())?;
    let folder = std::env::temp_dir().join(format!("qaraoke-many-songs-{}", std::process::id()));
    let modes: Vec<_> = std::env::args().skip(2).collect();
    let has = |mode: &str| modes.iter().any(|one| one == mode);
    let result = match (has("plugin"), has("window")) {
        (with_plugin, true) => show(&folder, count, with_plugin),
        (true, false) => measure_plugin(&folder, count),
        (false, false) => measure(&folder, count),
    };
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    result
}

fn measure(folder: &Path, count: usize) -> Result<(), Box<dyn Error>> {
    let songs = folder.join("songs");
    let plain = folder.join("plain");
    songs::write_songs(&songs, count)?;
    write_empty_files(&plain, count)?;

    let (signal, changed) = mpsc::channel();
    let mut library = Library::open(
        &folder.join("data"),
        Reader::default(),
        move || {
            let _ = signal.send(());
        },
        std::thread::sleep,
    )?;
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

    report_searches(&library);
    take_out(&mut library, &changed, &plain);
    drop(library);
    let library = open_again(folder)?;

    println!("with {count} favourites and {count} entries in the history:");
    add_history(library);
    let (signal, changed) = mpsc::channel();
    let mut library = Library::open(
        &folder.join("data"),
        Reader::default(),
        move || {
            let _ = signal.send(());
        },
        std::thread::sleep,
    )?;
    report_searches(&library);
    take_out(&mut library, &changed, &songs);
    Ok(())
}

/// Far more than 10,000 songs take.
const PATIENCE: Duration = Duration::from_secs(300);

/// Songs that only a plugin reads: when it is turned on, off and on again.
fn measure_plugin(folder: &Path, count: usize) -> Result<(), Box<dyn Error>> {
    let songs = folder.join("songs");
    songs::write_songs(&songs, count)?;
    give_to_plugin(&songs)?;
    let plugins = Plugins::default();
    let (signal, changed) = mpsc::channel();
    let reader = Reader::new(plugins.clone());
    let mut library = Library::open(
        &folder.join("data"),
        reader,
        move || {
            let _ = signal.send(());
        },
        std::thread::sleep,
    )?;
    library.add_folder(&songs);
    scan(&mut library, &changed);
    for (what, is_on) in [("on", true), ("off", false), ("on again", true)] {
        let start = Instant::now();
        if is_on {
            let plugin = Plugin::new(&made::plugin("1", "abc", &[])).map_err(|_| "no plugin")?;
            plugins.turn_on("a".to_owned(), plugin);
        } else {
            plugins.turn_off("a");
        }
        library.reader_changed();
        let mut times = Vec::new();
        loop {
            let begin = Instant::now();
            library.update();
            let found = library.search("");
            times.push(begin.elapsed());
            if found.iter().filter(|song| song.is_available).count() == count * usize::from(is_on) {
                break;
            }
            if start.elapsed() > PATIENCE {
                return Err("not all songs were found".into());
            }
            let _ = changed.recv_timeout(Duration::from_millis(20));
            while changed.try_recv().is_ok() {}
        }
        println!("{count} songs of a plugin, {what}: {:.2?}", start.elapsed());
        report("the interface takes in what is new in", times);
    }
    Ok(())
}

fn give_to_plugin(songs: &Path) -> io::Result<()> {
    // All of them first: a list that is read bit by bit has the new files in it too.
    let files: Vec<_> = fs::read_dir(songs)?.collect::<io::Result<_>>()?;
    for song in files {
        let song = song.path();
        fs::write(
            song.with_extension("abc"),
            [b"k", &*fs::read(&song)?].concat(),
        )?;
        fs::remove_file(song)?;
    }
    Ok(())
}

/// Takes a folder out while the interface does what it does for each change: it takes in what is new, searches
/// again, and counts the songs of each folder for the settings.
fn take_out(library: &mut Library, changed: &Receiver<()>, folder: &Path) {
    let start = Instant::now();
    library.remove_folder(folder);
    let mut times = vec![start.elapsed()];
    while library.folders().iter().any(|one| one == folder) {
        let _ = changed.recv_timeout(Duration::from_millis(20));
        let start = Instant::now();
        library.update();
        library.search("");
        library.folder_states();
        times.push(start.elapsed());
    }
    println!("a folder is taken out in {:.2?}", start.elapsed());
    report("the interface takes in what is new in", times);
}

/// What the start of the app waits for. It is shorter without the scan, which the app starts by itself.
fn open_again(folder: &Path) -> Result<Library, Box<dyn Error>> {
    let start = Instant::now();
    let library = Library::open(
        &folder.join("data"),
        Reader::default(),
        || {},
        std::thread::sleep,
    )?;
    println!("the library opens in {:.2?}", start.elapsed());
    Ok(library)
}

/// Every song is a favourite and was sung once, which is the most work for a list.
fn add_history(mut library: Library) {
    for (song, at) in library.search("").iter().zip(0..) {
        library.toggle_favourite(&song.path);
        library.add_sung(&song.path, None, at);
    }
}

fn report_searches(library: &Library) {
    // Everything that was sung was sung long ago.
    let now = Now {
        seconds: 1 << 40,
        day: 1,
    };
    for list in SongList::ALL {
        // The last three have to go through the lyrics.
        let texts = ["", "เ", "เพลง 99", "no such song", "ด้วยกัน", "sing น้ำ"];
        let searches = texts.map(|text| {
            let start = Instant::now();
            let found = library.search_in(list, text, now).len();
            let time = start.elapsed();
            println!("search for {text:?} in {list:?}: {found} songs in {time:.2?}");
            time
        });
        report("a search takes", searches.to_vec());
    }
    report_phones(library);
}

/// What a phone searches for. Only the copy is made on the thread that draws the lyrics.
fn report_phones(library: &Library) {
    let (mut copies, mut searches) = (Vec::new(), Vec::new());
    for text in ["", "เพลง 99", "ด้วยกัน", "sing น้ำ ด้วย กัน เพลง 9 a e"].repeat(20)
    {
        let start = Instant::now();
        let songs = library.songs();
        copies.push(start.elapsed());
        songs.search(text, 50);
        searches.push(start.elapsed());
    }
    report("a copy for a phone takes", copies);
    report("a search of a phone, in the background, takes", searches);
}

/// How long the keys are held down in the window.
const HOLD: Duration = Duration::from_secs(15);

struct NoSpeakers;

impl Speakers for NoSpeakers {
    fn open(&self, _: Option<&str>, _: &SoundFont) -> Result<Speaker, OutputError> {
        Err(OutputError::NoDevice)
    }

    fn list(&self) -> Vec<SoundDevice> {
        Vec::new()
    }
}

fn show(folder: &Path, count: usize, with_plugin: bool) -> Result<(), Box<dyn Error>> {
    let (songs, data) = (folder.join("songs"), folder.join("data"));
    songs::write_songs(&songs, count)?;
    // Closed at once, so that the first scan is left for the window.
    let mut library = Library::open(&data, Reader::default(), || {}, std::thread::sleep)?;
    library.add_folder(&songs);
    if with_plugin {
        give_to_plugin(&songs)?;
        // As the app keeps it.
        let file = made::plugin("1", "abc", &[]);
        let hash = hash_of(&file);
        fs::create_dir_all(data.join("plugins"))?;
        fs::write(
            data.join("plugins").join(&hash).with_extension("wasm"),
            file,
        )?;
        library.set_setting("readers", &hash);
    }
    drop(library);

    let start = Start {
        data_folder: data,
        sound_font: None,
        bundled_sound_font: None,
        licenses: None,
        logs: None,
        unfinished: None,
        speakers: Arc::new(NoSpeakers),
        microphones: Arc::new(SystemMicrophones),
        updates: Err(NoUpdates::Built),
        network: Arc::new(HomeNetwork),
        program_port: 0,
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

fn write_empty_files(folder: &Path, count: usize) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    (0..count).try_for_each(|number| fs::write(folder.join(format!("{number}.mid")), b""))
}
