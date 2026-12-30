//! Which plugins read songs, now and at the next start.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use gpui::{AppContext, Context, Task};
use qaraoke_library::Library;
use qaraoke_plugins::{Plugin, Refusal};
use qaraoke_song::{Catcher, catch};
use sha2::{Digest, Sha256};

use super::Host;
use crate::{
    log::{self, Event},
    reader::Plugins,
};

/// The setting with the SHA-256 of each plugin that is on, with a space between them and the one that was turned on last at
/// the end. One whose copy is lost stays in it, so that its songs are back when the copy is.
const READERS: &str = "readers";

/// More than a plugin can have. Whoever takes it says that it is too large.
const MAX_COPY: u64 = 17 * 1024 * 1024;

/// Why a plugin is not turned on. Everything stays as it was.
#[derive(Debug, PartialEq, Eq)]
pub enum NotOn {
    Refused(Refusal),
    /// The app could not keep a copy of it.
    NotSaved(io::ErrorKind),
}

impl Host {
    /// Lets this plugin, the content of a `.wasm` file, read the files with its endings, now and after the next start. The
    /// result is its SHA-256. For another version of one that is on, turn that one off after this.
    ///
    /// It is translated in the background, which can take 175 MB for a moment.
    pub fn turn_on_plugin(
        &mut self,
        file: Vec<u8>,
        cx: &mut Context<Self>,
    ) -> Task<Result<String, NotOn>> {
        let folder = folder(&self.data_folder);
        let added = cx.background_spawn(async move {
            let plugin = load(&file).map_err(NotOn::Refused)?;
            let hash = hash_of(&file);
            keep(&file, &folder, &hash).map_err(|error| NotOn::NotSaved(error.kind()))?;
            Ok((hash, plugin))
        });
        cx.spawn(async move |this, cx| {
            let (hash, plugin) = added.await?;
            let _ = this.update(cx, |this, cx| {
                this.plugins.turn_on(hash.clone(), plugin);
                this.plugins_changed(&hash, true, cx);
            });
            Ok(hash)
        })
    }

    /// The songs of this plugin are out of reach from now on, unless another one reads them. Our copy stays.
    pub fn turn_off_plugin(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.plugins.turn_off(hash);
        self.plugins_changed(hash, false, cx);
    }

    fn plugins_changed(&mut self, hash: &str, is_on: bool, cx: &mut Context<Self>) {
        let on = self.setting(READERS).unwrap_or_default();
        let others = on.split_whitespace().filter(|one| *one != hash);
        let on: Vec<_> = others.chain(is_on.then_some(hash)).collect();
        let on = on.join(" ");
        self.set_setting(READERS, &on);
        // A library that is closed now looks at everything when it is open again.
        if let Some(library) = self.library() {
            library.reader_changed();
        }
        cx.notify();
    }
}

/// Turns on what was on last time.
pub(super) fn restore(plugins: &Plugins, data_folder: &Path, library: &Library) {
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
    let is_hash = hash.bytes().all(|letter| letter.is_ascii_hexdigit());
    let mut file = Vec::new();
    let copy = File::open(copy(folder, hash)).ok().filter(|_| is_hash)?;
    copy.take(MAX_COPY).read_to_end(&mut file).ok()?;
    (hash_of(&file) == hash).then(|| load(&file).ok()).flatten()
}

fn load(file: &[u8]) -> Result<Plugin, Refusal> {
    // untested: no file is known on which the box panics
    catch(Catcher::Background, || Plugin::new(file)).unwrap_or(Err(Refusal::Unsupported))
}

fn hash_of(file: &[u8]) -> String {
    let hash = Sha256::digest(file);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn folder(data_folder: &Path) -> PathBuf {
    data_folder.join("plugins")
}

fn copy(folder: &Path, hash: &str) -> PathBuf {
    folder.join(hash).with_extension("wasm")
}

/// It gets its name last, so that one with a name is whole. The same file again changes nothing.
fn keep(file: &[u8], folder: &Path, hash: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let unfinished = folder.join(hash).with_extension("new");
    fs::write(&unfinished, file)?;
    fs::rename(unfinished, copy(folder, hash))
}
