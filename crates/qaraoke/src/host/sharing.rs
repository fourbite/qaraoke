//! The folder that keeps several computers the same. A look at it begins with the app, and the own file is written once
//! more at its end. Everything that touches the folder is on a thread of its own, because a folder of a service or on
//! the network may never answer.

use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use async_channel::Receiver;
use gpui::{Context, Task};
use qaraoke_library::{
    Library, SyncContents, SyncFailure, SyncFound, SyncOnItsWay, SyncTrouble, Synced,
    delete_everything, look,
};

use super::Host;
use crate::{ending, words};

/// How long the end of the app waits for the folder. The next start writes what is not there by then.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Sharing {
    step: Step,
    /// What the look at the start found, until no song is on.
    found: Option<SyncFound>,
    trouble: Option<NotShared>,
    /// What goes on now. The next one takes its place.
    work: Option<Task<()>>,
}

#[derive(Default)]
enum Step {
    #[default]
    Idle,
    /// Somebody chose a folder, and it is read.
    Reading,
    /// This would come in. The next yes begins to share the folder.
    Asking {
        folder: PathBuf,
        found: SyncFound,
        contents: SyncContents,
    },
    Beginning,
    Stopping,
    Deleting,
    Deleted,
}

/// What the row in the settings is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharingNow<'a> {
    /// Nobody chose a folder.
    Off,
    Reading,
    Asking(SyncContents),
    Beginning,
    On(&'a Path),
    Stopping,
    Deleting(&'a Path),
    /// Everything in the folder is gone.
    Deleted,
}

/// Why something is not shared, or not all of it. Nothing is lost here in any case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotShared {
    /// A file of another computer was left alone.
    File(SyncTrouble),
    /// The folder is not there, or takes no file.
    NoFolder,
    /// The library has changes that are not on the disk.
    NotSaved,
    /// It is more than one file can hold.
    TooLarge,
    /// Somebody sings.
    Singing,
    /// Somebody deleted everything on another computer.
    Ended,
    /// Some files could not be deleted.
    NotDeleted,
}

#[cfg(test)]
impl NotShared {
    pub const ALL: [Self; 10] = [
        Self::File(SyncTrouble::Broken),
        Self::File(SyncTrouble::Newer),
        Self::File(SyncTrouble::TooLarge),
        Self::File(SyncTrouble::Away),
        Self::NoFolder,
        Self::NotSaved,
        Self::TooLarge,
        Self::Singing,
        Self::Ended,
        Self::NotDeleted,
    ];
}

impl From<SyncFailure> for NotShared {
    fn from(failure: SyncFailure) -> Self {
        match failure {
            SyncFailure::NotSaved => Self::NotSaved,
            SyncFailure::TooLarge => Self::TooLarge,
            SyncFailure::Folder(_) => Self::NoFolder,
        }
    }
}

/// The trouble that a person can do most about.
fn first_of(troubles: &[SyncTrouble]) -> Option<NotShared> {
    use SyncTrouble::{Away, Broken, Newer, TooLarge};
    let order = [Newer, Away, Broken, TooLarge];
    let first = order.into_iter().find(|one| troubles.contains(one));
    first.map(NotShared::File)
}

/// Writes the file of this computer. When somebody deleted everything on another one, it deletes that file.
fn finish(together: SyncOnItsWay) -> Result<(), NotShared> {
    match together.wait()? {
        Synced::Together(file) => Ok(file.write(words::about_shared())?),
        Synced::Ended(left) => {
            // One that stays has nothing that the folder was not told before, and the next yes to it takes it along.
            let _ = left.remove();
            Err(NotShared::Ended)
        }
    }
}

/// A thread that nobody has to wait for.
fn on_a_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, done) = async_channel::bounded(1);
    thread::spawn(move || send.try_send(work()));
    done
}

