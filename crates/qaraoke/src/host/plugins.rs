//! Which plugins read songs, now and at the next start.

use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

use gpui::{AppContext, Context, Task};
use qaraoke_library::Library;
use qaraoke_plugins::{Plugin, Refusal, hash_of, is_hash};
use qaraoke_song::{Catcher, catch};

use super::{Host, HostEvent};
use crate::{
    log::{self, Event},
    plugins::keep,
    reader::Plugins,
    settings_page::OFF,
};

/// The setting with the SHA-256 of each plugin that is on, with a space between them and the one that was turned on last at
/// the end. One whose copy is lost stays in it, so that its songs are back when the copy is.
const READERS: &str = "readers";

/// The setting that is [`OFF`] while all plugins are off, whatever each of them has.
const ALL: &str = "plugins";

/// Why a plugin is not turned on. Everything stays as it was.
#[derive(Debug, PartialEq, Eq)]
pub enum NotOn {
    Refused(Refusal),
    /// The app could not keep a copy of it.
    NotSaved(io::ErrorKind),
    /// Without a library, the next start would not know about it.
    NoLibrary,
}

/// What this run knows about the plugins, and the next one does not.
#[derive(Default)]
pub(super) struct Run {
    /// The last run did not end normally, so this one started without plugins.
    is_careful: bool,
    /// Those whose copy could not be read. Nobody tries them again until somebody turns them on.
    lost: HashSet<String>,
    loading: Option<Task<()>>,
}

impl Run {
    pub fn new(is_careful: bool) -> Self {
        Self {
            is_careful,
            ..Self::default()
        }
    }
}

impl Host {
    /// Whether a choice is kept. It is not before the library is open, or when it cannot be opened.
    pub fn keeps_choices(&self) -> bool {
        self.has_library() || self.meanwhile.is_some()
    }

    pub fn are_plugins_off(&self) -> bool {
        self.run.is_careful || self.setting(ALL) == Some(OFF)
    }

    /// Whether all are off only because the last run did not end normally.
    pub fn is_careful(&self) -> bool {
        self.run.is_careful
    }

    /// Turns all plugins off, or those on again that were on. What each of them has stays as it is.
    pub fn set_plugins_off(&mut self, are_off: bool, cx: &mut Context<Self>) {
        self.run.is_careful = false;
        self.set_setting(ALL, if are_off { OFF } else { "on" });
        self.run.lost.clear();
        self.follow_readers(cx);
    }

    /// The SHA-256 of each plugin that reads songs and is on, also while all are off. The one that was turned on last is at
    /// the end.
    pub fn readers(&self) -> Vec<String> {
        let on = self.setting(READERS).unwrap_or_default();
        on.split_whitespace().map(str::to_owned).collect()
    }

    pub fn has_reader(&self, hash: &str) -> bool {
        self.readers().iter().any(|one| one == hash)
    }

