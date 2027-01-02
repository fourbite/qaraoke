//! `qaraoke --try`: shows a package while somebody makes it, and says what is wrong with it.

use std::{path::PathBuf, rc::Rc, time::Duration};

use gpui::{AppContext, Context, Entity, Subscription, Task};
use qaraoke_plugins::{
    Stamp, Unfit,
    script::{Clock, Event, Mistake, What, try_out},
    stamps,
};
use qaraoke_song::{Catcher, catch};

use super::{Found, script_in};
use crate::{
    language::Language,
    plugins::{Made, Plugins, Refusal},
    scripts::Scripts,
    words,
};

/// The time between two looks at the folder. A change is taken after two of them that see the same, so that no file is read that
/// is only half written.
const LOOK_PAUSE: Duration = Duration::from_millis(200);

/// So long a change waits at most, before the time that reading it takes.
#[cfg(test)]
pub const LONGEST_WAIT: Duration = LOOK_PAUSE.saturating_mul(2);

/// What the app is told at its start.
pub struct Try {
    pub folder: PathBuf,
    /// Writes a line into the terminal.
    pub tell: Rc<dyn Fn(&str)>,
}

/// What a look at the folder sees.
type Looked = Result<Vec<Stamp>, Unfit>;

/// The last mistake of the script that is on, and why the package is not.
type Seen = (Option<Mistake>, Option<Refusal>);

pub struct Trying {
    folder: PathBuf,
    plugins: Entity<Plugins>,
    scripts: Entity<Scripts>,
    tell: Rc<dyn Fn(&str)>,
    /// The last look.
    looked: Option<Looked>,
    /// What was there when it was read last.
    taken: Option<Looked>,
    /// Why what is in the folder now is not taken. The one from before goes on.
    refused: Option<Found>,
    /// The name of the script that is on.
    script: String,
    /// What is wrong with the one that is on, and from what that was made. A window asks for it with each frame.
    wrong: Option<Found>,
    seen: Seen,
    /// The last thing that the terminal has heard of.
    told: Option<Found>,
    reading: Option<Task<()>>,
    _watching: Task<()>,
    _subscriptions: [Subscription; 2],
}

