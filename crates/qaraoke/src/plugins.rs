//! What other people made and somebody added: one look at a time, scripts, which [`Scripts`] runs, and what reads other kinds of
//! songs, which `Host` runs.
//!
//! A look lies on top of what somebody chose in the settings and never writes into it, so without it everything is as
//! before. The app keeps the file under its SHA-256, and only that is kept about what is on.

mod added;
mod chosen;
mod consent;
mod made;
mod orders;
mod script;
#[cfg(test)]
pub(crate) mod tests;

use std::{
    borrow::Cow,
    collections::{HashSet, VecDeque},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use gpui::{App, Context, Entity, RenderImage, Subscription, Task, prelude::*, px};
use qaraoke_engine::Clip;
use qaraoke_plugins::{
    DrawsOn, LookColors, Package, Plugin, Question, Sounds, Token, Typeface, Unfit, Use, hash_of,
    is_hash, script::Miss,
};
use qaraoke_song::{Catcher, catch};
use serde_json::{Map, Value, json};

use crate::{
    background,
    countdown::Countdown,
    host::{
        Host, NotOn,
        plugins::{folder, load},
    },
    player::{Player, PlayerEvent},
    saving,
    scripts::{self, Allowed, Scripts, ScriptsEvent},
    theme::{self, OnTop},
    words::{self, Changed, Text},
};

use added::copy_of_package;
pub use added::{Added, What};
use chosen::{ChosenScripts, NoRoom};
use consent::{Consent, kept_for, memories_with, memory_of, setting_of};
pub use made::Made;
use orders::{Order, Work};
use script::read_script;
#[cfg(test)]
pub(crate) use script::with_copies;
pub use script::{MOST_PICTURES, MOST_PIXELS, script_in};

/// The setting with the SHA-256 of the package whose look is on, or nothing.
const LOOK: &str = "look";

/// The setting with the scripts that are on. See [`ChosenScripts`].
const SCRIPTS: &str = "scripts";

/// How long a key has to rest before it counts as let go. One that is held down repeats sooner, and on X11 nothing else tells
/// a repeat from another press.
pub const REST: Duration = Duration::from_millis(700);

/// Why a package is not on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Package(Unfit),
    /// It reads songs, and does not fit.
    Reader(qaraoke_plugins::Refusal),
    /// Four lie on top already. It is kept, and off.
    NoRoom,
    /// The picture with this name, for the script.
    Picture(String, background::Refusal),
    /// These two of its colours are too close to each other, or the text is the darker one.
    TooClose([Token; 2]),
    Typeface,
    Background(background::Refusal),
    /// The one with this name, of the look or of the script.
    Sound(String),
    /// It changes a sentence with this name, and there is none.
    Words(String),
    /// Our copy is not the file that it was.
    Damaged,
    /// Somebody dropped a folder, which can only have songs in it.
    Folder,
    NotSaved,
    NotRemoved,
    /// There is no library, so nothing would be kept.
    NoLibrary,
}

impl From<Unfit> for Refusal {
    fn from(unfit: Unfit) -> Self {
        Self::Package(unfit)
    }
}

impl From<NotOn> for Refusal {
    fn from(why: NotOn) -> Self {
        match why {
            NotOn::Refused(refusal) => Self::Reader(refusal),
            NotOn::NotSaved(_) => Self::NotSaved,
            NotOn::NoLibrary => Self::NoLibrary,
        }
    }
}

/// A file that fits, before somebody says yes to it. Nothing of it is on the disk yet.
pub struct Offer {
    /// What was read. The file itself can be another one by the time of the answer.
    file: Arc<[u8]>,
    pub added: Added,
}

/// The sounds of the look that is on, read before anybody needs them.
#[derive(Default)]
struct Clips {
    start: Option<Arc<Clip>>,
    end: Option<Arc<Clip>>,
    countdown: Option<Arc<Clip>>,
}

/// A package of which every part was read and fits.
struct Ready {
    added: Added,
    look: Option<ReadyLook>,
    script: Option<scripts::Ready>,
}

struct ReadyLook {
    colors: Option<LookColors>,
    typeface: Option<Arc<Typeface>>,
    background: Option<Arc<RenderImage>>,
    clips: Clips,
    words: Changed,
}

/// The look that shows.
struct OnNow {
    /// The SHA-256 of its package.
    hash: String,
    clips: Clips,
}

/// What a row says about one, besides on and off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Its script is off until the next song.
    Stopped(Miss),
    /// Its script is off, and the one with this name has the place now.
    GaveWay(DrawsOn, Text<String>),
    /// Its look is on, and its script is not.
    OnlyLook,
    /// Its script is on, and its look is not.
    OnlyScript,
}

