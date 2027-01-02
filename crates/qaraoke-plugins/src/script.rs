//! A script at work: its thread, what it has to hear, and the last picture that is whole. docs/plugins.md says what a script
//! hears and draws.
//!
//! Nothing waits for a script. The thread that draws takes the last picture, and the one of a script ends by itself soon after
//! nobody needs it any more.

mod check;
mod cut;
mod engine;
mod event;
mod guard;
mod lines;
mod look;
mod outline;
mod pace;
mod picture;
mod reading;
mod running;
mod small;
#[cfg(test)]
mod tests;
mod values;
pub mod words;
mod work_time;

use std::{
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use qaraoke_song::{Catcher, catch};

use crate::package::shown;
pub use check::{Checked, Failed, KB, Limit, MB, Measured, Song, Used, WORDS, check};
pub use event::{Event, What};
pub use lines::Mistake;
pub use look::{Area, Layer, Look, Shown, Wanted, Words, colors};
pub use outline::{Outline, Screen, text_size};
pub use picture::{Drawn, Form, Lyrics, Moment, Part, Picture, Place, Point, Rgb};
pub use running::try_out;
use running::{Heard, Missed, Running};
pub use small::{Copies, ImagePixels};
pub use work_time::Clock;

/// So many answers in a row that are late or wrong, and the script is stopped.
const MISSES: usize = 3;

/// So many in a minute, also when there are good answers between them, and it is stopped too. Otherwise one that is slow every
/// third time keeps a part of the computer busy for the whole song.
const MISSES_IN_A_MINUTE: usize = 10;
const MINUTE: Duration = Duration::from_secs(60);

/// How long a script may work on one answer.
const ANSWER: Duration = Duration::from_millis(50);

/// The same for the start of each song, when it draws everything. The first one has loading the script in it.
const START: Duration = Duration::from_millis(500);

/// How much more memory each late answer takes from a script that wants all of it. Filling its 32 MB takes far longer than an
/// answer may, so it never gets as far as an error.
const GREEDY: usize = 1024 * 1024;

/// What can wait to be heard. A script that is so far behind misses the rest.
const MOST_WAITING: usize = 32;

/// Why there is no answer, and in the end why a script was stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Miss {
    /// It took too long, and ended when it was told to.
    Late,
    /// It took too long, and does not end.
    Stuck,
    TooMuchMemory,
    /// What the script threw, as a plain text on one line.
    Threw(String),
    /// What it answered is not a picture. The text says what is wrong.
    Wrong(String),
    /// The engine itself cannot go on.
    Broken,
}

impl Miss {
    /// For a log. It has nothing in it that came from the script, because that can be a line of the lyrics.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Late => "late",
            Self::Stuck => "stuck",
            Self::TooMuchMemory => "too much memory",
            Self::Threw(_) => "threw an error",
            Self::Wrong(_) => "no picture",
            Self::Broken => "the engine cannot go on",
        }
    }

    /// Out of memory is a thing that a script can throw, and also catch. When it catches it, it goes on with what it has.
    fn thrown(text: &str, is_late: bool) -> Self {
        // A full memory makes everything slow, so it says more than that the answer is late.
        if text.contains(engine::NO_MEMORY) {
            Self::TooMuchMemory
        } else if is_late {
            Self::Late
        } else {
            Self::Threw(shown(text))
        }
    }

    /// The box cannot be asked again after this.
    fn needs_fresh_box(&self) -> bool {
        matches!(self, Self::Stuck | Self::Broken)
    }
}

/// What a script is made of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub text: String,
    /// The names of the pictures in the package.
    pub images: Vec<String>,
}

impl Source {
    /// The picture that an answer is, when nothing is wrong with it. For tests: the thread of a script reads its own answers.
    pub fn read(&self, answer: &serde_json::Value) -> Option<Picture> {
        Picture::read(answer, &Picture::default(), &self.images, false).ok()
    }
}

/// A script that runs. It is stopped when this is dropped.
pub struct Script {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    news: Condvar,
    is_over: AtomicBool,
}

#[derive(Default)]
struct State {
    /// Each with the number of the song that it is about.
    to_hear: VecDeque<(Event, u32)>,
    picture: Option<Arc<Picture>>,
    is_busy: bool,
    end: Option<Miss>,
    /// The last thing that went wrong, also when it goes on.
    mistake: Option<Mistake>,
    /// How many songs have started. An answer to something in the song before comes too late.
    song: u32,
}

impl Script {
    /// `news` is called on another thread, after each picture and when the script is stopped.
    pub fn start(source: Source, clock: Clock, news: impl Fn() + Send + Sync + 'static) -> Self {
        Self::start_after(Vec::new(), source, clock, news)
    }

