//! What other people made and somebody turned on: one look at a time, and the scripts, which `scripts.rs` runs.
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
use qaraoke_plugins::{
    Drawing, Look, LookColors, Package, PackageAbout, Sounds, Token, Typeface, Unfit, hash_of,
    is_hash,
    script::{Pixels, Source},
    shown,
};
use qaraoke_song::{Catcher, catch};

use crate::{
    background,
    countdown::Countdown,
    host::Host,
    player::{Player, PlayerEvent},
    scripts::{self, Scripts},
    theme::{self, OnTop},
    words::Changed,
};

/// The setting with the SHA-256 of the package whose look is on, or nothing.
const LOOK: &str = "look";

/// The same for the packages whose script is on, in the order in which they were turned on, with a space between two.
const SCRIPTS: &str = "scripts";

/// All pictures of a script together. They take four bytes for each.
const MOST_PIXELS: u64 = 8_000_000;
const MOST_PICTURES: usize = 32;

/// Why a package is not on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Package(Unfit),
    /// Four scripts lie on top already.
    NoRoom,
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

/// A package of which every part was read and fits.
struct Ready {
    hash: String,
    about: PackageAbout,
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
    scripts: Entity<Scripts>,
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
        ];
        Self {
            folder: data_folder.join("plugins"),
            host,
            player,
            scripts,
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
            keep(&file, &copy(&folder, &ready.hash)).map_err(|_| Refusal::NotSaved)?;
            Ok(ready)
        };
        self.begin(move || vec![add()], cx);
    }

    /// Turns on a package that was added before.
    pub fn turn_on(&mut self, hash: String, cx: &mut Context<Self>) {
        let folder = self.folder.clone();
        self.begin(move || vec![open(&folder, &hash)], cx);
    }

    /// Turns on what was on last time, also when the app was ended by force since then.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        let host = self.host.read(cx);
        let kept = |setting| host.setting(setting).unwrap_or_default().to_owned();
        let (look, scripts) = (kept(LOOK), kept(SCRIPTS));
        let is_known = |hash: &str| is_hash(hash).then(|| hash.to_owned());
        let look = is_known(&look);
        // One package can have both, and only one of them on.
        let of_scripts = scripts.split(' ').filter_map(is_known);
        let wanted: Vec<_> = of_scripts
            .map(|hash| (hash, false))
            .chain(look.map(|hash| (hash, true)))
            .collect();
        if wanted.is_empty() {
            return;
        }
        let folder = self.folder.clone();
        let read = move || {
            let read = |(hash, is_look): (String, bool)| {
                let mut ready = open(&folder, &hash)?;
                if is_look {
                    ready.script = None;
                } else {
                    ready.look = None;
                }
                Ok(ready)
            };
            wanted.into_iter().map(read).collect()
        };
        self.begin(read, cx);
    }

    /// Shows everything again as somebody chose it.
    pub fn turn_off(&mut self, cx: &mut Context<Self>) {
        (self.work, self.on, self.refusal) = (None, None, None);
        self.host.update(cx, |host, _| host.set_setting(LOOK, ""));
        let on: Vec<_> = self.scripts.read(cx).hashes().map(str::to_owned).collect();
        on.iter().for_each(|hash| self.turn_script_off(hash, cx));
        show(OnTop::default(), None, Changed::default(), cx);
        self.player.update(cx, |player, _| player.play_sound(None));
        cx.notify();
    }

    /// Turns off the script of the package with this SHA-256. Its look stays.
    pub fn turn_script_off(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.scripts
            .update(cx, |scripts, cx| scripts.turn_off(hash, cx));
        self.keep_scripts(cx);
    }

    fn keep_scripts(&self, cx: &mut Context<Self>) {
        let on = self.scripts.read(cx).hashes().collect::<Vec<_>>().join(" ");
        if self.host.read(cx).setting(SCRIPTS).unwrap_or_default() != on {
            self.host
                .update(cx, |host, _| host.set_setting(SCRIPTS, &on));
        }
    }

    fn begin(
        &mut self,
        work: impl FnOnce() -> Vec<Result<Ready, Refusal>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let work = move || {
            let broken = vec![Err(Refusal::Package(Unfit::BrokenZip))];
            // untested: nothing that we know makes one of the readers panic
            catch(Catcher::Background, work).unwrap_or(broken)
        };
        let work = cx.background_spawn(async move { work() });
        self.work = Some(cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |this, cx| {
                this.work = None;
                this.refusal = None;
                for done in done {
                    let refusal = done.and_then(|ready| this.put_on(ready, cx)).err();
                    this.refusal = this.refusal.take().or(refusal);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn put_on(&mut self, ready: Ready, cx: &mut Context<Self>) -> Result<(), Refusal> {
        let Ready {
            hash,
            about,
            look,
            script,
        } = ready;
        let has_room = |script| self.scripts.read(cx).has_room(script);
        // Before the look, so that not only a half of the package is on.
        if !script.as_ref().is_none_or(has_room) {
            return Err(Refusal::NoRoom);
        }
        if let Some(look) = look {
            self.put_look_on(look, hash, about, cx)?;
        }
        if let Some(script) = script {
            self.scripts
                .update(cx, |scripts, cx| scripts.turn_on(script, cx));
            self.keep_scripts(cx);
        }
        Ok(())
    }

    fn put_look_on(
        &mut self,
        ready: ReadyLook,
        hash: String,
        about: PackageAbout,
        cx: &mut Context<Self>,
    ) -> Result<(), Refusal> {
        if let Some(typeface) = &ready.typeface {
            self.add_font(typeface, cx)?;
        }
        let on_top = OnTop {
            colors: ready.colors,
            typeface: ready.typeface,
        };
        show(on_top, ready.background, ready.words, cx);
        self.host
            .update(cx, |host, _| host.set_setting(LOOK, &hash));
        // A sound of the look before would go on.
        self.player.update(cx, |player, _| player.play_sound(None));
        self.on = Some(On {
            hash,
            about,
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
        let about = package.about();
        let look = package.look().map(|look| ReadyLook::of(look, &hash));
        let script = package.drawing();
        let script = script.map(|script| read_script(script, about, &hash));
        Ok(Self {
            about: about.clone(),
            look: look.transpose()?,
            script: script.transpose()?,
            hash,
        })
    }
}

impl ReadyLook {
    fn of(look: &Look, hash: &str) -> Result<Self, Refusal> {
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

fn read_script(
    drawing: &Drawing,
    about: &PackageAbout,
    hash: &str,
) -> Result<scripts::Ready, Refusal> {
    let mut left = MOST_PIXELS;
    let (mut names, mut images, mut pixels) = (Vec::new(), Vec::new(), Vec::new());
    for (name, file) in &drawing.images {
        if images.len() == MOST_PICTURES {
            return Err(Refusal::Picture(shown(name), background::Refusal::TooLarge));
        }
        // untested: the same
        let broken = || Refusal::Picture(shown(name), background::Refusal::Broken);
        let image = background::read_plain(file, left)
            .map_err(|refusal| Refusal::Picture(shown(name), refusal))?;
        left -= u64::from(image.width()) * u64::from(image.height());
        let width = image.width() as usize;
        let image = background::for_display(image);
        // untested: a picture that was read is whole
        let of_guard = Pixels::new(width, Arc::new(Frame(image.clone()))).ok_or_else(broken)?;
        pixels.push(of_guard);
        images.push(image);
        names.push(name.clone());
    }
    Ok(scripts::Ready {
        hash: hash.to_owned(),
        id: about.id.clone(),
        name: about.name.clone(),
        on: drawing.on,
        source: Source {
            text: drawing.script.clone(),
            images: names,
        },
        images,
        pixels: pixels.into(),
    })
}

/// The bytes of a picture that is there anyway.
struct Frame(Arc<RenderImage>);

impl AsRef<[u8]> for Frame {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes(0).unwrap_or_default()
    }
}

/// The script of the package in this folder, for a measurement.
pub fn script_in(folder: &Path) -> Result<scripts::Ready, Refusal> {
    let ready = Ready::of(&Package::from_folder(folder)?, "0".repeat(64))?;
    ready.script.ok_or(Refusal::Package(Unfit::Empty))
}

/// Reads our copy of a package.
fn open(folder: &Path, hash: &str) -> Result<Ready, Refusal> {
    let file = Package::read_file(&copy(folder, hash))?;
    // Somebody may have changed it, or the disk did.
    if hash_of(&file) == hash {
        Ready::new(&file)
    } else {
        Err(Refusal::Damaged)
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

fn copy(folder: &Path, hash: &str) -> PathBuf {
    folder.join(hash).with_extension("qaraoke")
}

/// Writes our copy of a file, in a folder that may not be there yet. It gets its name last, so that one with a name is whole.
/// The same file again changes nothing.
pub(crate) fn keep(file: &[u8], copy: &Path) -> io::Result<()> {
    copy.parent().map_or(Ok(()), fs::create_dir_all)?;
    let unfinished = copy.with_extension("new");
    fs::write(&unfinished, file)?;
    fs::rename(unfinished, copy)
}
