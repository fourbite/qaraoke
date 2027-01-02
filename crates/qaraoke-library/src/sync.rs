//! The same favourites, history, names and settings of songs on several computers, through a folder that a person
//! syncs already. `docs/sync.md` says why it is made like this.
//!
//! [`look`] reads the folder, [`Library::share`] brings it together with what is here, and [`SyncFile::write`] writes
//! the own file. Only the one in the middle needs the library, and nothing waits for the other two.
//!
//! [`Library::share`]: crate::Library::share

mod file;
mod folder;
mod local;
mod shared;
#[cfg(test)]
mod tests;

use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender},
    time::Duration,
};

pub use file::SyncTrouble;
use folder::{PATIENCE, in_time};
pub use folder::{SyncFound, look};
pub(crate) use local::{Moves, Random};
pub(crate) use shared::Shared;

use folder::MOST_FILES;

use crate::{
    backup::BackupOnItsWay,
    keeper::{Job, Question, ShareJob},
    kept::{Files, Kept, Origin},
    singers::known_as,
};

/// Why nothing was shared this time. Everything on this computer is as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncFailure {
    /// The library could not keep everything until now, or cannot now.
    NotSaved,
    /// It is more than one file can hold.
    TooLarge,
    /// The folder is not there or does not answer, or nothing can be written there.
    Folder,
}

impl From<io::Error> for SyncFailure {
    fn from(_: io::Error) -> Self {
        Self::Folder
    }
}

impl From<rusqlite::Error> for SyncFailure {
    fn from(_: rusqlite::Error) -> Self {
        Self::NotSaved
    }
}

/// How much comes in from the other computers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncContents {
    pub favourites: usize,
    pub sung: usize,
    pub names: usize,
}

/// This computer among the ones that share a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Member {
    pub folder: PathBuf,
    /// The number in the name of its file.
    pub id: u32,
    /// The ones that were there when somebody chose the folder. A new one ends the sharing.
    pub notices: BTreeSet<u32>,
    /// The numbers of the files that were good before, and its own. The ones that were good first are in front, so that no
    /// file can take the room of an older one.
    pub good: Vec<u32>,
    /// What it knew after the last look. `None` before the first one.
    pub shared: Option<Shared>,
}

/// What came of it.
pub(crate) struct Together {
    pub kept: Kept,
    pub file: SyncFile,
}

impl Member {
    pub fn new(folder: PathBuf, found: &SyncFound, random: &mut Random) -> Self {
        Self {
            folder,
            id: random.id(),
            notices: found.notices.clone(),
            good: Vec::new(),
            shared: None,
        }
    }

    /// Whether somebody deleted everything in the folder since this computer has it.
    pub fn is_ended(&self, found: &SyncFound) -> bool {
        !found.notices.is_subset(&self.notices)
    }

    /// Brings what is here together with what the look found. Without one, only what is here is written down.
    pub fn come_together(
        &mut self,
        mut kept: Kept,
        files: &Files,
        found: SyncFound,
        random: &mut Random,
    ) -> Together {
        let is_first = self.shared.is_none();
        let mut shared = self.shared.take().unwrap_or_default();
        if is_first {
            let tuned = kept.song_settings.values_mut();
            tuned.for_each(|tuned| tuned.origin = Origin::FromBefore);
        }
        let SyncFound {
            computers: others,
            mut troubles,
            ..
        } = found;
        let before = self.id;
        if others.iter().any(|(_, one)| shared.is_copied(before, one)) {
            // Two computers must not write one file.
            self.id = random.id();
        }
        shared.note(&kept, files, self.id, is_first, random);
        for (_, other) in others.iter().filter(|_| is_first) {
            shared.keep_cleared(other, self.id, random);
        }
        let is_there = |id, shared: &Shared| others.iter().any(|(i, s)| *i == id && s == shared);
        let had = others.iter().any(|(id, _)| *id == before);
        for (id, other) in &others {
            if shared.take_in(other) {
                self.remember(*id);
            } else {
                troubles.push(SyncTrouble::TooLarge);
            }
        }
        shared.take_edits(&kept, files);
        self.remember(self.id);
        let file = SyncFile {
            left: (before != self.id && had).then_some(before),
            is_there: is_there(self.id, &shared),
            folder: self.folder.clone(),
            id: self.id,
            notices: self.notices.clone(),
            shared: shared.clone(),
            troubles,
        };
        let kept = shared.put_into(kept, files);
        self.shared = Some(shared);
        Together { kept, file }
    }

    /// What a look would make of this without anything from the others. It is for the last moment in which somebody knows which
    /// files only got other names: for a backup, or when the sharing ends. Nothing of it is shared.
    pub fn look_alone(mut self, kept: Kept, files: &Files) -> Kept {
        if self.shared.is_none() {
            return kept;
        }
        // Nobody sees these numbers.
        let mut random = Random::new([0; 32]);
        let together = self.come_together(kept, files, SyncFound::default(), &mut random);
        together.kept
    }

    /// Keeps as many numbers as files are read. No number goes for a newer one, also when its file is not there: it can be
    /// away for one look only, and whoever can write in the folder could take its place for good by then.
    fn remember(&mut self, id: u32) {
        if self.good.len() < MOST_FILES && !self.good.contains(&id) {
            self.good.push(id);
        }
    }
}