/// What is known of the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    /// Nobody has looked yet.
    Unknown,
    /// It could not be read, so what is missing in `added` can be there.
    Unreadable,
    /// `added` says what is in it.
    Known,
}

pub struct Plugins {
    /// Has our copies.
    folder: PathBuf,
    host: Entity<Host>,
    player: Entity<Player>,
    scripts: Entity<Scripts>,
    added: Vec<Added>,
    list: List,
    offer: Option<Offer>,
    /// The SHA-256 of the package that somebody makes and tries now, or an empty one before the first. `None` in the usual app.
    tried: Option<String>,
    /// The versions of the plugin that came last: the one before, and its own.
    replaced: Option<[String; 2]>,
    on: Option<OnNow>,
    refusal: Option<Refusal>,
    /// What waits for `work`.
    orders: VecDeque<Order>,
    work: Option<Work>,
    /// The scripts that went for another one in this run, and were not touched since then. Who has their place now is in the
    /// settings.
    gave_way: HashSet<String>,
    /// Until the answers of somebody reach the scripts.
    resting: Option<Task<()>>,
    /// Whether this version can give something that a package wants to use.
    gives: fn(&Use) -> bool,
    /// Reads a file for an offer, also while another plugin is on its way.
    reading: Option<Task<()>>,
    /// Copies that have to go. One that is on a slow disk may still be there when somebody does something else.
    leaving: Vec<PathBuf>,
    tidying: Option<Task<()>>,
    /// GPUI cannot forget a font, so each is added once.
    fonts: HashSet<String>,
    was_counting: bool,
    _subscriptions: [Subscription; 3],
}

