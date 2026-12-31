//! What other people made and somebody added: one look at a time, and what reads other kinds of songs, which `Host` runs.
//!
//! A look lies on top of what somebody chose in the settings and never writes into it, so without it everything is as
//! before. The app keeps the file under its SHA-256, and only that is kept about what is on.

mod added;
mod consent;
mod script;
#[cfg(test)]
pub(crate) mod tests;

use std::{
    borrow::Cow,
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::{App, Context, Entity, RenderImage, Subscription, Task, prelude::*, px};
use qaraoke_engine::Clip;
use qaraoke_plugins::{
    LookColors, Package, Plugin, Question, Sounds, Token, Typeface, Unfit, Use, hash_of, is_hash,
};
use qaraoke_song::{Catcher, catch};

use crate::{
    background,
    countdown::Countdown,
    host::{
        Host, NotOn,
        plugins::{folder, load},
    },
    player::{Player, PlayerEvent},
    saving,
    theme::{self, OnTop},
    words::{self, Changed, Text},
};

use added::copy_of_package;
pub use added::{Added, What};
use consent::{Consent, setting_of};
use script::read_script;
pub use script::script_in;
#[cfg(test)]
pub(crate) use script::with_copies;

/// The setting with the SHA-256 of the package whose look is on, or nothing.
const LOOK: &str = "look";

/// Why a package is not on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Package(Unfit),
    /// It reads songs, and does not fit.
    Reader(qaraoke_plugins::Refusal),
    /// It has a script only, which nobody can turn on yet.
    NoLook,
    /// The picture with this name, for the script.
    Picture(String, background::Refusal),
    /// These two of its colours are too close to each other, or the text is the darker one.
    TooClose([Token; 2]),
    Typeface,
    Background(background::Refusal),
    /// The one with this name.
    Sound(&'static str),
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

/// A look of which every part was read and fits.
struct Ready {
    hash: String,
    colors: Option<LookColors>,
    typeface: Option<Arc<Typeface>>,
    background: Option<Arc<RenderImage>>,
    clips: Clips,
    words: Changed,
}

pub struct Plugins {
    /// Has our copies.
    folder: PathBuf,
    host: Entity<Host>,
    player: Entity<Player>,
    added: Vec<Added>,
    /// `added` says what is in the folder.
    has_looked: bool,
    offer: Option<Offer>,
    /// The versions of the plugin that came last: the one before, and its own.
    replaced: Option<[String; 2]>,
    /// The sounds of the look that shows.
    on: Option<Clips>,
    refusal: Option<Refusal>,
    /// Turns something on. Only the last one that somebody asked for counts.
    work: Option<Task<()>>,
    /// The SHA-256 of the look that `work` opens, when it is one that was added before.
    opening: Option<String>,
    /// Reads a file for an offer, also while another plugin is on its way.
    reading: Option<Task<()>>,
    /// Copies that have to go. One that is on a slow disk may still be there when somebody does something else.
    leaving: Vec<PathBuf>,
    /// Somebody said yes to the offer while copies were going. One of them may be the same file.
    accepts_later: bool,
    tidying: Option<Task<()>>,
    /// GPUI cannot forget a font, so each is added once.
    fonts: HashSet<String>,
    was_counting: bool,
    _subscriptions: [Subscription; 2],
}

impl Plugins {
    pub fn new(
        data_folder: &Path,
        host: Entity<Host>,
        player: Entity<Player>,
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
        ];
        Self {
            folder: folder(data_folder),
            host,
            player,
            added: Vec::new(),
            has_looked: false,
            offer: None,
            replaced: None,
            on: None,
            refusal: None,
            work: None,
            opening: None,
            reading: None,
            leaving: Vec::new(),
            accepts_later: false,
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
        self.accepts_later = !self.leaving.is_empty();
        if self.accepts_later {
            return;
        }
        let Some(Offer { file, added }) = self.offer.take() else {
            return;
        };
        if added.reader().is_some() {
            return self.accept_reader(&file, added, cx);
        }
        let folder = self.folder.clone();
        let keep = move || {
            let ready = Ready::new(&file)?;
            keep(&file, &copy_of_package(&folder, &ready.hash)).map_err(|_| Refusal::NotSaved)?;
            Ok(ready)
        };
        self.begin(
            keep,
            move |this, ready, cx| {
                this.add_font_of(&ready, cx)?;
                // First, so that no look is ever on that nobody said yes to, also when the app is ended in between.
                this.change_consent(&added, cx, |consent, about| {
                    *consent = consent.for_file(&added.hash, about)
                });
                this.put_on(ready, cx);
                this.take_in(added.clone(), cx);
                Ok(())
            },
            cx,
        );
    }

    fn accept_reader(&mut self, file: &[u8], added: Added, cx: &mut Context<Self>) {
        let old = self
            .replaced_by(&added)
            .map(|one| one.hash.clone())
            .collect();
        let file = file.to_vec();
        let on = self
            .host
            .update(cx, |host, cx| host.turn_on_plugin(file, old, cx));
        self.wait_for(
            async move { on.await.map_err(Refusal::from) },
            |this, _, cx| {
                this.take_in(added, cx);
                Ok(())
            },
            cx,
        );
    }

    /// It is on now, so the versions before it can go.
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
        if let Some(about) = added.package().filter(|_| self.is_accepted(&added, cx)) {
            let setting = setting_of(about);
            self.host
                .update(cx, |host, _| host.set_setting(&setting, ""));
        }
        self.leaving.push(added.copy(&self.folder));
        self.tidy(cx);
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
                this.added = added;
                this.has_looked = true;
                this.leaving.retain(|copy| !gone.contains(copy));
                if has_failed {
                    this.refusal = Some(Refusal::NotRemoved);
                }
                if this.accepts_later {
                    this.accept(cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Looks what was added, and turns the look on that was on last time, also when the app was ended by force since then.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        self.tidy(cx);
        self.show_look(cx);
    }

    fn show_look(&mut self, cx: &mut Context<Self>) {
        let host = self.host.read(cx);
        let last = host.setting(LOOK).filter(|hash| is_hash(hash));
        if let Some(hash) = last.filter(|_| !host.are_plugins_off()).map(str::to_owned) {
            self.open_look(hash, cx);
        }
    }

    fn open_look(&mut self, hash: String, cx: &mut Context<Self>) {
        let copy = copy_of_package(&self.folder, &hash);
        let opening = Some(hash.clone());
        let open = move || {
            let file = Package::read_file(&copy)?;
            // Somebody may have changed it, or the disk did.
            if hash_of(&file) == hash {
                Ready::new(&file)
            } else {
                Err(Refusal::Damaged)
            }
        };
        let then = |this: &mut Self, ready, cx: &mut Context<Self>| {
            this.add_font_of(&ready, cx)?;
            this.put_on(ready, cx);
            Ok(())
        };
        self.begin(open, then, cx);
        self.opening = opening;
    }

    /// Turns one on that was added before, or off. A package that nobody said yes to is offered again.
    pub fn set_on(&mut self, hash: &str, is_on: bool, cx: &mut Context<Self>) {
        let Some(added) = self.added.iter().find(|one| one.hash == hash).cloned() else {
            return;
        };
        self.work
            .take_if(|_| !is_on && self.opening.as_deref() == Some(hash));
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
            self.turn_off(cx);
        } else if !self.is_accepted(added, cx) {
            self.look_at(added.copy(&self.folder), cx);
        } else {
            self.open_look(hash.clone(), cx);
        }
    }

    /// Whether it is on, or would be if not all were off.
    pub fn is_on(&self, hash: &str, cx: &App) -> bool {
        let host = self.host.read(cx);
        host.setting(LOOK) == Some(hash) || host.has_reader(hash)
    }

    /// How many of those that were added are on, also while all are off.
    pub fn count(&self, cx: &App) -> usize {
        let on = self.added.iter().filter(|one| self.is_on(&one.hash, cx));
        on.count()
    }

    /// How many the settings have as on. They know it at the start, before anybody looked into the folder.
    fn count_chosen(&self, cx: &App) -> usize {
        let host = self.host.read(cx);
        usize::from(host.setting(LOOK).is_some_and(is_hash)) + host.readers().len()
    }

    pub fn has_chosen(&self, cx: &App) -> bool {
        self.count_chosen(cx) > 0
    }

    /// How many were at work when something went wrong. After an end that was not normal, those of the run before.
    pub fn count_for_report(&self, cx: &App) -> usize {
        let host = self.host.read(cx);
        if host.are_plugins_off() && !host.is_careful() {
            0
        } else if self.has_looked {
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
            self.hide_look(cx);
        } else {
            self.show_look(cx);
        }
        cx.notify();
        Ok(are_off)
    }

    /// Shows everything again as somebody chose it.
    fn turn_off(&mut self, cx: &mut Context<Self>) {
        self.host.update(cx, |host, _| host.set_setting(LOOK, ""));
        self.hide_look(cx);
    }

    fn hide_look(&mut self, cx: &mut Context<Self>) {
        self.on = None;
        show(OnTop::default(), None, Changed::default(), cx);
        self.player.update(cx, |player, _| player.play_sound(None));
        cx.notify();
    }

    fn consent(&self, added: &Added, cx: &App) -> Consent {
        let setting = added.package().map(setting_of);
        let kept = setting.and_then(|setting| self.host.read(cx).setting(&setting));
        let consent = Consent::read(kept);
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

    /// Whether somebody said yes to this very file. A reader may use nothing, so there is nothing to say.
    fn is_accepted(&self, added: &Added, cx: &App) -> bool {
        added.package().is_none() || self.consent(added, cx).hash == added.hash
    }

    /// Whether it may use this, now that it is there.
    pub fn allows(&self, added: &Added, wanted: &Use, cx: &App) -> bool {
        self.is_accepted(added, cx) && self.consent(added, cx).allows(wanted)
    }

    /// Whether the version before did not want this, and whether somebody took it back from that one.
    pub fn compare(&self, added: &Added, wanted: &Use, cx: &App) -> Compared {
        let consent = self.consent(added, cx);
        if consent.is_taken_back(wanted) {
            Compared::TakenBack
        } else if !consent.hash.is_empty() && consent.is_new(wanted) {
            Compared::New
        } else {
            Compared::Same
        }
    }

    pub fn allow(&self, added: &Added, wanted: &Use, is_allowed: bool, cx: &mut Context<Self>) {
        if self.is_accepted(added, cx) {
            self.change_consent(added, cx, |consent, _| consent.allow(wanted, is_allowed));
        }
    }

    pub fn answer(&self, added: &Added, question: &Question, cx: &App) -> String {
        self.consent(added, cx).answer(question).to_owned()
    }

    pub fn set_answer(
        &self,
        added: &Added,
        question: &Question,
        answer: String,
        cx: &mut Context<Self>,
    ) {
        if self.is_accepted(added, cx) {
            self.change_consent(added, cx, |consent, _| consent.set_answer(question, answer));
        }
    }

    fn begin<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) -> Result<(), Refusal> + 'static,
        cx: &mut Context<Self>,
    ) {
        let work = read_in_background(work, cx);
        self.wait_for(work, then, cx);
    }

    fn wait_for<T: 'static>(
        &mut self,
        work: impl Future<Output = Result<T, Refusal>> + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) -> Result<(), Refusal> + 'static,
        cx: &mut Context<Self>,
    ) {
        (self.refusal, self.opening) = (None, None);
        self.work = Some(cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |this, cx| {
                this.work = None;
                this.refusal = done.and_then(|done| then(this, done, cx)).err();
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn put_on(&mut self, ready: Ready, cx: &mut Context<Self>) {
        if self.host.read(cx).are_plugins_off() {
            self.host
                .update(cx, |host, _| host.set_setting(LOOK, &ready.hash));
            return;
        }
        let on_top = OnTop {
            colors: ready.colors,
            typeface: ready.typeface,
        };
        show(on_top, ready.background, ready.words, cx);
        self.host
            .update(cx, |host, _| host.set_setting(LOOK, &ready.hash));
        // A sound of the look before would go on.
        self.player.update(cx, |player, _| player.play_sound(None));
        self.on = Some(ready.clips);
    }

    /// The only part of a look that can still fail. While all are off, nothing of it is needed.
    fn add_font_of(&mut self, ready: &Ready, cx: &App) -> Result<(), Refusal> {
        let is_off = self.host.read(cx).are_plugins_off();
        let typeface = ready.typeface.as_ref().filter(|_| !is_off);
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
        let clip = self.on.as_ref().and_then(|clips| clip(clips).clone());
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

    /// The page with the question closes, so a file that is still read has nobody to ask.
    pub fn close(&mut self) {
        self.reading = None;
        self.go_on();
    }

    /// Nobody waits for an answer any more, and what was said has been read. Whoever calls this draws again.
    pub fn go_on(&mut self) {
        (self.offer, self.refusal, self.replaced) = (None, None, None);
        self.accepts_later = false;
    }

    pub fn is_busy(&self) -> bool {
        self.work.is_some() || self.reading.is_some()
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
            Ready::of(&package, hash.clone())?;
            // It does not run yet, but nothing that is broken is taken.
            read_script(&package, &hash)?;
            Added::of_package(&package, hash)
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
        let look = package.look().ok_or(Refusal::NoLook)?;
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
            hash,
        })
    }
}

impl Clips {
    fn read(sounds: &Sounds) -> Result<Self, Refusal> {
        let clip = |sound: &Option<Arc<[u8]>>, name| {
            let clip = sound.as_ref().map(|file| Clip::read(file)).transpose();
            clip.map(|clip| clip.map(Arc::new))
                .map_err(|_| Refusal::Sound(name))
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