impl Trying {
    /// From when the library is open, which has to keep what is on.
    pub fn new(
        Try { folder, tell }: Try,
        plugins: Entity<Plugins>,
        scripts: Entity<Scripts>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.observe(&scripts, |this, _, cx| this.look_at_running(cx)),
            cx.observe(&plugins, |this, _, cx| this.look_at_running(cx)),
        ];
        let to_watch = folder.clone();
        let watching = cx.spawn(async move |this, cx| {
            loop {
                let folder = to_watch.clone();
                let looked = cx.background_spawn(async move { stamps(&folder) }).await;
                if this.update(cx, |this, cx| this.follow(looked, cx)).is_err() {
                    return; // untested: the window is gone in this moment
                }
                cx.background_executor().timer(LOOK_PAUSE).await;
            }
        });
        Self {
            folder,
            plugins,
            scripts,
            tell,
            looked: None,
            taken: None,
            refused: None,
            script: String::new(),
            wrong: None,
            seen: Seen::default(),
            told: None,
            reading: None,
            _watching: watching,
            _subscriptions: subscriptions,
        }
    }

    pub(crate) fn follow(&mut self, looked: Looked, cx: &mut Context<Self>) {
        let looked = Some(looked);
        let is_still = self.looked == looked;
        let is_new = self.taken != looked;
        // One that is on its way comes first, so changes never pile up.
        let is_free = self.reading.is_none() && !self.plugins.read(cx).is_busy();
        if is_still && is_new && is_free {
            self.taken.clone_from(&looked);
            self.take(cx);
        }
        self.looked = looked;
    }

    /// Reads the folder, and tries its script with what the one before has heard. Only what works takes the place of that one.
    fn take(&mut self, cx: &mut Context<Self>) {
        let folder = self.folder.clone();
        let read = cx.background_spawn(async move {
            let broken = Err(Refusal::Package(Unfit::BrokenZip));
            // untested: nothing that we know makes one of the readers panic
            let made = catch(Catcher::Background, || Made::read(&folder)).unwrap_or(broken);
            let made = made.map(|made| (made, script_in(&folder)));
            made.map_err(|refusal| Found::in_package(&refusal, &folder))
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let made = match read.await {
                Ok((made, script)) => {
                    let tried = this.update(cx, |this, cx| {
                        this.script = script;
                        this.try_out(made, cx)
                    });
                    let Ok(tried) = tried else {
                        // untested: the window is gone in this moment
                        return;
                    };
                    tried.await
                }
                Err(found) => Err(found),
            };
            let _ = this.update(cx, |this, cx| this.taken(made, cx));
        }));
    }

    /// A mistake in the script shows here and not on the stage.
    fn try_out(&self, mut made: Made, cx: &Context<Self>) -> Task<Result<Made, Found>> {
        self.plugins.read(cx).answer_made(&mut made, cx);
        let Some(script) = &made.script else {
            return Task::ready(Ok(made));
        };
        let scripts = self.scripts.read(cx);
        let mut events = scripts.told_to_new(&script.settings, &script.remembered, cx);
        events.extend(first_beats(&events));
        let (source, name) = (script.source.clone(), self.script.clone());
        cx.background_spawn(async move {
            let tried = try_out(&source, &Clock::default(), &events);
            tried.map_err(|mistake| Found::in_script(&mistake, &name))?;
            Ok(made)
        })
    }

    fn taken(&mut self, made: Result<Made, Found>, cx: &mut Context<Self>) {
        self.reading = None;
        match made {
            Ok(made) => {
                // It is looked at again when this one is on. With the same script, its mistake is still there.
                (self.refused, self.wrong, self.told) = (None, None, None);
                self.seen = Seen::default();
                let name = words::line(&made.packed.package.about().name);
                let shows = words::shows_now(&name);
                (self.tell)(shows.of(Language::current(cx)));
                self.plugins
                    .update(cx, |plugins, cx| plugins.try_made(made, cx));
            }
            Err(found) => {
                self.refused = Some(found);
                self.tell_found(cx);
            }
        }
        cx.notify();
    }

    /// What is wrong now: with the folder, or else with what is on.
    pub fn found(&self) -> Option<&Found> {
        self.refused.as_ref().or(self.wrong.as_ref())
    }

    fn look_at_running(&mut self, cx: &mut Context<Self>) {
        if self.plugins.read(cx).is_busy() {
            // The one before is still on, and its mistakes are over.
            return;
        }
        let mistake = self.scripts.read(cx).mistake();
        let seen = (mistake, self.plugins.read(cx).refusal().cloned());
        if self.seen == seen {
            return;
        }
        let in_script = |mistake| Found::in_script(mistake, &self.script);
        let in_script = seen.0.as_ref().map(in_script);
        // What the folder has was read before, so this is never about one of its files.
        let not_on = seen.1.as_ref().map(|refusal| Found {
            what: words::what_is_wrong(refusal),
            place: None,
            help: words::help_with(refusal),
        });
        self.wrong = in_script.or(not_on);
        self.seen = seen;
        self.tell_found(cx);
        cx.notify();
    }

    fn tell_found(&mut self, cx: &Context<Self>) {
        let found = self
            .found()
            .filter(|found| self.told.as_ref() != Some(*found));
        if let Some(found) = found.cloned() {
            (self.tell)(&found.lines(Language::current(cx)));
            self.told = Some(found);
        }
    }
}

/// Two beats after the last thing that it heard. Most mistakes are in what a script does then, or with the start.
fn first_beats(events: &[Event]) -> Vec<Event> {
    let last = events.last();
    let (at, now) = last.map(|last| (last.at, last.now)).unwrap_or_default();
    let every = Duration::from_millis(500);
    let beat = |beat: u32| Event {
        at: at + every * beat,
        now: now + every * beat,
        what: What::Beat {
            beat,
            bar: 0,
            every,
        },
    };
    vec![beat(0), beat(1)]
}
