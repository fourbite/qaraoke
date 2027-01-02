//! One box with a script in it, and how it is asked. The thread of a script and the check of a package both go this way, so
//! what passes the check has the same limits in the app.

use std::{sync::atomic::AtomicBool, time::Duration};

use serde_json::Value;

use super::{
    ANSWER, Asks, Clock, Event, Miss, Mistake, Picture, START, Source, What,
    engine::{Allowance, ScriptBox},
};

pub struct Running<'a> {
    script: ScriptBox<'a>,
    source: &'a Source,
    clock: &'a Clock,
    /// Loading the script and its first answer share one.
    first: Option<Allowance>,
}

/// What came back for one event.
pub struct Heard {
    /// Its picture, and what it asks for. `None` when nothing changes.
    pub taken: Option<(Picture, Asks)>,
    pub answer: Option<Value>,
    /// How long it worked on that, and how long it may. The first one has loading the script in it.
    pub worked: Duration,
    pub allowed: Duration,
}

/// What went wrong, and how much memory it took meanwhile.
pub type Missed = (Mistake, usize);

impl<'a> Running<'a> {
    pub fn new(
        source: &'a Source,
        clock: &'a Clock,
        is_over: &'a AtomicBool,
    ) -> Result<Self, Missed> {
        let first = Allowance::new(clock, START);
        let script = ScriptBox::new(clock, is_over, &first);
        let mut script = script.map_err(|miss| (Mistake::new(miss), 0))?;
        let before = script.memory();
        // Without its function there is nothing to ask again.
        if let Err(miss) = script.load(&source.text, &first) {
            return Err((mistake(miss, &script), script.memory() - before));
        }
        Ok(Self {
            script,
            source,
            clock,
            first: Some(first),
        })
    }

    /// `before` is the picture that is there, from which the answer can keep something.
    pub fn hear(&mut self, event: &Event, before: &Picture) -> Result<Heard, Missed> {
        let memory = self.script.memory();
        let time = match event.what {
            What::Start { .. } => START,
            _ => ANSWER,
        };
        let first = self.first.take();
        let allowed = if first.is_some() { START } else { time };
        let allowance = first.unwrap_or_else(|| Allowance::new(self.clock, time));
        let answer = self.script.hear(&event.to_json(), &allowance);
        let answer = answer.map_err(|miss| mistake(miss, &self.script));
        let worked = allowance.worked(self.clock);
        let heard = answer.and_then(|answer| {
            let taken = answer
                .as_ref()
                .map(|answer| self.read(answer, event, before));
            Ok(Heard {
                taken: taken.transpose()?,
                answer,
                worked,
                allowed,
            })
        });
        heard.map_err(|mistake| (mistake, self.script.memory() - memory))
    }

    fn read(
        &self,
        answer: &Value,
        event: &Event,
        before: &Picture,
    ) -> Result<(Picture, Asks), Mistake> {
        // The words would jump with every beat.
        let stay = !matches!(event.what, What::Start { .. } | What::Line { .. });
        let picture = Picture::read(answer, before, &self.source.images, stay);
        let read = picture.and_then(|it| Ok((it, Asks::read(answer, &self.source.sounds)?)));
        read.map_err(|wrong| wrong.into_mistake(&self.source.text))
    }

    /// How many bytes its last answer had.
    pub fn size_of_answer(&self) -> usize {
        self.script.size_of_answer()
    }

    /// How much its box has ever needed.
    pub fn memory(&self) -> usize {
        self.script.memory()
    }
}

/// What would go wrong with these events, which nobody sees. A script that is changed is tried like this before it takes the
/// place of the one that runs.
pub fn try_out(source: &Source, clock: &Clock, events: &[Event]) -> Result<(), Mistake> {
    let is_over = AtomicBool::new(false);
    let missed = |(mistake, _): Missed| mistake;
    let mut script = Running::new(source, clock, &is_over).map_err(missed)?;
    let mut picture = Picture::default();
    for event in events {
        if event.begins_song() {
            picture = Picture::default();
        }
        let heard = script.hear(event, &picture).map_err(missed)?;
        picture = heard.taken.map_or(picture, |(new, _)| new);
    }
    Ok(())
}

/// Only what was thrown knows its line.
fn mistake(miss: Miss, script: &ScriptBox) -> Mistake {
    Mistake {
        lines: script.line().into_iter().collect(),
        ..Mistake::new(miss)
    }
}
