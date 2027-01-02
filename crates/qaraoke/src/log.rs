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

use crate::{
    player::Trouble,
    reader::Fault,
    report::Report,
    system::{self, VERSION},
    updates::UpdateTrouble,
};
use files::{Before, Files, Mark, problem_text, time};
use place::{Place, problem_code};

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
    /// A plugin gave no song for a file. This comes once for each kind while the plugin is on.
    Plugin(Fault),
    /// A plugin that was on last time is not, because our copy of it is gone or is not what it was.
    PluginLost,
    /// A plugin reached a limit on file after file, and the scan asks it no more.
    PluginGivenUp,
    /// The script of a plugin was stopped until the next song. Only the kind of the reason: an error can hold a line of the lyrics.
    ScriptStopped(&'static str),
    /// A script wanted to do more in a minute than it may. Only the kind of the first thing that was too much.
    ScriptTooBusy(&'static str),
    /// With the frames in its buffers, when they are known. After one that was lost, this says how long it was
    /// silent.
    SpeakerOpened(Option<u32>),
    LibraryInUse,
    LibraryIsNewer,
    LibraryFolder(io::ErrorKind),
    LibraryNotOpened,
    LibraryReplaced,
    LibraryNotSaved,
    /// A newer version is installed when the app closes.
    UpdateReady,
    NoUpdate(UpdateTrouble),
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

impl Event {
    /// The ones that always have the same text.
    fn text(&self) -> Option<&'static str> {
        Some(match self {
            Self::PluginLost => "a plugin that was on is missing or damaged",
            Self::LibraryInUse => "the library is in use by another Qaraoke",
            Self::LibraryIsNewer => "the library is from a newer version",
            Self::LibraryNotOpened => "the library cannot be opened",
            Self::LibraryReplaced => "the library was damaged, a new one is in use",
            Self::LibraryNotSaved => "changes in the library are not saved",
            Self::UpdateReady => "a newer version is ready",
            // Each one is named, so that a new event does not compile without a text.
            Self::Trouble(_)
            | Self::Plugin(_)
            | Self::PluginGivenUp
            | Self::ScriptStopped(_)
            | Self::ScriptTooBusy(_)
            | Self::SpeakerOpened(_)
            | Self::LibraryFolder(_)
            | Self::NoUpdate(_) => return None, // untested: `fmt` has these itself
        })
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Trouble(trouble) => write!(f, "trouble: {trouble:?}"),
            Self::Plugin(fault) => write!(f, "a plugin did not read a file: {fault:?}"),
            Self::PluginGivenUp => {
                f.write_str("a plugin reached a limit on many files, the scan stops asking it")
            }
            Self::ScriptStopped(why) => write!(f, "a script was stopped: {why}"),
            Self::ScriptTooBusy(act) => write!(f, "a script does too much in a minute: {act}"),
            Self::SpeakerOpened(frames) => f.write_str(&speaker_opened(*frames)),
            Self::LibraryFolder(kind) => {
                write!(f, "the folder of the library cannot be used: {kind:?}")
            }
            Self::NoUpdate(trouble) => write!(f, "no update: {trouble}"),
            _ => f.write_str(self.text().unwrap_or_default()),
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
    /// A problem from before this is not about what somebody reports now.
    since: Timestamp,
    jobs: Sender<Job>,
}

enum Job {
    Write(String),
    /// Answers whether everything is gone.
    Delete(async_channel::Sender<bool>),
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

/// The last run did not end normally.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfinished {
    /// The code of the panic that ended it, when it was one.
    pub code: Option<String>,
}

/// Starts the log in this folder, and from then on panics leave a problem file there. The app has one
/// log, so only the first call does something. Gives how the last run ended when that was not normal.
pub fn start(folder: &Path) -> Option<Unfinished> {
    if LOG.get().is_some() {
        return None;
    }
    let files = Files::new(folder);
    let now = Timestamp::now();
    let before = Mark::put(folder, now).ok();
    let since = match &before {
        // The power went before the time was on the disk, and no panic did that.
        Some(Before::DidNotClose(_, began)) => began.unwrap_or(now),
        _ => now,
    };
    let system = system::name();
    let (jobs, list) = mpsc::channel();
    let log = Log {
        files: files.clone(),
        system: system.clone(),
        since,
        jobs,
    };
    if LOG.set(log).is_err() {
        return None;
    }
    let code = files.last_problem(since).and_then(|report| report.code);
    hook_panics();
    send(format!("Qaraoke {VERSION} starts on {system}"));
    let (mark, unfinished) = match before {
        Some(Before::Closed(mark)) => (Some(mark), None),
        Some(Before::DidNotClose(mark, began)) => {
            let began = began.map(|began| format!(" that started at {}", time(began)));
            let began = began.unwrap_or_default();
            send(format!("the last run{began} did not end normally"));
            (Some(mark), Some(Unfinished { code }))
        }
        Some(Before::StillRuns) => {
            send("another Qaraoke is open".to_owned());
            (None, None)
        }
        None => (None, None),
    };
    // Without the thread there is no log, but a panic still leaves its file.
    let _ = thread::Builder::new()
        .name("log".to_owned())
        .spawn(move || write_jobs(&files, &list, mark));
    unfinished
}

pub fn write(event: Event) {
    send(event.to_string());
}

/// What there is to report now. The last problem is in it when it came in this run, or ended the last one. This
/// reads files.
pub fn report() -> Report {
    let problem = LOG.get().and_then(|log| log.files.last_problem(log.since));
    problem.unwrap_or_default()
}

/// Deletes the log and the problem files. The answer is whether they are gone, and there is none without a log.
pub fn delete() -> async_channel::Receiver<bool> {
    let (done, is_done) = async_channel::bounded(1);
    if let Some(log) = LOG.get() {
        let _ = log.jobs.send(Job::Delete(done));
    }
    is_done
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
            Ok(Job::Delete(done)) => {
                let is_gone = files.delete().is_ok();
                // The log says which version ran on which system, also after this.
                let system = system::name();
                write(&format!(
                    "the log was deleted. Qaraoke {VERSION} goes on on {system}"
                ));
                let _ = done.try_send(is_gone);
            }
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
    let report = Report {
        version: VERSION.to_owned(),
        system: log.system.clone(),
        code: Some(code.clone()),
        plugins: 0,
    };
    let text = problem_text(&report, time(now), place);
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
        let trouble = Event::Trouble(Trouble::Song(Problem::NoLyrics.into()));
        assert_eq!(trouble.to_string(), "trouble: Song(File(NoLyrics))");
        let no_update = Event::NoUpdate(UpdateTrouble::NoList).to_string();
        assert!(no_update.starts_with("no update: the list"), "{no_update}");
        let ready = Event::UpdateReady.to_string();
        assert_eq!(ready, "a newer version is ready");
        let lost = Event::PluginLost.to_string();
        assert_eq!(lost, "a plugin that was on is missing or damaged");
        let given_up = Event::PluginGivenUp.to_string();
        assert!(
            given_up.starts_with("a plugin reached a limit"),
            "{given_up}"
        );
        let stopped = Event::ScriptStopped("late").to_string();
        assert_eq!(stopped, "a script was stopped: late");
        let too_busy = Event::ScriptTooBusy("say").to_string();
        assert_eq!(too_busy, "a script does too much in a minute: say");
        let opened = [None, Some(2048)].map(|frames| Event::SpeakerOpened(frames).to_string());
        assert_eq!(opened[0], "a speaker is open");
        assert_eq!(opened[1], "a speaker is open, 2048 frames in a buffer");
    }
}