/// The file of this computer, before it is written.
#[derive(Debug)]
pub struct SyncFile {
    folder: PathBuf,
    id: u32,
    notices: BTreeSet<u32>,
    shared: Shared,
    /// The folder has it already.
    is_there: bool,
    /// The number that this computer had until it was copied. Everything in that file is in the new one too.
    left: Option<u32>,
    /// Why some files of other computers were left alone.
    pub troubles: Vec<SyncTrouble>,
}

impl SyncFile {
    /// Writes it, with these lines at its start for the person who opens it. When somebody deleted everything in the
    /// meantime, nothing is written, and the next look ends the sharing.
    ///
    /// It can take half a minute when the folder does not answer, so call it on a thread that nobody waits for. The file is
    /// still written when the folder answers after that.
    pub fn write(&self, about: Vec<String>) -> Result<(), SyncFailure> {
        self.write_in(PATIENCE, about)
    }

    fn write_in(&self, patience: Duration, about: Vec<String>) -> Result<(), SyncFailure> {
        let bytes = (!self.is_there).then(|| self.shared.to_bytes(about));
        let bytes = bytes.transpose().map_err(|_| SyncFailure::TooLarge)?;
        let (folder, id, left) = (self.folder.clone(), self.id, self.left);
        let notices = self.notices.clone();
        Ok(in_time(patience, move || {
            if let Some(bytes) = bytes {
                folder::write(&folder, id, &notices, &bytes)?;
            }
            left.map_or(Ok(()), |left| folder::leave(&folder, left))
        })?)
    }
}

/// The library does not share this folder any more, and its file there has to go. It remembers that until
/// [`SyncLeft::remove`] worked, also after a restart.
#[derive(Debug)]
pub struct SyncLeft {
    pub(crate) folder: PathBuf,
    pub(crate) id: u32,
    /// To the library, which may be closed by then.
    pub(crate) jobs: Sender<Job>,
}

impl SyncLeft {
    /// Deletes the file of this computer. What it told the others is in their files too. When this does not work,
    /// [`Library::take_left`](crate::Library::take_left) gives it again after the next start.
    ///
    /// It can take half a minute when the folder does not answer, so call it on a thread that nobody waits for. The file
    /// still goes when the folder answers after that.
    pub fn remove(self) -> Result<(), SyncFailure> {
        self.remove_in(PATIENCE)
    }

    fn remove_in(self, patience: Duration) -> Result<(), SyncFailure> {
        let Self { folder, id, jobs } = self;
        Ok(in_time(patience, move || {
            folder::remove(&folder, id)?;
            let removed = ShareJob::Removed(folder, id);
            // Without a library, the next start tries once more.
            let _ = jobs.send(Job::Answer(Question::Share(removed)));
            Ok(())
        })?)
    }
}

/// Deletes the files of all computers, and leaves a notice that ends the sharing on each of them. It is a text with
/// these lines and has nothing about anybody.
///
/// It can take half a minute when the folder does not answer, so call it on a thread that nobody waits for. They still go
/// when the folder answers after that.
pub fn delete_everything(folder: &Path, about: &[String]) -> Result<(), SyncFailure> {
    delete_everything_in(PATIENCE, folder, about)
}

fn delete_everything_in(
    patience: Duration,
    folder: &Path,
    about: &[String],
) -> Result<(), SyncFailure> {
    let notice = random()?.id();
    let (folder, about) = (folder.to_owned(), about.join("\n"));
    let delete = move || folder::delete_everything(&folder, notice, about.as_bytes());
    Ok(in_time(patience, delete)?)
}

pub(crate) fn random() -> Result<Random, SyncFailure> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|_| SyncFailure::NotSaved)?;
    Ok(Random::new(seed))
}

/// What came of bringing everything together.
#[derive(Debug)]
pub enum Synced {
    /// To be written now.
    Together(Box<SyncFile>),
    /// Somebody deleted everything in the folder on another computer, so this one does not share any more.
    Ended(SyncLeft),
}

/// An answer that the library is getting ready.
pub struct SyncOnItsWay(pub(crate) Receiver<Result<Synced, SyncFailure>>);

impl SyncOnItsWay {
    /// Waits for the library, so call it outside the interface thread.
    pub fn wait(self) -> Result<Synced, SyncFailure> {
        self.0.recv().map_err(|_| SyncFailure::NotSaved)?
    }
}

impl SyncFound {
    /// How much would come in when this computer begins to share. It changes nothing. Call it outside the interface
    /// thread, with the answer of [`Library::back_up`](crate::Library::back_up).
    pub fn brings(&self, here: BackupOnItsWay) -> Result<SyncContents, SyncFailure> {
        let (kept, files) = here.0.recv().map_err(|_| SyncFailure::NotSaved)?;
        let mut random = random()?;
        let mut shared = Shared::default();
        shared.note(&kept, &files, 0, true, &mut random);
        let count = |shared: &Shared| {
            let names = shared.names.values();
            let names: BTreeSet<_> = names.map(|name| known_as(&name.text)).collect();
            [shared.favourites.len(), shared.history.len(), names.len()]
        };
        let before = count(&shared);
        for (_, other) in &self.computers {
            shared.keep_cleared(other, 0, &mut random);
        }
        for (_, other) in &self.computers {
            shared.take_in(other);
        }
        let after = count(&shared);
        // A name that was deleted elsewhere cannot be here yet, so nothing gets less.
        let [favourites, sung, names] =
            std::array::from_fn(|which| after[which].saturating_sub(before[which]));
        Ok(SyncContents {
            favourites,
            sung,
            names,
        })
    }
}
