//! A script at work: its thread, what it has to hear, and the last picture that is whole. docs/plugins.md says what a script
//! hears and draws.
//!
//! Nothing waits for a script. The thread that draws takes the last picture, and the one of a script ends by itself soon after
//! nobody needs it any more.

mod asks;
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
    mem,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use qaraoke_song::{Catcher, catch};
use serde_json::Value;

use crate::package::shown;
pub use asks::{Act, Asks, FreeKey, OnPhones, QueueAct, SongAct, TuneAct};
pub use check::{Checked, Failed, KB, Limit, MB, Measured, Song, Used, WORDS, check};
pub use event::{Event, Found, Piece, Tuning, Waiting, What, Why, pieces};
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

/// How many of these can be from guests. They press when they like, and the song needs the rest.
const MOST_FROM_GUESTS: usize = 16;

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
    /// The same for its sounds.
    pub sounds: Vec<String>,
}

impl Source {
    /// The picture that an answer is, when nothing is wrong with it. For tests: the thread of a script reads its own answers.
    pub fn read(&self, answer: &Value) -> Option<Picture> {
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
    /// What it asked for since somebody took that.
    asks: Asks,
    is_busy: bool,
    end: Option<Miss>,
    /// The last thing that went wrong, also when it goes on.
    mistake: Option<Mistake>,
    /// How many songs have started. An answer to something in the song before comes too late.
    song: u32,
}

impl State {
    fn has_room_for_guest(&self, event: &Event) -> bool {
        let waiting = self.to_hear.iter().filter(|(it, _)| it.is_from_guest());
        !event.is_from_guest() || waiting.count() < MOST_FROM_GUESTS
    }
}

impl Script {
    /// `news` is called on another thread: after each picture, when the script asks for something, and when it is stopped.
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
            remembered: None,
            has_fresh_box: true,
            last: Picture::default(),
            now: Duration::ZERO,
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

    /// Never waits for the script. Gives `false` when it will not hear this.
    pub fn tell(&self, event: Event) -> bool {
        let mut state = self.shared.lock();
        if state.end.is_some() {
            return false;
        }
        if event.begins_song() {
            // Its picture is about the song before, and so is what it did not hear yet of that.
            state.picture = None;
            state.song += 1;
            state.to_hear.retain(|(it, _)| !it.is_about_song());
            state.asks.leave_song_alone();
        }
        state
            .to_hear
            .retain(|(waiting, _)| !event.replaces(waiting));
        let has_room = state.to_hear.len() < MOST_WAITING && state.has_room_for_guest(&event);
        let is_heard = has_room || event.is_needed();
        if is_heard {
            let song = state.song;
            state.to_hear.push_back((event, song));
            self.shared.news.notify_one();
        }
        is_heard
    }

    /// What guests have sent and it did not hear yet, it never will.
    pub fn leave_guests_out(&self) {
        let mut state = self.shared.lock();
        state.to_hear.retain(|(event, _)| !event.is_from_guest());
    }

    /// The last whole picture. There is none any more after the end.
    pub fn picture(&self) -> Option<Arc<Picture>> {
        self.shared.lock().picture.clone()
    }

