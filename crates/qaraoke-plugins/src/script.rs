//! A script at work: its thread, what it has to hear, and the last picture that is whole. docs/plugins.md says what a script
//! hears and draws.
//!
//! Nothing waits for a script. The thread that draws takes the last picture, and the one of a script ends by itself soon after
//! nobody needs it any more.

mod cut;
mod engine;
mod event;
mod guard;
mod image_light;
mod light;
mod look;
mod pace;
mod picture;
mod reading;
#[cfg(test)]
mod tests;
mod values;
mod work_time;

use std::{
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use crate::package::shown;
pub use cut::cut;
use engine::{Allowance, ScriptBox};
pub use event::{Event, What};
pub use image_light::ImageLight;
pub use light::Outline;
pub use look::{Area, Layer, Look, Shown, Wanted, Words, colors};
pub use picture::{Drawn, Form, Lyrics, Moment, Part, Picture, Place, Point, Rgb};
pub use work_time::Clock;

/// So many answers in a row that are late or wrong, and the script is stopped.
const MISSES: usize = 3;

/// How long a script may work on one answer.
const ANSWER: Duration = Duration::from_millis(50);

/// The same until its first picture, for which nothing waits.
const FIRST_ANSWER: Duration = Duration::from_millis(500);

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
#[derive(Clone, Debug, Default)]
pub struct Source {
    pub text: String,
    /// The names of the pictures in the package.
    pub images: Vec<String>,
}

impl Source {
    /// The picture that an answer is, when nothing is wrong with it. For tests: the thread of a script reads its own answers.
    pub fn read(&self, answer: &serde_json::Value) -> Option<Picture> {
        Picture::read(answer, &Picture::default(), &self.images).ok()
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
    to_hear: VecDeque<Event>,
    picture: Option<Arc<Picture>>,
    is_busy: bool,
    end: Option<Miss>,
    /// How many songs have started. An answer to something in the song before comes too late.
    song: u32,
}

impl Script {
    /// `news` is called on another thread, after each picture and when the script is stopped.
    pub fn start(source: Source, clock: Clock, news: impl Fn() + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        shared.lock().is_busy = true;
        let worker = Worker {
            shared: shared.clone(),
            source,
            clock,
            news: Box::new(news),
            start: None,
            line: None,
            has_fresh_box: true,
            misses: 0,
            is_greedy: true,
        };
        let thread = thread::Builder::new().name("script".to_owned());
        if thread.spawn(move || worker.run()).is_err() {
            // untested: only a computer without room for a thread gets here
            shared.lock().end = Some(Miss::Broken);
        }
        Self { shared }
    }

    /// Never waits for the script.
    pub fn tell(&self, event: Event) {
        let mut state = self.shared.lock();
        if state.end.is_some() {
            return;
        }
        if matches!(
            event.what,
            What::Start {
                is_new_song: true,
                ..
            }
        ) {
            // Its picture is about the song before, and so is what it did not hear yet of that.
            state.picture = None;
            state.song += 1;
            state
                .to_hear
                .retain(|it| matches!(it.what, What::Points { .. }));
        }
        state.to_hear.retain(|waiting| !event.replaces(waiting));
        if state.to_hear.len() < MOST_WAITING || matches!(event.what, What::Start { .. }) {
            state.to_hear.push_back(event);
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

    fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }

    /// Waits for the next event, and gives the song that it is from. `None` when nobody needs the script any more.
    fn next(&self) -> Option<(Event, u32)> {
        let mut state = self.lock();
        while !self.is_over() {
            if let Some(event) = state.to_hear.pop_front() {
                state.is_busy = true;
                return Some((event, state.song));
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
    source: Source,
    clock: Clock,
    news: Box<dyn Fn() + Send>,
    /// The last ones that it heard, for a fresh box and after a miss.
    start: Option<Event>,
    line: Option<Event>,
    /// Once in a song.
    has_fresh_box: bool,
    /// In a row.
    misses: usize,
    /// Each of them took much more memory.
    is_greedy: bool,
}

impl Worker {
    fn run(mut self) {
        let end = loop {
            match self.work() {
                Ok(()) => return,
                Err(miss) if miss.needs_fresh_box() && self.has_fresh_box => {
                    self.has_fresh_box = false;
                    self.misses = 0;
                }
                Err(miss) => break miss,
            }
            if self.shared.is_over() {
                return;
            }
        };
        let mut state = self.shared.lock();
        (state.end, state.picture) = (Some(end), None);
        state.to_hear.clear();
        drop(state);
        (self.news)();
    }

    /// Runs the script in one box, until nobody needs it any more or it cannot go on.
    fn work(&mut self) -> Result<(), Miss> {
        engine::module();
        let shared = self.shared.clone();
        let clock = self.clock.clone();
        let first = Allowance::new(&clock, FIRST_ANSWER);
        let mut script = ScriptBox::new(&clock, &shared.is_over, &first)?;
        let before = script.memory();
        let loaded = script.load(&self.source.text, &first);
        // Without its function there is nothing to ask again.
        loaded.map_err(|miss| self.named(miss, script.memory() - before))?;

        let mut first = Some(first);
        let mut last = Picture::default();
        // What it draws only once may be what it lost with a miss, or with the box before.
        let mut again: VecDeque<Event> = self.start.iter().chain(&self.line).cloned().collect();
        loop {
            let is_again = !again.is_empty();
            let next = again.pop_front().map(|event| (event, shared.lock().song));
            let Some((event, song)) = next.or_else(|| shared.next()) else {
                return Ok(());
            };
            self.remember(&event);
            let before = script.memory();
            let allowed = first.take();
            let allowed = allowed.unwrap_or_else(|| Allowance::new(&clock, ANSWER));
            let answer = script.hear(&event.to_json(), &allowed);
            let picture = answer.and_then(|answer| self.read(answer, &last));
            match picture {
                Ok(picture) => {
                    if !is_again {
                        self.misses = 0;
                    }
                    if let Some(picture) = picture {
                        last = picture;
                        self.show(&last, song);
                    }
                }
                Err(miss) => {
                    self.miss(miss, script.memory() - before)?;
                    again = self.start.iter().chain(&self.line).cloned().collect();
                }
            }
        }
    }

    fn read(
        &self,
        answer: Option<serde_json::Value>,
        before: &Picture,
    ) -> Result<Option<Picture>, Miss> {
        let read = |answer| Picture::read(&answer, before, &self.source.images);
        answer
            .map(read)
            .transpose()
            .map_err(|text| Miss::Wrong(shown(&text)))
    }

    fn remember(&mut self, event: &Event) {
        match &event.what {
            What::Start {
                width,
                title,
                is_new_song,
            } => {
                if *is_new_song {
                    (self.has_fresh_box, self.line) = (true, None);
                }
                // It is no new song when it is told again.
                let what = What::Start {
                    width: *width,
                    title: title.clone(),
                    is_new_song: false,
                };
                self.start = Some(Event { at: event.at, what });
            }
            What::Line { .. } => self.line = Some(event.clone()),
            _ => {}
        }
    }

    fn show(&self, picture: &Picture, song: u32) {
        let mut state = self.shared.lock();
        if state.song == song {
            state.picture = Some(Arc::new(picture.clone()));
            drop(state);
            (self.news)();
        }
    }

    /// Gives the reason when this was one too many.
    fn miss(&mut self, miss: Miss, grown: usize) -> Result<(), Miss> {
        self.misses += 1;
        let is_last = self.misses >= MISSES || miss.needs_fresh_box();
        let miss = self.named(miss, grown);
        if is_last { Err(miss) } else { Ok(()) }
    }

    /// One that is late and has taken much more memory with each miss wants all of it.
    fn named(&mut self, miss: Miss, grown: usize) -> Miss {
        self.is_greedy = grown >= GREEDY && (self.is_greedy || self.misses <= 1);
        match miss {
            Miss::Late | Miss::Stuck if self.is_greedy => Miss::TooMuchMemory,
            miss => miss,
        }
    }
}