    /// The same for one that takes the place of another one. It hears first what that one heard, to remember the same. Nobody
    /// sees what it answers to that.
    pub fn start_after(
        past: Vec<Event>,
        source: Source,
        clock: Clock,
        news: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let news: Arc<dyn Fn() + Send + Sync> = Arc::new(news);
        let shared = Arc::new(Shared::default());
        shared.lock().is_busy = true;
        let worker = Worker {
            shared: shared.clone(),
            past,
            source: Arc::new(source),
            clock,
            news: news.clone(),
            start: None,
            line: None,
            has_fresh_box: true,
            last: Picture::default(),
            song: 0,
            misses: 0,
            missed: VecDeque::new(),
            is_greedy: true,
        };
        let thread = thread::Builder::new().name("script".to_owned());
        let of_thread = shared.clone();
        let of_start = news.clone();
        let run = move || {
            if catch(Catcher::Background, || worker.run()).is_none() {
                of_thread.end(Miss::Broken);
                news();
            }
        };
        if thread.spawn(run).is_err() {
            // untested: only a computer without room for a thread gets here
            shared.end(Miss::Broken);
            // untested: the same
            of_start();
        }
        Self { shared }
    }

    /// Never waits for the script.
    pub fn tell(&self, event: Event) {
        let mut state = self.shared.lock();
        if state.end.is_some() {
            return;
        }
        if event.begins_song() {
            // Its picture is about the song before, and so is what it did not hear yet of that.
            state.picture = None;
            state.song += 1;
            state
                .to_hear
                .retain(|(it, _)| matches!(it.what, What::Points { .. }));
        }
        state
            .to_hear
            .retain(|(waiting, _)| !event.replaces(waiting));
        if state.to_hear.len() < MOST_WAITING || matches!(event.what, What::Start { .. }) {
            let song = state.song;
            state.to_hear.push_back((event, song));
            self.shared.news.notify_one();
        }
    }

    /// The last whole picture. There is none any more after the end.
    pub fn picture(&self) -> Option<Arc<Picture>> {
        self.shared.lock().picture.clone()
    }

    /// Why the script was stopped.
    pub fn end(&self) -> Option<Miss> {
        self.shared.lock().end.clone()
    }

    /// The last thing that went wrong, for the one who makes the script.
    pub fn mistake(&self) -> Option<Mistake> {
        self.shared.lock().mistake.clone()
    }

    /// Whether everything that it was told is answered. For tests and measurements: nothing in the app waits for that.
    pub fn is_idle(&self) -> bool {
        let state = self.shared.lock();
        state.end.is_some() || (state.to_hear.is_empty() && !state.is_busy)
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        self.shared.is_over.store(true, Ordering::Relaxed);
        // With the lock, so that a thread that is about to wait hears it.
        let _state = self.shared.lock();
        self.shared.news.notify_one();
    }
}

impl Shared {
    /// It is only held to move something in or out.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn end(&self, miss: Miss) {
        let mut state = self.lock();
        (state.end, state.picture) = (Some(miss), None);
        state.to_hear.clear();
    }

    fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }

    /// Waits for the next event, and gives the song that it is about. `None` when nobody needs the script any more.
    fn next(&self) -> Option<(Event, u32)> {
        let mut state = self.lock();
        while !self.is_over() {
            if let Some(next) = state.to_hear.pop_front() {
                state.is_busy = true;
                return Some(next);
            }
            state.is_busy = false;
            state = self
                .news
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        None
    }
}

struct Worker {
    shared: Arc<Shared>,
    /// What each box hears first.
    past: Vec<Event>,
    source: Arc<Source>,
    clock: Clock,
    news: Arc<dyn Fn() + Send + Sync>,
    /// The last ones that it heard, for a fresh box and after a miss.
    start: Option<Event>,
    line: Option<Event>,
    /// The last whole picture, from which the next one can keep something.
    last: Picture,
    /// The song of the last thing that it heard. Another one can be on by now.
    song: u32,
    /// Once in a song.
    has_fresh_box: bool,
    /// In a row.
    misses: usize,
    /// When it missed in the last minute, on the clock on the wall.
    missed: VecDeque<Instant>,
    /// Each of them took much more memory.
    is_greedy: bool,
}

impl Worker {
    fn run(mut self) {
        loop {
            match self.work() {
                Ok(()) => return,
                Err(miss) if miss.needs_fresh_box() && self.has_fresh_box => {
                    self.has_fresh_box = false;
                    self.misses = 0;
                }
                Err(miss) if self.end(&miss) => break,
                // A new song has begun, and it goes on with that.
                Err(_) => {}
            }
            if self.shared.is_over() {
                return;
            }
        }
        (self.news)();
    }