impl Host {
    pub fn sharing(&self) -> SharingNow<'_> {
        let folder = self.library().and_then(Library::shared_folder);
        match &self.sharing.step {
            Step::Idle => folder.map_or(SharingNow::Off, SharingNow::On),
            Step::Reading => SharingNow::Reading,
            Step::Asking { contents, .. } => SharingNow::Asking(*contents),
            Step::Beginning => SharingNow::Beginning,
            Step::Stopping => SharingNow::Stopping,
            Step::Deleting => folder.map_or(SharingNow::Deleted, SharingNow::Deleting),
            Step::Deleted => SharingNow::Deleted,
        }
    }

    pub fn not_shared(&self) -> Option<NotShared> {
        self.sharing.trouble
    }

    /// The question has no for an answer, and what the last key did has been seen.
    pub fn go_on_sharing(&mut self) {
        if matches!(self.sharing.step, Step::Asking { .. } | Step::Deleted) {
            self.sharing.step = Step::Idle;
        }
        if self.sharing.trouble == Some(NotShared::Singing) {
            self.sharing.trouble = None;
        }
    }

    /// Goes on when the work is done, unless other work began meanwhile.
    fn work<T: 'static>(
        &mut self,
        step: Step,
        done: Receiver<T>,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.sharing.step = step;
        self.sharing.work = Some(cx.spawn(async move |this, cx| {
            // untested: a thread always answers, unless it panics
            let Ok(done) = done.recv().await else { return };
            let _ = this.update(cx, |this, cx| {
                then(this, done, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn done(&mut self, result: Result<(), NotShared>) {
        self.sharing.step = Step::Idle;
        self.sharing.trouble = result.err();
    }

    /// Looks into a folder that somebody chose, and says how much would come in.
    pub fn read_shared(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let Some(here) = self.back_up() else {
            return;
        };
        let place = folder.clone();
        let read = on_a_thread(move || {
            let found = look(&place).map_err(SyncFailure::from)?;
            let contents = found.brings(here)?;
            Ok((found, contents))
        });
        self.sharing.trouble = None;
        let ask = |this: &mut Self,
                   read: Result<(SyncFound, SyncContents), SyncFailure>,
                   _: &mut Context<Self>| match read {
            Ok((found, contents)) => {
                this.sharing.trouble = first_of(&found.troubles);
                this.sharing.step = Step::Asking {
                    folder,
                    found,
                    contents,
                };
            }
            Err(failure) => this.done(Err(failure.into())),
        };
        self.work(Step::Reading, read, ask, cx);
    }

    /// The answer to the question is yes.
    pub fn begin_to_share(&mut self, cx: &mut Context<Self>) {
        if !self.is_silent() {
            self.sharing.trouble = Some(NotShared::Singing);
            return cx.notify();
        }
        let step = std::mem::take(&mut self.sharing.step);
        if let Step::Asking { folder, found, .. } = step
            && let Some(library) = self.library()
        {
            let trouble = first_of(&found.troubles);
            let together = library.begin_to_share(&folder, found);
            self.finish(Step::Beginning, together, trouble, cx);
        }
    }

    fn finish(
        &mut self,
        step: Step,
        together: SyncOnItsWay,
        trouble: Option<NotShared>,
        cx: &mut Context<Self>,
    ) {
        let done = on_a_thread(move || finish(together));
        let then = move |this: &mut Self, done: Result<(), NotShared>, _: &mut Context<Self>| {
            this.done(done.and(trouble.map_or(Ok(()), Err)));
        };
        self.work(step, done, then, cx);
    }

    /// Reads the folder when the app starts. Nobody waits for it.
    pub(super) fn look_at_shared(&mut self, cx: &mut Context<Self>) {
        let folder = self.library().and_then(Library::shared_folder);
        let Some(folder) = folder.map(Path::to_owned) else {
            return;
        };
        let read = on_a_thread(move || look(&folder));
        let take = |this: &mut Self, found: std::io::Result<SyncFound>, cx: &mut Context<Self>| {
            match found {
                Ok(found) => {
                    this.sharing.found = Some(found);
                    this.share_when_silent(cx);
                }
                Err(_) => this.sharing.trouble = Some(NotShared::NoFolder),
            }
        };
        self.work(Step::Idle, read, take, cx);
    }

    /// Takes in what the look found, once no song is on. A song never waits for it.
    pub(super) fn share_when_silent(&mut self, cx: &mut Context<Self>) {
        if !self.is_silent() || !matches!(self.sharing.step, Step::Idle) || !self.has_library() {
            return;
        }
        if let Some(found) = self.sharing.found.take()
            && let Some(library) = self.library()
        {
            let trouble = first_of(&found.troubles);
            let together = library.share(found);
            self.finish(Step::Idle, together, trouble, cx);
        }
    }

    /// Ends the sharing and deletes the file of this computer.
    pub fn stop_sharing(&mut self, cx: &mut Context<Self>) {
        let Some(library) = self.library() else {
            return;
        };
        let left = library.stop_sharing();
        let working = ending::begin(cx);
        let stopped = on_a_thread(move || {
            let _working = working;
            let left = left.recv().map_err(|_| NotShared::NotSaved)?;
            left.remove().map_err(|_| NotShared::NotDeleted)
        });
        self.sharing.found = None;
        let then = |this: &mut Self, result: Result<(), NotShared>, _: &mut Context<Self>| {
            this.done(result)
        };
        self.work(Step::Stopping, stopped, then, cx);
    }

    /// Deletes the files of all computers in the folder, and ends the sharing here. The others end it when they see that.
    pub fn delete_shared(&mut self, cx: &mut Context<Self>) {
        let Some(library) = self.library() else {
            return;
        };
        let Some(folder) = library.shared_folder().map(Path::to_owned) else {
            return;
        };
        let working = ending::begin(cx);
        let deleted = on_a_thread(move || {
            let _working = working;
            delete_everything(&folder, &words::about_deleted())
        });
        self.sharing.found = None;
        // When some are still there, the folder stays, for another try.
        let then = |this: &mut Self, deleted: Result<(), SyncFailure>, cx: &mut Context<Self>| {
            if deleted.is_ok() {
                this.stop_sharing_deleted(cx);
            } else {
                this.done(Err(NotShared::NotDeleted));
            }
        };
        self.work(Step::Deleting, deleted, then, cx);
    }

    fn stop_sharing_deleted(&mut self, cx: &mut Context<Self>) {
        let Some(library) = self.library() else {
            return;
        };
        let left = library.stop_sharing();
        let stopped = on_a_thread(move || left.recv().is_ok());
        let then = |this: &mut Self, is_stopped: bool, _: &mut Context<Self>| {
            this.done(is_stopped.then_some(()).ok_or(NotShared::NotSaved));
            if is_stopped {
                this.sharing.step = Step::Deleted;
            }
        };
        self.work(Step::Deleting, stopped, then, cx);
    }

    /// Closes the library, and writes the own file with everything of today. A folder that does not answer holds up the
    /// end only for a moment.
    pub(super) fn close_library(&mut self) {
        let found = self.sharing.found.take().unwrap_or_default();
        let library = self.library();
        let library = library.filter(|library| library.shared_folder().is_some());
        let together = library.map(|library| library.share(found));
        self.library = None;
        if let Some(together) = together {
            let (send, done) = mpsc::channel();
            thread::spawn(move || send.send(finish(together)));
            let _ = done.recv_timeout(PATIENCE);
        }
    }
}