    /// What it asked for since the last call. What it wanted to do is for the song that began last, or for no song.
    pub fn take_asks(&self) -> Asks {
        mem::take(&mut self.shared.lock().asks)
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

/// Something that it may have to hear again.
struct Told {
    event: Event,
    /// It did what it wanted to do then, and the same answer once more would do that twice.
    is_answered: bool,
}

/// What it hears once more after a miss.
struct Again {
    events: VecDeque<Event>,
    /// A message of a guest was the miss.
    is_for_guest: bool,
}

struct Worker {
    shared: Arc<Shared>,
    /// What each box hears first.
    past: Vec<Event>,
    source: Arc<Source>,
    clock: Clock,
    news: Arc<dyn Fn() + Send + Sync>,
    /// The last ones that it heard, for a fresh box and after a miss.
    start: Option<Told>,
    line: Option<Told>,
    /// What it asked to remember last. A start that was told before the app took that has an older one.
    remembered: Option<Value>,
    /// The last whole picture, from which the next one can keep something.
    last: Picture,
    /// The last time that it heard. What is told again has an earlier one.
    now: Duration,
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
        let mut again = Again {
            events: self.to_tell_again(),
            is_for_guest: false,
        };
        while let Some((event, is_again)) = self.next(&mut again.events) {
            self.hear(&mut script, &event, is_again, &mut again)?;
        }
        Ok(())
    }

    fn hear(
        &mut self,
        script: &mut Running,
        event: &Event,
        is_again: bool,
        again: &mut Again,
    ) -> Result<(), Miss> {
        let missed = match script.hear(event, &self.last) {
            Ok(Heard { taken, .. }) => {
                self.take(taken, event, is_again);
                return Ok(());
            }
            Err(missed) => missed,
        };
        let was_told_for_guest = is_again && again.is_for_guest;
        again.is_for_guest = was_told_for_guest || event.is_from_guest();
        self.miss(missed, again.is_for_guest)?;
        // Only once after a guest: nothing would end it when that goes wrong each time.
        if !was_told_for_guest {
            again.events = self.to_tell_again();
        }
        Ok(())
    }

    /// What is wrong in an answer to this shows again when it hears the song that is on. What it did then is done, but it still waits
    /// for its keys, its guests and its time.
    fn hear_past(&self, script: &mut Running) -> Result<(), Miss> {
        let mut waits_for = Asks::default();
        for event in &self.past {
            match script.hear(event, &Picture::default()) {
                Ok(heard) => waits_for.add(heard.taken.map(|(_, asks)| asks).unwrap_or_default()),
                Err((Mistake { miss, .. }, _)) if miss.needs_fresh_box() => return Err(miss),
                Err(_) => {}
            }
        }
        waits_for.acts.clear();
        waits_for.remember = None;
        if !waits_for.is_empty() {
            self.shared.lock().asks.add(waits_for);
            (self.news)();
        }
        Ok(())
    }

    /// An answer without anything wrong. Those that it was asked for again do not make the misses before them forgotten.
    fn take(&mut self, answer: Option<(Picture, Asks)>, event: &Event, is_again: bool) {
        // Guests who write would keep one alive that fails with every line.
        if !is_again && !event.is_from_guest() {
            self.misses = 0;
        }
        let told = match event.what {
            What::Start { .. } => self.start.as_mut(),
            What::Line { .. } => self.line.as_mut(),
            _ => None,
        };
        let has_acted = told.is_some_and(|told| mem::replace(&mut told.is_answered, true));
        let Some((picture, mut asks)) = answer else {
            return;
        };
        if has_acted {
            asks.acts.clear();
        }
        self.remembered = asks.remember.clone().or(self.remembered.take());
        self.last = picture;
        self.hand_over(asks);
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
                let was_new = mem::replace(is_new_song, false);
                let before = self.start.as_ref().filter(|_| !was_new);
                let is_answered = before.is_some_and(|told| told.is_answered);
                self.start = Some(Told { event, is_answered });
            }
            What::Line { .. } => {
                let is_answered = false;
                self.line = Some(Told { event, is_answered });
            }
            _ => {}
        }
    }

    /// What it draws only once may be what it lost with a miss, or with the box before.
    fn to_tell_again(&self) -> VecDeque<Event> {
        let told = self.start.iter().chain(&self.line);
        told.map(|told| told.event.clone()).collect()
    }

    /// The next event, and whether it is told again. `None` when nobody needs the script any more.
    fn next(&mut self, again: &mut VecDeque<Event>) -> Option<(Event, bool)> {
        // Nobody needs the song before again.
        if self.shared.lock().song != self.song {
            again.clear();
        }
        if let Some(mut event) = again.pop_front() {
            event.now = self.now;
            self.bring_up_to_date(&mut event);
            return Some((event, true));
        }
        let (mut event, song) = self.shared.next()?;
        // The start of a song may be gone, when another one came before it was heard.
        if song != self.song {
            self.begin_song(song);
        }
        self.now = event.now;
        self.remember(&event);
        self.bring_up_to_date(&mut event);
        Some((event, false))
    }

    /// Each start has what it asked to remember last, also when that was a moment ago.
    fn bring_up_to_date(&self, event: &mut Event) {
        if let (What::Start { remembered, .. }, Some(last)) = (&mut event.what, &self.remembered) {
            remembered.clone_from(last);
        }
    }

    /// Gives the app the last picture and what it asks for. When another song is on by now, that gets nothing of it.
    fn hand_over(&self, mut asks: Asks) {
        let mut state = self.shared.lock();
        let is_on = state.song == self.song;
        if is_on {
            state.picture = Some(Arc::new(self.last.clone()));
        } else {
            asks.leave_song_alone();
        }
        let is_news = is_on || !asks.is_empty();
        state.asks.add(asks);
        drop(state);
        if is_news {
            (self.news)();
        }
    }

    /// Gives the reason when this was one too many.
    fn miss(&mut self, missed: Missed, is_for_guest: bool) -> Result<(), Miss> {
        // Otherwise a guest could stop it, such as with a text that is too long for its picture.
        if is_for_guest && !missed.0.miss.needs_fresh_box() {
            self.shared.lock().mistake = Some(missed.0);
            (self.news)();
            return Ok(());
        }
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
