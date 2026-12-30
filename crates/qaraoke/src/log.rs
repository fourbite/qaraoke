//! The log and the problem files, for somebody who wants to know why the app closed or went silent. What
//! goes in, and what never does, is in `docs/architecture.md`.
//!
//! Nothing here can fail for the caller: without a place for the log, the app goes on without one.

mod files;
mod place;

use std::{
    cell::Cell,
    fmt, io,
    panic::{self, Location},
    path::Path,
    ptr,
    sync::{
        OnceLock,
        atomic::{AtomicPtr, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

use jiff::Timestamp;
use qaraoke_library::{News, OpenError};
use qaraoke_song::{Catcher, take_catcher};

use crate::{player::Trouble, system};
use files::{Before, Files, Mark, time};
use place::{Place, problem_code};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How often the log thread looks for a panic in the audio callback, which cannot wake it.
const LOOK: Duration = Duration::from_secs(1);

/// How long the app waits for a slow disk when it closes.
const PATIENCE: Duration = Duration::from_secs(1);

/// What the app writes to the log. There is no text in it, because a text can be a title, a name or a
/// path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A song or the sound did not work.
    Trouble(Trouble),
    /// With the frames in its buffers, when they are known. After one that was lost, this says how long it was
    /// silent.
    SpeakerOpened(Option<u32>),
    LibraryInUse,
    LibraryIsNewer,
    LibraryFolder(io::ErrorKind),
    LibraryNotOpened,
    LibraryReplaced,
    LibraryNotSaved,
}

impl Event {
    pub fn of_news(news: &News) -> Option<Self> {
        match news {
            News::ScanFinished(_) => None,
            News::DatabaseReplaced(_) => Some(Self::LibraryReplaced),
            News::NotSaved(_) => Some(Self::LibraryNotSaved),
        }
    }
}

impl From<&OpenError> for Event {
    fn from(error: &OpenError) -> Self {
        match error {
            OpenError::InUse => Self::LibraryInUse,
            OpenError::Newer => Self::LibraryIsNewer,
            OpenError::Io(error) => Self::LibraryFolder(error.kind()),
            OpenError::Database(_) => Self::LibraryNotOpened,
        }
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Trouble(trouble) => write!(f, "trouble: {trouble:?}"),
            Self::SpeakerOpened(frames) => f.write_str(&speaker_opened(*frames)),
            Self::LibraryInUse => f.write_str("the library is in use by another Qaraoke"),
            Self::LibraryIsNewer => f.write_str("the library is from a newer version"),
            Self::LibraryFolder(kind) => {
                write!(f, "the folder of the library cannot be used: {kind:?}")
            }
            Self::LibraryNotOpened => f.write_str("the library cannot be opened"),
            Self::LibraryReplaced => f.write_str("the library was damaged, a new one is in use"),
            Self::LibraryNotSaved => f.write_str("changes in the library are not saved"),
        }
    }
}

fn speaker_opened(frames: Option<u32>) -> String {
    let buffer = frames.map(|frames| format!(", {frames} frames in a buffer"));
    format!("a speaker is open{}", buffer.unwrap_or_default())
}

struct Log {
    files: Files,
    system: String,
    jobs: Sender<Job>,
}

enum Job {
    Write(String),
    /// Answers when everything is written and the mark is gone.
    End(Sender<()>),
}

/// A panic hook has nothing else to go by.
static LOG: OnceLock<Log> = OnceLock::new();

/// Where the audio callback panicked, until the log thread takes it.
static CALLBACK_PANIC: AtomicPtr<Location<'static>> = AtomicPtr::new(ptr::null_mut());

thread_local! {
    /// The first panic of a thread is the one that counts. The next ones come from ending it.
    static HAS_PANICKED: Cell<bool> = const { Cell::new(false) };
}

/// Starts the log in this folder, and from then on panics leave a problem file there. The app has one
/// log, so only the first call does something.
pub fn start(folder: &Path) {
    let files = Files::new(folder);
    let system = system::name();
    let (jobs, list) = mpsc::channel();
    let log = Log {
        files: files.clone(),
        system: system.clone(),
        jobs,
    };
    if LOG.set(log).is_err() {
        return;
    }
    hook_panics();
    let mark = put_mark(folder);
    send(format!("Qaraoke {VERSION} starts on {system}"));
    // Without the thread there is no log, but a panic still leaves its file.
    let _ = thread::Builder::new()
        .name("log".to_owned())
        .spawn(move || write_jobs(&files, &list, mark));
}

fn put_mark(folder: &Path) -> Option<Mark> {
    match Mark::put(folder, Timestamp::now()).ok()? {
        Before::Closed(mark) => Some(mark),
        Before::DidNotClose(mark, began) => {
            let began = began.map(|began| format!(" that started at {}", time(began)));
            let began = began.unwrap_or_default();
            send(format!("the last run{began} did not end normally"));
            Some(mark)
        }
        Before::StillRuns => {
            send("another Qaraoke is open".to_owned());
            None
        }
    }
}

pub fn write(event: Event) {
    send(event.to_string());
}

/// The app closes normally. The next start finds nothing to tell.
pub fn end() {
    let (done, is_done) = mpsc::channel();
    if let Some(log) = LOG.get()
        && log.jobs.send(Job::End(done)).is_ok()
    {
        let _ = is_done.recv_timeout(PATIENCE);
    }
}

fn send(text: String) {
    if let Some(log) = LOG.get() {
        // After the end there is nobody to take it.
        let _ = log.jobs.send(Job::Write(text));
    }
}

/// The log thread.
fn write_jobs(files: &Files, list: &Receiver<Job>, mark: Option<Mark>) {
    let write = |text: &str| {
        let _ = files.log(Timestamp::now(), text);
    };
    loop {
        let job = list.recv_timeout(LOOK);
        if let Some(text) = take_callback_panic() {
            write(&text);
        }
        match job {
            Ok(Job::Write(text)) => write(&text),
            Ok(Job::End(done)) => {
                write("closed");
                let _ = mark.map(Mark::remove);
                let _ = done.send(());
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn hook_panics() {
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let place = info.location();
        match (take_catcher(), place) {
            (Some(Catcher::AudioCallback), place) => {
                // No memory, no lock, no file, and no message on the terminal either.
                let place = place.map_or(ptr::null(), ptr::from_ref);
                CALLBACK_PANIC.store(place.cast_mut(), Ordering::Release);
                return;
            }
            (Some(Catcher::Background), Some(place)) => {
                send(describe("a panic was caught", place));
            }
            (None, Some(place)) if !HAS_PANICKED.replace(true) => keep_problem(place),
            _ => {}
        }
        before(info);
    }));
}

fn describe(what: &str, place: &Location) -> String {
    let place = Place::new(place);
    let code = problem_code(VERSION, &place);
    format!("{what} at {place} ({code})")
}

fn take_callback_panic() -> Option<String> {
    let place = CALLBACK_PANIC.swap(ptr::null_mut(), Ordering::Acquire);
    // SAFETY: it is null or comes from a reference that lives as long as the app.
    let place = unsafe { place.as_ref() }?;
    Some(describe("a panic was caught in the audio callback", place))
}

/// The process may end right after this, so it does not wait for the log thread.
fn keep_problem(place: &Location) {
    let Some(log) = LOG.get() else {
        return;
    };
    let now = Timestamp::now();
    let line = describe("a panic", place);
    let place = Place::new(place);
    let code = problem_code(VERSION, &place);
    let (system, time) = (&log.system, time(now));
    let text = format!(
        "Qaraoke {VERSION}\nSystem: {system}\nTime: {time}\nPlace: {place}\nCode: {code}\n"
    );
    let _ = log.files.write_problem(now, &code, &text);

    // It may be the one that led to this.
    if let Some(text) = take_callback_panic() {
        let _ = log.files.log_at_once(now, &text);
    }
    let _ = log.files.log_at_once(now, &line);
}

#[cfg(test)]
mod tests {
    use qaraoke_library::ScanProgress;
    use qaraoke_song::Problem;

    use super::*;

    #[test]
    fn an_event_never_has_the_text_of_an_error() {
        let secret = "/Songs of Aunt Malee/Moonlit Durian.kar";
        let io = io::Error::new(io::ErrorKind::PermissionDenied, secret);
        let errors = [
            (OpenError::Io(io), "PermissionDenied"),
            (OpenError::Database(secret.into()), "cannot be opened"),
            (OpenError::InUse, "in use"),
            (OpenError::Newer, "newer version"),
        ];
        let news = [
            (News::DatabaseReplaced(secret.into()), "damaged"),
            (News::NotSaved(secret.to_owned()), "not saved"),
        ];
        let errors = errors.iter().map(|(error, part)| (error.into(), *part));
        let news = news.iter();
        let news = news.map(|(news, part)| (Event::of_news(news).unwrap(), *part));
        for (event, part) in errors.chain(news) {
            let text = event.to_string();
            assert!(text.contains(part), "{text}");
            assert!(!text.contains("Malee"), "{text}");
        }
        let finished = News::ScanFinished(ScanProgress::default());
        assert_eq!(Event::of_news(&finished), None);
        let trouble = Event::Trouble(Trouble::Song(Problem::NoLyrics));
        assert_eq!(trouble.to_string(), "trouble: Song(NoLyrics)");
        let opened = [None, Some(2048)].map(|frames| Event::SpeakerOpened(frames).to_string());
        assert_eq!(opened[0], "a speaker is open");
        assert_eq!(opened[1], "a speaker is open, 2048 frames in a buffer");
    }
}
