//! What other people made and somebody turned on. For now that is one look at a time.
//!
//! A look lies on top of what somebody chose in the settings and never writes into it, so without it everything is as
//! before. The app keeps the packed file under its SHA-256, and only that is kept about what is on.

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
use qaraoke_plugins::{LookColors, Package, PackageAbout, Sounds, Token, Typeface, Unfit};
use qaraoke_song::{Catcher, catch};
use sha2::{Digest, Sha256};

use crate::{
    background,
    countdown::Countdown,
    host::Host,
    player::{Player, PlayerEvent},
    theme::{self, OnTop},
    words::Changed,
};

/// The setting with the SHA-256 of the package whose look is on, or nothing.
const LOOK: &str = "look";

/// Why a package is not on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Package(Unfit),
    /// It has a script only, which nothing runs yet.
    NoLook,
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
    NotSaved,
}

impl From<Unfit> for Refusal {
    fn from(unfit: Unfit) -> Self {
        Self::Package(unfit)
    }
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
    about: PackageAbout,
    colors: Option<LookColors>,
    typeface: Option<Arc<Typeface>>,
    background: Option<Arc<RenderImage>>,
    clips: Clips,
    words: Changed,
}

struct On {
    hash: String,
    about: PackageAbout,
    clips: Clips,
}

pub struct Plugins {
    /// Has our copies.
    folder: PathBuf,
    host: Entity<Host>,
    player: Entity<Player>,
    on: Option<On>,
    refusal: Option<Refusal>,
    /// Only the last thing that somebody asked for counts.
    work: Option<Task<()>>,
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
            folder: data_folder.join("plugins"),
            host,
            player,
            on: None,
            refusal: None,
            work: None,
            fonts: HashSet::new(),
            was_counting: false,
            _subscriptions: subscriptions,
        }
    }

    /// Takes a copy of this package and turns it on. When it does not fit, everything stays as it was.
    pub fn add(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        let folder = self.folder.clone();
        let add = move || {
            let file = Package::read_file(&file)?;
            let ready = Ready::new(&file)?;
            keep(&file, &folder, &ready.hash).map_err(|_| Refusal::NotSaved)?;
            Ok(ready)
        };
        self.begin(add, cx);
    }

    /// Turns on a package that was added before.
    pub fn turn_on(&mut self, hash: String, cx: &mut Context<Self>) {
        let folder = self.folder.clone();
        let open = move || {
            let file = Package::read_file(&copy(&folder, &hash))?;
            // Somebody may have changed it, or the disk did.
            if hash_of(&file) == hash {
                Ready::new(&file)
            } else {
                Err(Refusal::Damaged)
            }
        };
        self.begin(open, cx);
    }

    /// Turns on what was on last time, also when the app was ended by force since then.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        let last = self.host.read(cx).setting(LOOK).map(str::to_owned);
        if let Some(hash) = last.filter(|hash| is_hash(hash)) {
            self.turn_on(hash, cx);
        }
    }

    /// Shows everything again as somebody chose it.
    pub fn turn_off(&mut self, cx: &mut Context<Self>) {
        (self.work, self.on, self.refusal) = (None, None, None);
        self.host.update(cx, |host, _| host.set_setting(LOOK, ""));
        show(OnTop::default(), None, Changed::default(), cx);
        self.player.update(cx, |player, _| player.play_sound(None));
        cx.notify();
    }

    fn begin(
        &mut self,
        work: impl FnOnce() -> Result<Ready, Refusal> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let work = move || {
            let broken = Err(Refusal::Package(Unfit::BrokenZip));
            // untested: nothing that we know makes one of the readers panic
            catch(Catcher::Background, work).unwrap_or(broken)
        };
        let work = cx.background_spawn(async move { work() });
        self.work = Some(cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |this, cx| {
                this.work = None;
                this.refusal = done.and_then(|ready| this.put_on(ready, cx)).err();
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn put_on(&mut self, ready: Ready, cx: &mut Context<Self>) -> Result<(), Refusal> {
        if let Some(typeface) = &ready.typeface {
            self.add_font(typeface, cx)?;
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
        self.on = Some(On {
            hash: ready.hash,
            about: ready.about,
            clips: ready.clips,
        });
        Ok(())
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

    /// What the package that is on says about itself, with its SHA-256.
    pub fn on(&self) -> Option<(&PackageAbout, &str)> {
        self.on.as_ref().map(|on| (&on.about, on.hash.as_str()))
    }

    pub fn is_busy(&self) -> bool {
        self.work.is_some()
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
            about: package.about().clone(),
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

fn hash_of(file: &[u8]) -> String {
    let hash = Sha256::digest(file);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// It becomes the name of a file.
fn is_hash(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn copy(folder: &Path, hash: &str) -> PathBuf {
    folder.join(hash).with_extension("qaraoke")
}

/// It gets its name last, so that one with a name is whole. The same file again changes nothing.
fn keep(file: &[u8], folder: &Path, hash: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let (copy, unfinished) = (copy(folder, hash), folder.join(hash).with_extension("new"));
    fs::write(&unfinished, file)?;
    fs::rename(unfinished, copy)
}