    /// Lets this plugin, the content of a `.wasm` file, read the files with its endings, now and after the next start. The
    /// result is its SHA-256. It takes the place of the ones in `replaces`, which are other versions of it.
    ///
    /// It is translated in the background, which can take 175 MB for a moment.
    pub fn turn_on_plugin(
        &mut self,
        file: Vec<u8>,
        replaces: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Task<Result<String, NotOn>> {
        if !self.keeps_choices() {
            return Task::ready(Err(NotOn::NoLibrary));
        }
        let folder = folder(&self.data_folder);
        let added = cx.background_spawn(async move {
            let plugin = load(&file).map_err(NotOn::Refused)?;
            let hash = hash_of(&file);
            keep(&file, &copy(&folder, &hash)).map_err(|error| NotOn::NotSaved(error.kind()))?;
            Ok((hash, plugin))
        });
        cx.spawn(async move |this, cx| {
            let (hash, plugin) = added.await?;
            let _ = this.update(cx, |this, cx| {
                this.run.lost.remove(&hash);
                let mut on = this.readers();
                on.retain(|one| *one != hash && !replaces.contains(one));
                on.push(hash.clone());
                this.set_setting(READERS, &on.join(" "));
                this.run_readers(HashMap::from([(hash.clone(), plugin)]), cx);
            });
            Ok(hash)
        })
    }

    /// Turns one on that was added before, or off. Off, its songs are out of reach, unless another one reads them. Our copy
    /// stays.
    pub fn set_reader(&mut self, hash: &str, is_on: bool, cx: &mut Context<Self>) {
        self.run.lost.remove(hash);
        let mut on = self.readers();
        on.retain(|one| one != hash);
        on.extend(is_on.then(|| hash.to_owned()));
        self.set_setting(READERS, &on.join(" "));
        self.follow_readers(cx);
    }

    /// How many songs each plugin reads that is on, by its SHA-256.
    pub fn songs_of_readers(&self) -> HashMap<String, usize> {
        let mut songs = HashMap::new();
        for song in self.search("").iter().filter(|song| song.is_available) {
            if let Some(hash) = self.plugins.hash_of_reader(&song.path) {
                *songs.entry(hash).or_default() += 1;
            }
        }
        songs
    }

    /// Whether the scan stopped asking this one, because it reached its limit on file after file.
    pub fn has_given_up(&self, hash: &str) -> bool {
        self.plugins.has_given_up(hash)
    }

    /// Whether it is on and does not read, because our copy of it is gone or not what it was.
    pub fn is_reader_lost(&self, hash: &str) -> bool {
        self.run.lost.contains(hash)
    }

    fn wanted_readers(&self) -> Vec<String> {
        if self.are_plugins_off() {
            Vec::new()
        } else {
            self.readers()
        }
    }

    /// Lets exactly those read that should. What has to stop does so at once, and what is not there yet is read in the
    /// background. Whatever was chosen meanwhile counts then.
    fn follow_readers(&mut self, cx: &mut Context<Self>) {
        self.run_readers(HashMap::new(), cx);
        let is_missing = |hash: &String| !self.plugins.is_on(hash) && !self.run.lost.contains(hash);
        let missing: Vec<_> = self
            .wanted_readers()
            .into_iter()
            .filter(is_missing)
            .collect();
        if missing.is_empty() {
            self.run.loading = None;
            return;
        }
        let folder = folder(&self.data_folder);
        let read = move |hash: String| {
            let plugin = read_copy(&folder, &hash);
            (hash, plugin)
        };
        let loaded = cx.background_spawn(async move { missing.into_iter().map(read).collect() });
        self.run.loading = Some(cx.spawn(async move |this, cx| {
            let loaded: Vec<_> = loaded.await;
            let _ = this.update(cx, |this, cx| {
                let mut new = HashMap::new();
                for (hash, plugin) in loaded {
                    match plugin {
                        Some(plugin) => _ = new.insert(hash, plugin),
                        None => {
                            log::write(Event::PluginLost);
                            this.run.lost.insert(hash);
                        }
                    }
                }
                this.run_readers(new, cx);
            });
        }));
    }

    fn run_readers(&mut self, new: HashMap<String, Plugin>, cx: &mut Context<Self>) {
        let is_changed = self.plugins.set(&self.wanted_readers(), new);
        // A library that is closed now looks at everything when it is open again.
        if let Some(library) = self.library().filter(|_| is_changed) {
            library.reader_changed();
        }
        // The library may find nothing new, and still another plugin reads the songs now.
        if is_changed {
            cx.emit(HostEvent::SongsChanged);
        }
        cx.notify();
    }
}

/// Turns on what was on last time, unless all were off.
pub(super) fn restore(plugins: &Plugins, data_folder: &Path, library: &Library) {
    if library.setting(ALL) == Some(OFF) {
        return;
    }
    let folder = folder(data_folder);
    for hash in library
        .setting(READERS)
        .unwrap_or_default()
        .split_whitespace()
    {
        match read_copy(&folder, hash) {
            Some(plugin) => plugins.turn_on(hash.to_owned(), plugin),
            None => log::write(Event::PluginLost),
        }
    }
}

/// Gives `None` when our copy is gone, or is not what it was.
fn read_copy(folder: &Path, hash: &str) -> Option<Plugin> {
    // It becomes a part of a path.
    let copy = is_hash(hash).then(|| copy(folder, hash))?;
    let file = Plugin::read_file(&copy).ok()?;
    (hash_of(&file) == hash).then(|| load(&file).ok()).flatten()
}

pub(crate) fn load(file: &[u8]) -> Result<Plugin, Refusal> {
    // untested: no file is known on which the box panics
    catch(Catcher::Background, || Plugin::new(file)).unwrap_or(Err(Refusal::Unsupported))
}

pub(crate) fn folder(data_folder: &Path) -> PathBuf {
    data_folder.join("plugins")
}

pub(crate) fn copy(folder: &Path, hash: &str) -> PathBuf {
    folder.join(hash).with_extension("wasm")
}
