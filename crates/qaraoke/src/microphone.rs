//! The microphone that somebody chose. It listens only while a song plays, and nothing here can save, send
//! or play what it hears.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

use gpui::{
    AppContext, AsyncApp, BackgroundExecutor, Context, Entity, Subscription, Task, WeakEntity,
};
use qaraoke_engine::{Heard, InputError};

use crate::{
    host::{Host, HostEvent},
    microphones::{Listener, Microphones, Permission},
    player::Player,
};

/// The setting with the id of the microphone. Without one, or when it is empty, none is used.
pub const MICROPHONE: &str = "microphone";

/// How often the sound is taken in, and how soon the microphone closes after a song.
pub const BEAT: Duration = Duration::from_millis(50);

/// The time between two tries to open one that is away.
const AGAIN: Duration = Duration::from_secs(2);

/// How long it goes on without a speaker. The microphone of a wireless headset turns its speaker into another
/// one, and closing it at that moment would turn it back, and so on for ever.
const WITHOUT_SPEAKER: Duration = Duration::from_secs(5);

/// The quietest sound that shows, in decibels under the loudest.
const QUIETEST: f32 = 60.;

/// Why the chosen microphone does not listen, when the user can do something about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deaf {
    /// The user said no, now or before.
    Refused,
    /// The system does not know any more what the user said.
    Forgotten,
}

/// One microphone at work, shared with the thread that takes in the sound.
#[derive(Clone, Default)]
struct Work {
    has_to_stop: Arc<AtomicBool>,
    /// The loudest sample of the last beat, as the bits of a float.
    loudest: Arc<AtomicU32>,
}

pub struct Microphone {
    microphones: Arc<dyn Microphones>,
    host: Entity<Host>,
    player: Entity<Player>,
    chosen: Option<String>,
    deaf: Option<Deaf>,
    /// Waits for the answer of the user. Another choice drops it, so that a late yes means nothing.
    asking: Option<Task<()>>,
    /// There from just before the microphone starts until it is closed.
    listening: Option<Work>,
    /// Dropping it closes the microphone too, as at the end of the app.
    working: Option<Task<()>>,
    /// Counts while there is no speaker.
    patience: Option<Task<()>>,
    is_out_of_patience: bool,
    _subscriptions: [Subscription; 2],
}

impl Microphone {
    pub fn new(
        microphones: Arc<dyn Microphones>,
        host: Entity<Host>,
        player: Entity<Player>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.subscribe(&host, |this, host, event, cx| {
                if let HostEvent::LibraryOpened = event {
                    let id = host.read(cx).setting(MICROPHONE).unwrap_or_default();
                    this.chosen = Some(id.to_owned()).filter(|id| !id.is_empty());
                    this.follow(cx);
                }
            }),
            cx.observe(&player, |this, _, cx| this.follow(cx)),
        ];
        Self {
            microphones,
            host,
            player,
            chosen: None,
            deaf: None,
            asking: None,
            listening: None,
            working: None,
            patience: None,
            is_out_of_patience: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn microphones(&self) -> Arc<dyn Microphones> {
        self.microphones.clone()
    }

    /// The id of the one that somebody chose, which may be away.
    pub fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref()
    }

    pub fn deaf(&self) -> Option<Deaf> {
        self.deaf
    }

    pub fn is_listening(&self) -> bool {
        self.listening.is_some()
    }

    /// How loud it is now, from 0 to 1 as an ear hears it. `None` while it does not listen.
    pub fn level(&self) -> Option<f32> {
        let work = self.listening.as_ref()?;
        Some(level(f32::from_bits(work.loudest.load(Ordering::Relaxed))))
    }

    /// Uses the microphone with this id, or none. Only this asks the user for the permission.
    pub fn choose(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.asking = None;
        self.deaf = None;
        match (&id, self.microphones.permission()) {
            (Some(_), Permission::Refused) => self.deaf = Some(Deaf::Refused),
            (Some(_), Permission::Open) => {
                let answer = self.microphones.ask();
                self.asking = Some(cx.spawn(async move |this, cx| {
                    let is_given = answer.recv().await.unwrap_or(false);
                    let _ = this.update(cx, |this, cx| {
                        if is_given {
                            this.set_chosen(id, cx);
                        } else {
                            this.deaf = Some(Deaf::Refused);
                            cx.notify();
                        }
                    });
                }));
            }
            _ => self.set_chosen(id, cx),
        }
        cx.notify();
    }

    fn set_chosen(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        let setting = id.as_deref().unwrap_or_default();
        self.host
            .update(cx, |host, _| host.set_setting(MICROPHONE, setting));
        if self.chosen != id {
            self.chosen = id;
            self.stop();
        }
        self.follow(cx);
        cx.notify();
    }

    /// The microphone to listen to now.
    fn wanted(&self, cx: &Context<Self>) -> Option<String> {
        let is_wanted = self.player.read(cx).wants_voice() && !self.is_out_of_patience;
        self.chosen.clone().filter(|_| is_wanted)
    }

    /// Starts or stops what the song and the choice ask for.
    fn follow(&mut self, cx: &mut Context<Self>) {
        self.wait_for_speaker(cx);
        if self.wanted(cx).is_none() {
            self.stop();
        } else if self.working.is_none() {
            let all = self.microphones();
            self.working = Some(cx.spawn(async move |this, cx| work(this, all, cx).await));
        }
    }

