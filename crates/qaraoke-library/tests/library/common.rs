//! A folder of made-up songs, a reader that counts, and a library that can be waited for.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

use qaraoke_library::{
    Library, News, Now, OpenError, ReadError, ScanProgress, SongDetails, SongReader,
};

/// Long enough for a busy computer. Only a broken test waits for all of it.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the other tests wait once one waited in vain. The run has failed by then, and what is broken often
/// breaks many tests: a minute for each of them takes longer than a mutant may.
const PATIENCE_AFTER_THAT: Duration = Duration::from_secs(1);

/// Whether a test of this run waited in vain.
static WAITED_IN_VAIN: AtomicBool = AtomicBool::new(false);

/// Waits until the library says that something is new, or for another signal.
pub fn wait_for_signal(changed: &Receiver<()>) {
    let is_short = WAITED_IN_VAIN.load(Ordering::Relaxed);
    let patience = if is_short {
        PATIENCE_AFTER_THAT
    } else {
        PATIENCE
    };
    if changed.recv_timeout(patience).is_err() {
        WAITED_IN_VAIN.store(true, Ordering::Relaxed);
        panic!("nothing new in {patience:?}");
    }
}

/// A folder of its own for one test, removed at the end.
pub struct TestFolder(PathBuf);

impl TestFolder {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-library-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("songs")).unwrap();
        Self(path)
    }

    pub fn songs(&self) -> PathBuf {
        self.0.join("songs")
    }

    pub fn data(&self) -> PathBuf {
        self.0.join("data")
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// A song is a text file with its title, artist and code on a line each. The words are in a
    /// second file, so that a song has two.
    pub fn write_song(&self, name: &str, details: &str) -> PathBuf {
        let path = self.songs().join(name).with_extension("song");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, details).unwrap();
        fs::write(path.with_extension("words"), "la la la").unwrap();
        path
    }

    /// The same with an ending that the reader only knows with help.
    pub fn write_other_song(&self, name: &str, details: &str) -> PathBuf {
        let song = self.write_song(name, details);
        let other = song.with_extension("other");
        fs::rename(song, &other).unwrap();
        other
    }

    pub fn write_words(&self, name: &str, words: &str) {
        fs::write(self.songs().join(name).with_extension("words"), words).unwrap();
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The time of the tests, in the middle of the history of a party.
pub const NOW: Now = Now {
    seconds: 1000,
    day: 0,
};

/// Reads the songs of [`TestFolder`] and remembers which.
#[derive(Clone, Default)]
pub struct TestReader {
    reads: Arc<Mutex<Vec<PathBuf>>>,
    /// When there is one, each read waits for a turn.
    turns: Option<Arc<Mutex<Receiver<()>>>>,
    waiting: Arc<AtomicU32>,
    scans: Arc<AtomicU32>,
    /// What reads the files that end in `other`, while something does.
    helper: Arc<Mutex<Option<String>>>,
    /// Each read of such a file ends without an answer.
    pub cancels: Arc<AtomicBool>,
    /// The songs that are there and cannot be read, as when a service has them only in the cloud.
    pub in_the_cloud: Arc<Mutex<HashSet<PathBuf>>>,
    /// It takes a file that is out of reach for a mistake in the song: without its words a song is
    /// none, and every read that fails is a broken file.
    pub is_careless: bool,
    /// It refuses every song with a code, as a newer reader may.
    pub refuses_codes: bool,
    pauses: Arc<Mutex<Pauses>>,
}

/// The time that scans wait, which passes at once.
#[derive(Default)]
struct Pauses {
    time: Duration,
    /// What happens in the next one.
    next: Option<Box<dyn FnOnce() + Send>>,
}

impl TestReader {
    pub fn with_turns() -> (Self, mpsc::Sender<()>) {
        let (give, turns) = mpsc::channel();
        let turns = Some(Arc::new(Mutex::new(turns)));
        let reader = Self {
            turns,
            ..Self::default()
        };
        (reader, give)
    }

    /// Until a read waits for its turn.
    pub fn wait_for_read(&self) {
        let end = Instant::now() + PATIENCE;
        while self.waiting.load(Ordering::Acquire) == 0 {
            assert!(Instant::now() < end, "nothing was read");
            std::thread::yield_now();
        }
    }

    /// How many scans started.
    pub fn scans(&self) -> u32 {
        self.scans.load(Ordering::Acquire)
    }

    /// Something else reads the files that end in `other` from now on, or nothing does.
    pub fn use_helper(&self, name: Option<&str>) {
        *self.helper.lock().unwrap() = name.map(str::to_owned);
    }

    /// Does this when a scan waits for the next time.
    pub fn in_next_pause(&self, event: impl FnOnce() + Send + 'static) {
        self.pauses.lock().unwrap().next = Some(Box::new(event));
    }

    /// How long scans waited since the last call.
    pub fn take_paused(&self) -> Duration {
        std::mem::take(&mut self.pauses.lock().unwrap().time)
    }

    fn pause(&self, time: Duration) {
        let mut pauses = self.pauses.lock().unwrap();
        pauses.time += time;
        let next = pauses.next.take();
        drop(pauses);
        if let Some(event) = next {
            event();
        }
    }

    /// The names of the songs read since the last call.
    pub fn take_reads(&self) -> Vec<String> {
        let reads = std::mem::take(&mut *self.reads.lock().unwrap());
        let name = |path: &PathBuf| path.file_stem().unwrap().to_str().unwrap().to_owned();
        reads.iter().map(name).collect()
    }
}

impl SongReader for TestReader {
    fn scan_starts(&self) {
        self.scans.fetch_add(1, Ordering::Release);
    }

    fn files(&self, path: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
        let extension = path.extension()?;
        assert_ne!(extension, "panic", "a mistake in the reader");
        if extension != "song" && self.helper(path).is_none() {
            return None;
        }
        let words = path.with_extension("words");
        Some(if words.exists() {
            Ok(vec![path.to_owned(), words])
        } else if self.is_careless {
            return None;
        } else {
            Err(ReadError::Broken("no words".to_owned()))
        })
    }

    fn helper(&self, path: &Path) -> Option<String> {
        let is_other = path.extension().is_some_and(|ending| ending == "other");
        self.helper.lock().unwrap().clone().filter(|_| is_other)
    }

    fn read(
        &self,
        path: &Path,
        helper: Option<&str>,
        encoding: Option<&str>,
    ) -> Result<SongDetails, ReadError> {
        assert_eq!(helper, self.helper(path).as_deref());
        if helper.is_some() && self.cancels.load(Ordering::Acquire) {
            return Err(ReadError::Cancelled);
        }
        if let Some(turns) = &self.turns {
            self.waiting.fetch_add(1, Ordering::Release);
            let _ = turns.lock().unwrap().recv();
        }
        self.reads.lock().unwrap().push(path.to_owned());
        let unreadable = |_| match self.is_careless {
            true => ReadError::Broken("broken".to_owned()),
            false => ReadError::Unreadable("unreadable".to_owned()),
        };
        if self.in_the_cloud.lock().unwrap().contains(path) {
            return Err(ReadError::Unreadable("in the cloud".to_owned()));
        }
        let text = fs::read_to_string(path).map_err(unreadable)?;
        let words = fs::read(path.with_extension("words")).map_err(unreadable)?;
        assert_ne!(text, "panic", "a mistake in the reader");
        let mut lines = text.lines().map(str::to_owned);
        let title = lines.next().ok_or(ReadError::Broken("empty".to_owned()))?;
        if self.refuses_codes && text.lines().count() > 2 {
            return Err(ReadError::Broken("refused".to_owned()));
        }
        Ok(SongDetails {
            title: encoding.map_or(title.clone(), |encoding| format!("{title} ({encoding})")),
            artist: lines.next(),
            code: lines.next(),
            lyrics: String::from_utf8_lossy(&words).into_owned(),
        })
    }
}

pub struct TestLibrary {
    pub library: Library,
    news: Vec<News>,
    changed: Receiver<()>,
}

impl TestLibrary {
    pub fn open(folder: &TestFolder, reader: &TestReader) -> Self {
        Self::try_open(&folder.data(), reader).unwrap()
    }

    pub fn try_open(data: &Path, reader: &TestReader) -> Result<Self, OpenError> {
        let (notify, changed) = mpsc::channel();
        let clock = reader.clone();
        let notify = move || {
            let _ = notify.send(());
        };
        let pause = move |time| clock.pause(time);
        let library = Library::open_with_pause(data, reader.clone(), notify, pause)?;
        Ok(Self {
            library,
            news: Vec::new(),
            changed,
        })
    }

    /// A library that has the songs of the folder.
    pub fn with_songs(folder: &TestFolder, reader: &TestReader) -> Self {
        let mut library = Self::open(folder, reader);
        library.library.add_folder(&folder.songs());
        library.wait_for_scan();
        library
    }

    /// Takes in what is new until the check is true.
    pub fn wait_until(&mut self, check: impl Fn(&Library) -> bool) {
        loop {
            self.news.extend(self.library.update());
            if check(&self.library) {
                return;
            }
            wait_for_signal(&self.changed);
        }
    }

    /// Whether the interface was told that something is new since the last call.
    pub fn take_signals(&mut self) -> bool {
        self.changed.try_iter().count() > 0
    }

    pub fn wait_for_news(&mut self) -> News {
        while self.news.is_empty() {
            wait_for_signal(&self.changed);
            self.news.extend(self.library.update());
        }
        self.news.remove(0)
    }

    pub fn wait_for_scan(&mut self) -> ScanProgress {
        match self.wait_for_news() {
            News::ScanFinished(progress) => progress,
            other => panic!("{other:?}"),
        }
    }

    pub fn scan(&mut self) -> ScanProgress {
        self.library.scan();
        self.wait_for_scan()
    }

    pub fn titles(&self, search: &str) -> Vec<String> {
        let songs = self.library.search(search);
        songs.iter().map(|song| song.title.clone()).collect()
    }

    /// The titles of the songs that cannot be sung now.
    pub fn unavailable(&self) -> Vec<String> {
        let songs = self.library.search("");
        let gone = songs.iter().filter(|song| !song.is_available);
        gone.map(|song| song.title.clone()).collect()
    }

    pub fn skipped(&self) -> Vec<(String, String)> {
        let name = |path: &Path| path.file_stem().unwrap().to_str().unwrap().to_owned();
        self.library
            .skipped()
            .map(|(path, reason)| (name(path), reason.to_owned()))
            .collect()
    }
}