impl Plugins {
    pub fn new(
        data_folder: &Path,
        host: Entity<Host>,
        player: Entity<Player>,
        scripts: Entity<Scripts>,
        countdown: &Entity<Countdown>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.subscribe(&player, |this, _, event, cx| match event {
                PlayerEvent::Started => this.play(|clips| &clips.start, cx),
                PlayerEvent::Finished => this.play(|clips| &clips.end, cx),
                _ => {}
            }),
            cx.observe(countdown, |this, countdown, cx| {
                let countdown = countdown.read(cx);
                this.follow_countdown(countdown.is_counting(), countdown.holds_song(), cx);
            }),
            cx.subscribe(&scripts, |this, _, event, cx| match event {
                ScriptsEvent::Remembers { hash, value } => {
                    this.keep_remembered(hash, value, cx);
                }
                ScriptsEvent::Left { sounds } => {
                    this.player
                        .update(cx, |player, _| player.end_sound_of(sounds));
                }
                ScriptsEvent::Stopped { .. } | ScriptsEvent::Wants { .. } => {}
            }),
        ];
        Self {
            folder: folder(data_folder),
            host,
            player,
            scripts,
            added: Vec::new(),
            list: List::Unknown,
            offer: None,
            tried: None,
            replaced: None,
            on: None,
            refusal: None,
            orders: VecDeque::new(),
            work: None,
            gave_way: HashSet::new(),
            resting: None,
            gives: |wanted| matches!(wanted, Use::Microphone | Use::Phones),
            reading: None,
            leaving: Vec::new(),
            tidying: None,
            fonts: HashSet::new(),
            was_counting: false,
            _subscriptions: subscriptions,
        }
    }

    /// Reads and checks this file, and then has an [`Offer`] or a refusal. Nothing else changes.
    pub fn look_at(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        self.go_on();
        if !self.host.read(cx).keeps_choices() {
            self.refusal = Some(Refusal::NoLibrary);
            return cx.notify();
        }
        let read = read_in_background(move || Offer::read(&file), cx);
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                this.reading = None;
                match read {
                    Ok(offer) => this.offer = Some(offer),
                    Err(refusal) => this.refusal = Some(refusal),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn offer(&self) -> Option<&Offer> {
        self.offer.as_ref()
    }

    /// The versions of it that go when it comes.
    pub fn replaced_by(&self, added: &Added) -> impl Iterator<Item = &Added> {
        self.added.iter().filter(|one| added.is_version_of(one))
    }

    /// Whether this very file was added before.
    pub fn has(&self, added: &Added) -> bool {
        self.added.iter().any(|one| one.hash == added.hash)
    }

    /// Takes what was offered, after a yes to all of it, and turns it on.
    pub fn accept(&mut self, cx: &mut Context<Self>) {
        if let Some(offer) = self.offer.take() {
            self.refusal = None;
            self.order(Order::Add(Box::new(offer)), cx);
        }
    }

    /// After a yes, when it was read once more and there is a copy of it.
    fn add(&mut self, ready: Ready, cx: &mut Context<Self>) -> Result<(), Refusal> {
        self.add_font_of(&ready, cx)?;
        let added = ready.added.clone();
        let old = self.hashes_before(&added, cx);
        // First, so that nothing is ever on that nobody said yes to, also when the app is ended in between.
        let gives = self.gives;
        let was_asked = !self.is_tried(&added);
        self.change_consent(&added, cx, |consent, about| {
            let new = consent.for_file(&added.hash, about, gives);
            *consent = if was_asked {
                new
            } else {
                new.with_yes_of(consent)
            };
        });
        // This one reads it in a moment.
        for one in old.iter().chain([&added.hash]) {
            self.keep_now(one, cx);
        }
        for old in old {
            self.put_away(&old, cx);
        }
        let is_on = self.put_on(ready, cx);
        self.take_in(added, cx);
        is_on
    }

    /// All that goes when this one comes, also a version that is damaged.
    fn hashes_before(&self, added: &Added, cx: &App) -> Vec<String> {
        // Nobody knows any more which package a damaged copy was, but what was said to it does.
        let last = self.kept_consent(added, cx).hash;
        let old = self.replaced_by(added).map(|one| one.hash.clone());
        let old = old.chain([last].into_iter().filter(|last| is_hash(last)));
        old.filter(|old| *old != added.hash).collect()
    }

    /// It is there now, so the versions before it can go.
    fn take_in(&mut self, added: Added, cx: &mut Context<Self>) {
        let before = self.replaced_by(&added).next();
        self.replaced = before.map(|one| [one, &added].map(|it| it.version().to_owned()));
        let old = self.replaced_by(&added).map(|one| one.copy(&self.folder));
        let old: Vec<_> = old.collect();
        self.added
            .retain(|one| one.hash != added.hash && !added.is_version_of(one));
        self.added.push(added);
        self.leaving.extend(old);
        self.tidy(cx);
    }

    /// Takes it away, with all that was kept for it. The songs of a reader stay as files.
    pub fn remove(&mut self, hash: &str, cx: &mut Context<Self>) {
        let Some(place) = self.added.iter().position(|one| one.hash == hash) else {
            return;
        };
        self.set_on(hash, false, cx);
        let added = self.added.remove(place);
        let kept = kept_for(hash, self.host.read(cx));
        self.clear(&kept, cx);
        self.leaving.push(added.copy(&self.folder));
        self.tidy(cx);
    }

    fn clear(&self, settings: &[String], cx: &mut Context<Self>) {
        self.host.update(cx, |host, _| {
            settings.iter().for_each(|one| host.set_setting(one, ""));
        });
    }

    /// Deletes the copies that have to go, and looks what is there.
    fn tidy(&mut self, cx: &mut Context<Self>) {
        let (folder, leaving) = (self.folder.clone(), self.leaving.clone());
        let work = cx.background_spawn(async move {
            let left = leaving.iter().filter(|copy| !is_gone(copy)).count();
            (Added::all(&folder), leaving, left > 0)
        });
        self.tidying = Some(cx.spawn(async move |this, cx| {
            let (added, gone, has_failed) = work.await;
            let _ = this.update(cx, |this, cx| {
                this.tidying = None;
                this.leaving.retain(|copy| !gone.contains(copy));
                if has_failed {
                    this.refusal = Some(Refusal::NotRemoved);
                }
                match added {
                    Ok(added) => {
                        (this.added, this.list) = (added, List::Known);
                        this.put_lost_away(cx);
                    }
                    // What was there before is still the best that is known.
                    Err(_) => this.list = List::Unreadable,
                }
                this.next_order(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// What is on by the settings and has no copy any more would keep its place from others, and has no row to turn it off.
    /// Only after the folder was read.
    fn put_lost_away(&mut self, cx: &mut Context<Self>) {
        let mut lost = self.chosen(cx);
        lost.retain(|hash| !self.added.iter().any(|one| one.hash == *hash));
        for hash in lost {
            self.put_away(&hash, cx);
        }
    }

    /// Looks what was added, and turns on what was on last time, also when the app was ended by force since then.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        self.tidy(cx);
        self.show_chosen(cx);
    }

    /// Shows what is on by the settings and does not show yet.
    fn show_chosen(&mut self, cx: &mut Context<Self>) {
        if self.host.read(cx).are_plugins_off() || self.tried.as_deref() == Some("") {
            return;
        }
        for hash in self.chosen(cx) {
            if !self.is_shown(&hash, cx) && !self.is_ordered(&hash) {
                self.order(Order::Show(hash), cx);
            }
        }
    }

    /// The packages that are on by the settings, each once. Those with a script are in the order in which they were turned on.
    fn chosen(&self, cx: &App) -> Vec<String> {
        let scripts = self.chosen_scripts(cx);
        let mut all: Vec<_> = scripts.hashes().map(str::to_owned).collect();
        let look = self.host.read(cx).setting(LOOK);
        let look = look.filter(|hash| is_hash(hash) && !scripts.has(hash));
        all.extend(look.map(str::to_owned));
        all
    }

    fn chosen_scripts(&self, cx: &App) -> ChosenScripts {
        ChosenScripts::read(self.host.read(cx).setting(SCRIPTS))
    }

    fn keep_scripts(&self, scripts: &ChosenScripts, cx: &mut Context<Self>) {
        self.host
            .update(cx, |host, _| host.set_setting(SCRIPTS, &scripts.write()));
    }

    fn has_chosen_look(&self, hash: &str, cx: &App) -> bool {
        self.host.read(cx).setting(LOOK) == Some(hash)
    }

    /// Whether all that the settings have as on of this package is there.
    fn is_shown(&self, hash: &str, cx: &App) -> bool {
        let has_look = self.on.as_ref().is_some_and(|on| on.hash == hash);
        let has_script = self.scripts.read(cx).has(hash);
        has_look == self.has_chosen_look(hash, cx)
            && has_script == self.chosen_scripts(cx).has(hash)
    }

    /// Turns one on that was added before, or off. A package that nobody said yes to is offered again.
    pub fn set_on(&mut self, hash: &str, is_on: bool, cx: &mut Context<Self>) {
        let Some(added) = self.find(hash).cloned() else {
            return;
        };
        if !is_on {
            self.cancel(hash, cx);
        }
        if is_on == self.is_on(hash, cx) || (is_on && added.is_damaged()) {
            return;
        }
        (self.refusal, self.replaced) = (None, None);
        self.switch(&added, is_on, cx);
        cx.notify();
    }

    fn switch(&mut self, added: &Added, is_on: bool, cx: &mut Context<Self>) {
        let hash = &added.hash;
        // Nobody knows any more what a damaged one is, but the setting does.
        if added.reader().is_some() || self.host.read(cx).has_reader(hash) {
            self.host
                .update(cx, |host, cx| host.set_reader(hash, is_on, cx));
        } else if !is_on {
            self.put_away(hash, cx);
        } else if !self.is_accepted(added, cx) {
            self.look_at(added.copy(&self.folder), cx);
        } else if !self.is_ordered(hash) {
            self.order(Order::TurnOn(hash.clone()), cx);
        }
    }

    /// Whether it is on, or would be if not all were off.
    pub fn is_on(&self, hash: &str, cx: &App) -> bool {
        let is_package_on = self.has_chosen_look(hash, cx) || self.chosen_scripts(cx).has(hash);
        is_package_on || self.host.read(cx).has_reader(hash)
    }

    /// The same, and also while it is still read after somebody turned it on.
    pub fn will_be_on(&self, hash: &str, cx: &App) -> bool {
        self.is_on(hash, cx) || self.is_ordered(hash)
    }

    /// How many of those that were added are on, also while all are off.
    pub fn count(&self, cx: &App) -> usize {
        let on = self.added.iter().filter(|one| self.is_on(&one.hash, cx));
        on.count()
    }

    /// How many the settings have as on. They know it at the start, before anybody looked into the folder.
    fn count_chosen(&self, cx: &App) -> usize {
        self.chosen(cx).len() + self.host.read(cx).readers().len()
    }

    pub fn has_chosen(&self, cx: &App) -> bool {
        self.count_chosen(cx) > 0
    }

    /// How many were at work when something went wrong. After an end that was not normal, those of the run before.
    pub fn count_for_report(&self, cx: &App) -> usize {
        let host = self.host.read(cx);
        if host.are_plugins_off() && !host.is_careful() {
            0
        } else if self.list == List::Known {
            self.count(cx)
        } else {
            self.count_chosen(cx)
        }
    }

    /// Turns all of them off, or on again as they were. Gives whether they are off now, or why nothing changed.
    pub fn toggle_all(&mut self, cx: &mut Context<Self>) -> Result<bool, Text> {
        let host = self.host.read(cx);
        if !host.keeps_choices() {
            return Err(words::NEEDS_LIBRARY);
        }
        if self.added.is_empty() && !self.has_chosen(cx) {
            return Err(words::NO_PLUGINS);
        }
        let are_off = !host.are_plugins_off();
        self.host
            .update(cx, |host, cx| host.set_plugins_off(are_off, cx));
        self.refusal = None;
        if are_off {
            self.cancel_shows(cx);
            self.hide_look(cx);
            self.scripts.update(cx, Scripts::turn_all_off);
        } else {
            self.show_chosen(cx);
        }
        cx.notify();
        Ok(are_off)
    }

    /// Takes away all that this package brought, and nothing of another one.
    fn put_away(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.orders.retain(|order| order.hash() != hash);
        self.gave_way.remove(hash);
        if self.has_chosen_look(hash, cx) {
            self.host.update(cx, |host, _| host.set_setting(LOOK, ""));
        }
        if self.on.as_ref().is_some_and(|on| on.hash == hash) {
            self.hide_look(cx);
        }
        let mut scripts = self.chosen_scripts(cx);
        if scripts.has(hash) {
            scripts.turn_off(hash);
            self.keep_scripts(&scripts, cx);
        }
        self.scripts
            .update(cx, |scripts, cx| scripts.turn_off(hash, cx));
        cx.notify();
    }

    fn hide_look(&mut self, cx: &mut Context<Self>) {
        self.on = None;
        show(OnTop::default(), None, Changed::default(), cx);
        self.player.update(cx, |player, _| player.play_sound(None));
        cx.notify();
    }

    /// What was said to any package with this name.
    fn kept_consent(&self, added: &Added, cx: &App) -> Consent {
        let setting = added.package().map(setting_of);
        let kept = setting.and_then(|setting| self.host.read(cx).setting(&setting));
        Consent::read(kept)
    }

    fn consent(&self, added: &Added, cx: &App) -> Consent {
        let consent = self.kept_consent(added, cx);
        // Anybody can use the name of a package, so what was said to one maker says nothing to another.
        if consent.by == added.maker() {
            consent
        } else {
            Consent::default()
        }
    }

    fn change_consent(
        &self,
        added: &Added,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Consent, &qaraoke_plugins::PackageAbout),
    ) {
        if let Some(about) = added.package() {
            let mut consent = self.consent(added, cx);
            change(&mut consent, about);
            let (setting, text) = (setting_of(about), consent.write());
            self.host
                .update(cx, |host, _| host.set_setting(&setting, &text));
            cx.notify();
        }
    }

    /// Whether somebody said yes to this very file, and to or against each thing that it may use. A reader may use nothing, so there is nothing to say.
    fn is_accepted(&self, added: &Added, cx: &App) -> bool {
        let Some(about) = added.package() else {
            return true;
        };
        let consent = self.consent(added, cx);
        let knows_script = added.place().is_none() || consent.is_about_scripts();
        // An earlier version of the app could not give it, so it did not count what was said then.
        let is_unasked = |wanted: &Use| self.gives(wanted) && consent.is_new(wanted);
        // Nobody is asked about a package that they make. It gets nothing until they allow that on its page.
        let is_answered = self.is_tried(added) || !about.uses.iter().any(is_unasked);
        consent.hash == added.hash && knows_script && is_answered
    }

    /// Whether this is the one that somebody makes just now.
    fn is_tried(&self, added: &Added) -> bool {
        self.tried.as_deref() == Some(&added.hash)
    }

    /// Whether this version can give it at all.
    pub fn gives(&self, wanted: &Use) -> bool {
        (self.gives)(wanted)
    }

    /// Whether it may use this, now that it is there.
    pub fn allows(&self, added: &Added, wanted: &Use, cx: &App) -> bool {
        self.is_accepted(added, cx) && self.consent(added, cx).allows(wanted)
    }

    /// Whether the version before did not want this, and whether somebody took it back from that one.
    pub fn compare(&self, added: &Added, wanted: &Use, cx: &App) -> Compared {
        let consent = self.consent(added, cx);
        if !self.gives(wanted) {
            Compared::NotYet
        } else if consent.is_taken_back(wanted) {
            Compared::TakenBack
        } else if !consent.hash.is_empty() && consent.is_new(wanted) {
            Compared::New
        } else {
            Compared::Same
        }
    }

    pub fn allow(&self, added: &Added, wanted: &Use, is_allowed: bool, cx: &mut Context<Self>) {
        if self.gives(wanted) && self.is_accepted(added, cx) {
            self.change_consent(added, cx, |consent, _| consent.allow(wanted, is_allowed));
            let allowed = self.allowed(added, cx);
            self.scripts
                .update(cx, |it, _| it.set_allowed(&added.hash, allowed));
        }
    }

    /// What its script gets, now that it is there.
    fn allowed(&self, added: &Added, cx: &App) -> Allowed {
        let allows = |wanted| self.allows(added, &wanted, cx);
        Allowed {
            voice: allows(Use::Microphone),
            phones: allows(Use::Phones),
        }
    }

    /// What its script asked the app to remember, or null. Another maker with the same name for computers gets nothing of it.
    fn remembered(&self, added: &Added, cx: &App) -> Value {
        let kept = added.package().map(memory_of);
        let kept = kept.and_then(|setting| self.host.read(cx).setting(&setting));
        let kept: Option<Value> = kept.and_then(|text| serde_json::from_str(text).ok());
        let mut kept = kept.unwrap_or_default();
        if kept["by"].as_str() == Some(added.maker()) {
            kept["value"].take()
        } else {
            Value::Null
        }
    }

    /// Unless it was removed by now.
    fn keep_remembered(&self, hash: &str, value: &Value, cx: &mut Context<Self>) {
        let added = self.find(hash);
        if let Some((added, about)) = added.and_then(|it| Some((it, it.package()?))) {
            let text = json!({"by": added.maker(), "value": value}).to_string();
            self.host
                .update(cx, |host, _| host.set_setting(&memory_of(about), &text));
        }
    }

    /// Keeps at once what a script has just asked to remember, when that still waits.
    fn keep_now(&self, hash: &str, cx: &mut Context<Self>) {
        let waiting = self
            .scripts
            .update(cx, |scripts, _| scripts.take_unkept(hash));
        if let Some(value) = waiting {
            self.keep_remembered(hash, &value, cx);
        }
    }

    /// Takes this name out of what the scripts remember, also of those that are off, damaged or gone. Nobody knows what else is about it, so all
    /// that one remembers goes.
    pub fn forget_name(&mut self, name: &str, cx: &mut Context<Self>) {
        self.scripts
            .update(cx, |scripts, cx| scripts.forget_name(name, cx));
        let with_it = memories_with(name, self.host.read(cx));
        self.clear(&with_it, cx);
    }

    pub fn answer(&self, added: &Added, question: &Question, cx: &App) -> String {
        self.consent(added, cx).answer(question).to_owned()
    }

    /// The answers as its script gets them.
    fn settings_of(&self, added: &Added, cx: &App) -> Map<String, Value> {
        let consent = self.consent(added, cx);
        let value = |question: &Question| question.value(consent.answer(question));
        let questions = added.questions().iter();
        questions.map(|one| (one.id.clone(), value(one))).collect()
    }

    pub fn set_answer(
        &mut self,
        added: &Added,
        question: &Question,
        answer: String,
        cx: &mut Context<Self>,
    ) {
        if self.is_accepted(added, cx) {
            self.change_consent(added, cx, |consent, _| consent.set_answer(question, answer));
            self.tell_answers_later(REST, cx);
        }
    }

    /// What was turned on a moment ago, after a yes to it that is still so.
    fn turn_on(&mut self, ready: Ready, cx: &mut Context<Self>) -> Result<(), Refusal> {
        if !self.is_accepted(&ready.added, cx) {
            // untested: only another yes in this moment, to a file with the same name for computers
            return Ok(());
        }
        self.add_font_of(&ready, cx)?;
        self.put_on(ready, cx)
    }

    /// Writes down that it is on, and shows it unless all are off. Without room for its script, nothing of it is on.
    fn put_on(&mut self, ready: Ready, cx: &mut Context<Self>) -> Result<(), Refusal> {
        let added = &ready.added;
        if let Some(place) = added.place() {
            let mut scripts = self.chosen_scripts(cx);
            let gone = scripts.turn_on(&added.hash, place);
            let gone = gone.map_err(|_| Refusal::NoRoom)?;
            self.keep_scripts(&scripts, cx);
            if let Some(gone) = gone {
                self.gave_way.insert(gone.hash.clone());
                self.scripts
                    .update(cx, |scripts, cx| scripts.turn_off(&gone.hash, cx));
            }
        }
        self.gave_way.remove(&added.hash);
        if added.has_look() {
            self.host
                .update(cx, |host, _| host.set_setting(LOOK, &added.hash));
        }
        self.show(ready, cx);
        Ok(())
    }

    /// At the start, and when all are on again. What nobody said yes to goes off.
    fn show_again(&mut self, ready: Ready, cx: &mut Context<Self>) -> Result<(), Refusal> {
        if !self.is_accepted(&ready.added, cx) {
            self.put_away(&ready.added.hash, cx);
            return Ok(());
        }
        self.add_font_of(&ready, cx)?;
        self.show(ready, cx);
        Ok(())
    }

    /// Shows what the settings have as on, which can be only its look or only its script.
    fn show(&mut self, ready: Ready, cx: &mut Context<Self>) {
        if self.host.read(cx).are_plugins_off() {
            return;
        }
        let Ready {
            added,
            look,
            script,
        } = ready;
        if let Some(look) = look.filter(|_| self.has_chosen_look(&added.hash, cx)) {
            self.show_look(added.hash.clone(), look, cx);
        }
        let chosen = self.chosen_scripts(cx);
        if let Some(mut script) = script.filter(|_| chosen.has(&added.hash)) {
            script.settings = self.settings_of(&added, cx);
            script.remembered = self.remembered(&added, cx);
            script.allowed = self.allowed(&added, cx);
            let order: Vec<_> = chosen.hashes().collect();
            self.scripts.update(cx, |scripts, cx| {
                scripts.turn_on(script, cx);
                scripts.arrange(&order, cx);
            });
        }
    }

    fn show_look(&mut self, hash: String, look: ReadyLook, cx: &mut Context<Self>) {
        let on_top = OnTop {
            colors: look.colors,
            typeface: look.typeface,
        };
        show(on_top, look.background, look.words, cx);
        // A sound of the look before would go on.
        self.player.update(cx, |player, _| player.play_sound(None));
        let clips = look.clips;
        self.on = Some(OnNow { hash, clips });
    }

    /// The only part of a look that can still fail. While all are off, nothing of it is needed.
    fn add_font_of(&mut self, ready: &Ready, cx: &App) -> Result<(), Refusal> {
        let is_off = self.host.read(cx).are_plugins_off();
        let look = ready.look.as_ref().filter(|_| !is_off);
        let typeface = look.and_then(|look| look.typeface.as_ref());
        typeface.map_or(Ok(()), |typeface| self.add_font(typeface, cx))
    }

    fn add_font(&mut self, typeface: &Typeface, cx: &App) -> Result<(), Refusal> {
        let fonts = cx.text_system();
        if !self.fonts.contains(typeface.family()) {
            let file = Cow::Owned(typeface.file().to_vec());
            fonts.add_fonts(vec![file]).map_err(|_| Refusal::Typeface)?;
            self.fonts.insert(typeface.family().to_owned());
        }
        // Another one that the system took in its place has no name here.
        let font = theme::font_of(typeface);
        let id = fonts.resolve_font(&font);
        let is_used = fonts.get_font_for_id(id) == Some(font);
        // A system can also take a font that it cannot read. All its letters are without a width then.
        // untested: here every font that is taken can be read, the CI on Windows has one that cannot
        let width = fonts.advance(id, px(100.), 'm').map(|size| size.width);
        // untested: the same
        let is_read = width.is_ok_and(|width| width > px(0.));
        // untested: the same
        (is_used && is_read).then_some(()).ok_or(Refusal::Typeface)
    }

    fn play(&self, clip: fn(&Clips) -> &Option<Arc<Clip>>, cx: &mut Context<Self>) {
        let clip = self.on.as_ref().and_then(|on| clip(&on.clips).clone());
        if clip.is_some() {
            self.player.update(cx, |player, _| player.play_sound(clip));
        }
    }

    /// Its sound begins with the last ten seconds, and ends when somebody ends a try before midnight.
    fn follow_countdown(&mut self, is_counting: bool, is_seen: bool, cx: &mut Context<Self>) {
        let was_counting = std::mem::replace(&mut self.was_counting, is_counting);
        if is_counting && !was_counting {
            self.play(|clips| &clips.countdown, cx);
        } else if was_counting && !is_seen {
            self.player.update(cx, |player, _| player.play_sound(None));
        }
    }

    /// The version that was there before the one that came last, and that one's own.
    pub fn replaced(&self) -> Option<&[String; 2]> {
        self.replaced.as_ref()
    }

    pub fn added(&self) -> &[Added] {
        &self.added
    }

    /// Whether a look shows now.
    pub fn has_look(&self) -> bool {
        self.on.is_some()
    }

    pub fn state(&self, added: &Added, cx: &App) -> Option<State> {
        let hash = &added.hash;
        if let Some(why) = self.scripts.read(cx).why_stopped(hash) {
            return Some(State::Stopped(why));
        }
        let scripts = self.chosen_scripts(cx);
        let has_look = self.has_chosen_look(hash, cx);
        if scripts.has(hash) {
            return (added.has_look() && !has_look).then_some(State::OnlyScript);
        }
        // One that somebody turned off is only off.
        let place = added.place();
        let place = place.filter(|_| has_look || self.gave_way.contains(hash))?;
        let other = scripts.on(place).and_then(|other| self.find(&other.hash));
        let gave_way = other.map(|other| State::GaveWay(place, other.name()));
        gave_way.or(has_look.then_some(State::OnlyLook))
    }

    fn find(&self, hash: &str) -> Option<&Added> {
        self.added.iter().find(|one| one.hash == hash)
    }

    /// The one whose script goes when this one comes to its place. Those of the same package go anyway.
    pub fn goes_for(
        &self,
        added: &Added,
        place: DrawsOn,
        cx: &App,
    ) -> Result<Option<&Added>, NoRoom> {
        let mut scripts = self.chosen_scripts(cx);
        for old in self.hashes_before(added, cx) {
            scripts.turn_off(&old);
        }
        let gone = scripts.turn_on(&added.hash, place)?;
        Ok(gone.and_then(|gone| self.find(&gone.hash)))
    }

    /// The page with the question closes, so a file that is still read has nobody to ask.
    pub fn close(&mut self) {
        self.reading = None;
        self.go_on();
    }

    /// Nobody waits for an answer any more, and what was said has been read. Whoever calls this draws again.
    pub fn go_on(&mut self) {
        (self.offer, self.refusal, self.replaced) = (None, None, None);
    }

    pub fn is_busy(&self) -> bool {
        self.work.is_some() || !self.orders.is_empty() || self.reading.is_some()
    }

    #[cfg(test)]
    pub fn give_all(&mut self) {
        self.gives = |_| true;
    }

    #[cfg(test)]
    pub fn is_tidying(&self) -> bool {
        self.tidying.is_some()
    }

    /// Why the one that somebody asked for last is not on.
    pub fn refusal(&self) -> Option<&Refusal> {
        self.refusal.as_ref()
    }
}

fn show(on_top: OnTop, picture: Option<Arc<RenderImage>>, words: Changed, cx: &mut App) {
    cx.set_global(on_top);
    cx.set_global(words);
    background::show_look(picture, cx);
}

/// Does this on another thread. What it reads is from somebody else.
fn read_in_background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
    cx: &App,
) -> Task<Result<T, Refusal>> {
    cx.background_spawn(async move {
        let broken = Err(Refusal::Package(Unfit::BrokenZip));
        // untested: nothing that we know makes one of the readers panic
        catch(Catcher::Background, work).unwrap_or(broken)
    })
}

impl Offer {
    fn read(file: &Path) -> Result<Self, Refusal> {
        if file.is_dir() {
            return Err(Refusal::Folder);
        }
        let file = Package::read_file(file)?;
        let hash = hash_of(&file);
        let added = if Plugin::is_one(&file) {
            // All of it is tried, because what it says about itself is not all that has to fit.
            let plugin = load(&file).map_err(Refusal::Reader)?;
            let what = What::Reader(plugin.about().clone());
            Added { hash, what }
        } else {
            let package = Package::from_zip(&file)?;
            Ready::of(&package, hash)?.added
        };
        let file = file.into();
        Ok(Self { file, added })
    }
}

/// How what a plugin wants stands to the version before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compared {
    Same,
    New,
    TakenBack,
    /// No version can give it so far.
    NotYet,
}

/// Whether the copy is not there any more.
fn is_gone(copy: &Path) -> bool {
    match fs::remove_file(copy) {
        Ok(()) => true,
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

impl Ready {
    fn new(file: &[u8]) -> Result<Self, Refusal> {
        Self::of(&Package::from_zip(file)?, hash_of(file))
    }

    fn of(package: &Package, hash: String) -> Result<Self, Refusal> {
        let look = package.look().map(|look| ReadyLook::read(look, &hash));
        Ok(Self {
            look: look.transpose()?,
            script: read_script(package, &hash)?,
            added: Added::of_package(package, hash),
        })
    }
}

impl ReadyLook {
    fn read(look: &qaraoke_plugins::Look, hash: &str) -> Result<Self, Refusal> {
        if let Some(colors) = &look.colors {
            colors.check().map_err(Refusal::TooClose)?;
        }
        // The name inside of a font has room for 63 letters.
        let typeface =
            |file: &Arc<[u8]>| Typeface::read(file, &hash[..32], theme::FONT_FILE).map(Arc::new);
        let typeface = look.typeface.as_ref().map(typeface).transpose();
        let picture = |file: &Arc<[u8]>| background::read_look(file);
        let background = look.background.as_ref().map(picture).transpose();
        Ok(Self {
            colors: look.colors,
            typeface: typeface.map_err(|_| Refusal::Typeface)?,
            background: background.map_err(Refusal::Background)?,
            clips: Clips::read(&look.sounds)?,
            words: Changed::new(&look.words).map_err(Refusal::Words)?,
        })
    }
}

impl Clips {
    fn read(sounds: &Sounds) -> Result<Self, Refusal> {
        let clip = |sound: &Option<Arc<[u8]>>, name: &str| {
            let clip = sound.as_ref().map(|file| Clip::read(file)).transpose();
            clip.map(|clip| clip.map(Arc::new))
                .map_err(|_| Refusal::Sound(name.to_owned()))
        };
        Ok(Self {
            start: clip(&sounds.start, "start")?,
            end: clip(&sounds.end, "end")?,
            countdown: clip(&sounds.countdown, "countdown")?,
        })
    }
}

/// Writes our copy of a file as a whole, in a folder that may not be there yet. The same file again changes nothing.
pub(crate) fn keep(file: &[u8], copy: &Path) -> io::Result<()> {
    copy.parent().map_or(Ok(()), fs::create_dir_all)?;
    saving::write(copy, file)
}
