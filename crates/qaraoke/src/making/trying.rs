//! `qaraoke --try`: shows a package while somebody makes it, and says what is wrong with it.

use std::{path::PathBuf, rc::Rc, time::Duration};

use gpui::{AppContext, Context, Entity, Subscription, Task};
use qaraoke_plugins::{
    Stamp, Unfit,
    script::{Clock, Event, What, try_out},
    stamps,
};
use qaraoke_song::{Catcher, catch};

use super::Found;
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
            cx.observe(&scripts, |this, _, cx| this.tell_found(cx)),
            cx.observe(&plugins, |this, _, cx| this.tell_found(cx)),
        ];
        let to_watch = folder.clone();
        let watching = cx.spawn(async move |this, cx| {
            loop {
                let folder = to_watch.clone();
                let looked = cx.background_spawn(async move { stamps(&folder) }).await;
                if this.update(cx, |this, cx| this.follow(looked, cx)).is_err() {
                    return;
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
            told: None,
            reading: None,
            _watching: watching,
            _subscriptions: subscriptions,
        }
    }

    fn follow(&mut self, looked: Looked, cx: &mut Context<Self>) {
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
            made.map_err(|refusal| Found::in_package(&refusal, &folder))
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let made = match read.await {
                Ok(made) => {
                    let Ok(tried) = this.update(cx, |this, cx| this.try_out(made, cx)) else {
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
        let mut events = self.scripts.read(cx).told_to_new(&script.settings);
        events.extend(first_beats(&events));
        let (source, folder) = (script.source.clone(), self.folder.clone());
        cx.background_spawn(async move {
            let tried = try_out(&source, &Clock::default(), &events);
            tried.map_err(|mistake| Found::in_script(&mistake, &folder))?;
            Ok(made)
        })
    }

    fn taken(&mut self, made: Result<Made, Found>, cx: &mut Context<Self>) {
        self.reading = None;
        match made {
            Ok(made) => {
                self.refused = None;
                self.told = None;
                let name = words::line(&made.packed.package.about().name);
                let shows = words::shows_now(&name);
                (self.tell)(shows.of(Language::current(cx)));
                self.plugins
                    .update(cx, |plugins, cx| plugins.try_made(made, cx));
            }
            Err(found) => self.refused = Some(found),
        }
        self.tell_found(cx);
        cx.notify();
    }

    /// What is wrong now: with the folder, or else with what is on.
    pub fn found(&self, cx: &gpui::App) -> Option<Found> {
        let in_script = || {
            let mistake = self.scripts.read(cx).mistake()?;
            Some(Found::in_script(&mistake, &self.folder))
        };
        let not_on = || {
            let refusal = self.plugins.read(cx).refusal()?;
            Some(Found::in_package(refusal, &self.folder))
        };
        self.refused.clone().or_else(in_script).or_else(not_on)
    }

    fn tell_found(&mut self, cx: &mut Context<Self>) {
        let found = self.found(cx);
        if found.is_some() && found != self.told {
            let found = found.as_ref();
            let lines = found.map(|found| found.lines(Language::current(cx)));
            lines.iter().for_each(|lines| (self.tell)(lines));
            self.told = found.cloned();
            cx.notify();
        }
    }
}

/// Two beats after the last thing that it heard. Most mistakes are in what a script does then, or with the start.
fn first_beats(events: &[Event]) -> Vec<Event> {
    let at = events.last().map(|event| event.at).unwrap_or_default();
    let every = Duration::from_millis(500);
    let beat = |beat: u32| Event {
        at: at + every * beat,
        what: What::Beat {
            beat,
            bar: 0,
            every,
        },
    };
    vec![beat(0), beat(1)]
}