    fn wait_for_speaker(&mut self, cx: &mut Context<Self>) {
        let player = self.player.read(cx);
        if player.speaker().is_some() || !player.wants_voice() {
            (self.patience, self.is_out_of_patience) = (None, false);
        } else if self.patience.is_none() {
            self.patience = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(WITHOUT_SPEAKER).await;
                let _ = this.update(cx, |this, _| {
                    this.is_out_of_patience = true;
                    this.stop();
                });
            }));
        }
    }

    /// The thread that takes in the sound closes the microphone within a beat.
    fn stop(&self) {
        if let Some(work) = &self.listening {
            work.has_to_stop.store(true, Ordering::Relaxed);
        }
    }

    /// Before a microphone opens: which one, or nothing when nobody needs it any more.
    fn next(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let id = self.wanted(cx);
        if id.is_none() {
            self.working = None;
        }
        id
    }

    /// The microphone with this id is open and silent. The song may have ended in the meantime, and then it
    /// never starts.
    fn begin(&mut self, id: &str, cx: &mut Context<Self>) -> Option<Work> {
        if self.wanted(cx).as_deref() != Some(id) {
            return None;
        }
        let work = Work::default();
        self.listening = Some(work.clone());
        self.deaf = None;
        cx.notify();
        Some(work)
    }

    /// It is closed, or did not open. Gives whether to wait before the next try, which is not for one that
    /// the app closed itself.
    fn end(&mut self, id: &str, deaf: Option<Deaf>, cx: &mut Context<Self>) -> bool {
        let work = self.listening.take();
        let was_stopped = work.is_some_and(|work| work.has_to_stop.load(Ordering::Relaxed));
        // What the page says is about the last choice, which may be another one by now.
        if self.chosen.as_deref() == Some(id) {
            self.deaf = deaf;
        }
        cx.notify();
        !was_stopped && self.wanted(cx).as_deref() == Some(id)
    }
}

/// Listens for as long as somebody needs it. One that is away is tried again and again.
async fn work(this: WeakEntity<Microphone>, all: Arc<dyn Microphones>, cx: &mut AsyncApp) {
    while let Some(waits) = work_once(&this, &all, cx).await {
        // Never without a pause, so that a microphone that closes at once cannot keep the computer busy.
        let pause = if waits { AGAIN } else { BEAT };
        cx.background_executor().timer(pause).await;
    }
}

/// Opens the microphone and listens until it has to stop or is gone. Gives whether to wait before the next
/// time, and nothing when there is none.
async fn work_once(
    this: &WeakEntity<Microphone>,
    all: &Arc<dyn Microphones>,
    cx: &mut AsyncApp,
) -> Option<bool> {
    let id = this.update(cx, Microphone::next).ok()??;
    let (all, opening) = (all.clone(), id.clone());
    let opened = cx.background_spawn(async move { open(&*all, &opening) });
    let deaf = match opened.await {
        Ok((listener, heard)) => {
            let work = this.update(cx, |this, cx| this.begin(&id, cx)).ok()?;
            let executor = cx.background_executor().clone();
            let listened = cx.background_spawn(async move {
                // Without it, the microphone closes here and never listened.
                match work {
                    Some(work) => take_in(listener, heard, &work, &executor).await,
                    None => Ok(()),
                }
            });
            listened.await.err().and_then(reason)
        }
        Err(deaf) => deaf,
    };
    this.update(cx, |this, cx| this.end(&id, deaf, cx)).ok()
}

/// Without the permission nothing opens, because the system would ask for it.
fn open(
    microphones: &dyn Microphones,
    id: &str,
) -> Result<(Box<dyn Listener>, Heard), Option<Deaf>> {
    match microphones.permission() {
        Permission::Given => microphones.open(id).map_err(reason),
        Permission::Open => Err(Some(Deaf::Forgotten)),
        Permission::Refused => Err(Some(Deaf::Refused)),
    }
}

/// What the user can do something about. Windows says only here that the app may not listen.
fn reason(error: InputError) -> Option<Deaf> {
    matches!(error, InputError::Refused).then_some(Deaf::Refused)
}

/// All that ever happens to the sound: how loud it was is kept until the next beat.
async fn take_in(
    listener: Box<dyn Listener>,
    mut heard: Heard,
    work: &Work,
    executor: &BackgroundExecutor,
) -> Result<(), InputError> {
    // It may have been told to stop on the way to this thread.
    if work.has_to_stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    listener.start()?;
    while !work.has_to_stop.load(Ordering::Relaxed) && !listener.is_lost() {
        executor.timer(BEAT).await;
        let mut loudest = 0_f32;
        heard.take(|samples, _| {
            loudest = samples.iter().fold(loudest, |most, it| most.max(it.abs()));
        });
        work.loudest.store(loudest.to_bits(), Ordering::Relaxed);
    }
    Ok(())
}

fn level(loudest: f32) -> f32 {
    (1. + 20. * loudest.log10() / QUIETEST).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_goes_by_the_ear() {
        assert_eq!(level(1.), 1.);
        assert_eq!(level(8.), 1.);
        assert!((level(0.0316) - 0.5).abs() < 0.001);
        assert_eq!(level(0.001), 0.);
        assert_eq!(level(0.), 0.);
    }
}