    /// Stops it for the song in which it missed. Gives `false` when that one is over.
    fn end(&self, miss: &Miss) -> bool {
        let is_on = self.shared.lock().song == self.song;
        if is_on {
            self.shared.end(miss.clone());
        }
        is_on
    }

    /// Runs the script in one box, until nobody needs it any more or it cannot go on.
    fn work(&mut self) -> Result<(), Miss> {
        engine::module();
        let shared = self.shared.clone();
        let song = shared.lock().song;
        if song != self.song {
            self.begin_song(song);
        }
        let (clock, source) = (self.clock.clone(), self.source.clone());
        let script = Running::new(&source, &clock, &shared.is_over);
        // Without its function there is nothing to ask again.
        let mut script = script.map_err(|missed| self.tell_mistake(missed))?;
        self.last = Picture::default();
        self.hear_past(&mut script)?;
        let mut again = self.to_tell_again();
        while let Some((event, is_again)) = self.next(&mut again) {
            match script.hear(&event, &self.last) {
                Ok(Heard { picture, .. }) => self.take(picture, is_again),
                Err(missed) => {
                    self.miss(missed)?;
                    again = self.to_tell_again();
                }
            }
        }
        Ok(())
    }

    /// What is wrong in an answer to this shows again when it hears the song that is on.
    fn hear_past(&self, script: &mut Running) -> Result<(), Miss> {
        for event in &self.past {
            match script.hear(event, &Picture::default()) {
                Err((Mistake { miss, .. }, _)) if miss.needs_fresh_box() => return Err(miss),
                _ => {}
            }
        }
        Ok(())
    }

    /// An answer without anything wrong. Those that it was asked for again do not make the misses before them forgotten.
    fn take(&mut self, picture: Option<Picture>, is_again: bool) {
        if !is_again {
            self.misses = 0;
        }
        if let Some(picture) = picture {
            self.last = picture;
            self.show();
        }
    }

    /// Nothing from the song before counts any more.
    fn begin_song(&mut self, song: u32) {
        (self.song, self.start, self.line) = (song, None, None);
        (self.has_fresh_box, self.misses) = (true, 0);
        self.last = Picture::default();
        self.missed.clear();
    }

    fn remember(&mut self, event: &Event) {
        let mut event = event.clone();
        match &mut event.what {
            What::Start { is_new_song, .. } => {
                // It is no new song when it is told again.
                *is_new_song = false;
                self.start = Some(event);
            }
            What::Line { .. } => self.line = Some(event),
            _ => {}
        }
    }

    /// What it draws only once may be what it lost with a miss, or with the box before.
    fn to_tell_again(&self) -> VecDeque<Event> {
        self.start.iter().chain(&self.line).cloned().collect()
    }

    /// The next event, and whether it is told again. `None` when nobody needs the script any more.
    fn next(&mut self, again: &mut VecDeque<Event>) -> Option<(Event, bool)> {
        // Nobody needs the song before again.
        if self.shared.lock().song != self.song {
            again.clear();
        }
        if let Some(event) = again.pop_front() {
            return Some((event, true));
        }
        let (event, song) = self.shared.next()?;
        // The start of a song may be gone, when another one came before it was heard.
        if song != self.song {
            self.begin_song(song);
        }
        self.remember(&event);
        Some((event, false))
    }

    /// Unless another song is on by now.
    fn show(&self) {
        let mut state = self.shared.lock();
        if state.song == self.song {
            state.picture = Some(Arc::new(self.last.clone()));
            drop(state);
            (self.news)();
        }
    }

    /// Gives the reason when this was one too many.
    fn miss(&mut self, missed: Missed) -> Result<(), Miss> {
        self.misses += 1;
        let now = (self.clock.wall)();
        self.missed.push_back(now);
        self.missed
            .retain(|missed| now.saturating_duration_since(*missed) < MINUTE);
        let is_last = self.misses >= MISSES
            || self.missed.len() >= MISSES_IN_A_MINUTE
            || missed.0.miss.needs_fresh_box();
        let miss = self.tell_mistake(missed);
        if is_last {
            return Err(miss);
        }
        // Without an end and without a picture, nobody would look.
        (self.news)();
        Ok(())
    }

    /// Writes down what went wrong. One that is late and has taken much more memory with each miss wants all of it.
    fn tell_mistake(&mut self, (mut mistake, grown): Missed) -> Miss {
        self.is_greedy = grown >= GREEDY && (self.is_greedy || self.misses <= 1);
        if self.is_greedy && matches!(mistake.miss, Miss::Late | Miss::Stuck) {
            mistake.miss = Miss::TooMuchMemory;
        }
        let miss = mistake.miss.clone();
        self.shared.lock().mistake = Some(mistake);
        miss
    }
}
