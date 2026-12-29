//! A script at work: its thread, what it has to hear, and the last picture that is complete.

use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use super::{
    engine::{ANSWER, Clock, Engine, Failure, GRACE, LOAD, Way},
    picture::Picture,
};

/// So many answers in a row that are late or wrong, and the script is stopped.
pub const MISSES: usize = 3;

/// A package as it was read: what the script says, and the names of its pictures with their mean colours.
#[derive(Clone, Default)]
pub struct Package {
    pub name: String,
    pub script: String,
    pub images: Vec<String>,
}

pub struct Script {
    pub name: String,
    shared: Arc<Shared>,
    clock: Clock,
}

struct Shared {
    state: Mutex<State>,
    news: Condvar,
}

#[derive(Default)]
struct State {
    to_hear: VecDeque<Value>,
    picture: Option<Arc<Picture>>,
    /// When it has to be done with what it does now.
    due: Option<Instant>,
    end: Option<Failure>,
    is_over: bool,
    report: Report,
}

/// What the measurement wants to know.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// From the start of the thread to the first picture.
    pub first: Option<Duration>,
    pub answers: Vec<Duration>,
    pub misses: usize,
}

impl Script {
    pub fn start(way: Way, package: Package, clock: Clock) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            news: Condvar::new(),
        });
        let name = package.name.clone();
        let (works, now) = (shared.clone(), clock.clone());
        thread::Builder::new()
            .name(format!("script {name}"))
            .spawn(move || {
                if let Err(failure) = work(way, &package, &works, &now) {
                    works.lock().end = Some(failure);
                }
            })
            .expect("the system has room for a thread");
        Self {
            name,
            shared,
            clock,
        }
    }

    /// Never waits for the script. A beat that it did not hear yet is replaced, because only the last one matters.
    /// Everything else waits: three misses end a script long before that can be many.
    pub fn tell(&self, event: Value) {
        let mut state = self.shared.lock();
        if state.end.is_some() {
            return;
        }
        let is_beat = |event: &Value| event["what"] == "beat";
        if is_beat(&event) {
            state.to_hear.retain(|waiting| !is_beat(waiting));
        }
        state.to_hear.push_back(event);
        self.shared.news.notify_one();
    }

    /// The last complete picture. There is none any more after the end.
    pub fn picture(&self) -> Option<Arc<Picture>> {
        match self.end() {
            None => self.shared.lock().picture.clone(),
            Some(_) => None,
        }
    }

    /// Why the script was stopped. This also finds one whose thread does not come back.
    pub fn end(&self) -> Option<Failure> {
        let mut state = self.shared.lock();
        let is_stuck = |due: Instant| (self.clock)() >= due + 2 * GRACE;
        if state.end.is_none() && state.due.is_some_and(is_stuck) {
            state.end = Some(Failure::Stuck);
        }
        state.end.clone()
    }

    pub fn report(&self) -> Report {
        self.shared.lock().report.clone()
    }

    /// Everything that it was told is answered.
    pub fn is_idle(&self) -> bool {
        let state = self.shared.lock();
        state.end.is_some() || (state.to_hear.is_empty() && state.due.is_none())
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        self.shared.lock().is_over = true;
        self.shared.news.notify_one();
    }
}

impl Shared {
    /// It is only held to move something in or out, so the thread that draws never waits for a script.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self, clock: &Clock) -> Option<Value> {
        let mut state = self.lock();
        loop {
            if state.is_over || state.end.is_some() {
                return None;
            }
            if let Some(event) = state.to_hear.pop_front() {
                state.due = Some(clock() + time_for(&event));
                return Some(event);
            }
            state.due = None;
            state = self
                .news
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

fn time_for(event: &Value) -> Duration {
    if event["what"] == "start" {
        LOAD
    } else {
        ANSWER
    }
}

fn work(way: Way, package: &Package, shared: &Shared, clock: &Clock) -> Result<(), Failure> {
    let start = clock();
    shared.lock().due = Some(start + 2 * LOAD);
    let mut engine = way.open(clock.clone())?;
    engine.load(&package.script)?;
    let mut in_a_row = 0;
    while let Some(event) = shared.next(clock) {
        let asked = clock();
        let answer = answer(engine.as_mut(), &event, time_for(&event), package);
        let took = clock() - asked;
        let mut state = shared.lock();
        state.report.answers.push(took);
        match answer {
            Ok(picture) => {
                in_a_row = 0;
                if let Some(picture) = picture {
                    state.picture = Some(Arc::new(picture));
                    state.report.first.get_or_insert(clock() - start);
                }
            }
            Err(failure) => {
                in_a_row += 1;
                state.report.misses += 1;
                if in_a_row >= MISSES || failure.is_final() {
                    return Err(failure);
                }
            }
        }
    }
    Ok(())
}

fn answer(
    engine: &mut dyn Engine,
    event: &Value,
    time: Duration,
    package: &Package,
) -> Result<Option<Picture>, Failure> {
    let Some(answer) = engine.hear(&event.to_string(), time)? else {
        return Ok(None);
    };
    let picture = Picture::read(&answer, &package.images);
    picture.map(Some).map_err(Failure::Rubbish)
}
