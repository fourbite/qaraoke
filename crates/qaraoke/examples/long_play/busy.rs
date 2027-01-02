//! Scripts that work as hard as they may while the songs play, to see whether the sound notices.

use std::time::Duration;

use qaraoke_plugins::script::{Clock, Event, Script, Source, What};
use qaraoke_song::Beat;

/// About 30 ms of work and 200 new shapes with every beat.
const BUSY: &str = "
    let width = 178;
    let sum = 0;
    function hear(event) {
        if (event.what === 'start') width = event.width;
        for (let round = 0; round < 20000; round++) sum = (sum * 31 + round) % 65521;
        const shapes = [];
        for (let number = 0; number < 200; number++) {
            shapes.push({circle: [(number * 61.8) % width, (number * 38.2 + sum) % 100, 1]});
        }
        return {parts: [{name: 'dots', shapes}]};
    }";

#[derive(Default)]
pub struct Busy {
    scripts: Vec<Script>,
    beat: Option<Duration>,
    /// How many were stopped and started again.
    stopped: usize,
}

impl Busy {
    pub fn new(count: usize) -> Self {
        Self {
            scripts: (0..count).map(|_| start()).collect(),
            ..Self::default()
        }
    }

    pub fn is_there(&self) -> bool {
        !self.scripts.is_empty()
    }

    pub fn stopped(&self) -> usize {
        self.stopped
    }

    /// Tells all of them the beat that is on, when it is another one.
    pub fn follow(&mut self, beat: Beat) {
        if self.beat.replace(beat.start) == Some(beat.start) {
            return;
        }
        for script in &mut self.scripts {
            if script.end().is_some() {
                *script = start();
                self.stopped += 1;
            }
            let what = What::Beat {
                beat: beat.beat,
                bar: beat.bar,
                every: beat.end - beat.start,
            };
            script.tell(Event {
                at: beat.start,
                now: beat.start,
                what,
            });
        }
    }
}

fn start() -> Script {
    let source = Source {
        text: BUSY.to_owned(),
        images: Vec::new(),
        sounds: Vec::new(),
    };
    let script = Script::start(source, Clock::default(), || {});
    let what = What::Start {
        width: 178.,
        title: String::new(),
        artist: String::new(),
        length: Duration::ZERO,
        tuning: Default::default(),
        number: 0,
        singer: String::new(),
        settings: Default::default(),
        remembered: Default::default(),
        is_new_song: true,
    };
    script.tell(Event {
        at: Duration::ZERO,
        now: Duration::ZERO,
        what,
    });
    script
}
