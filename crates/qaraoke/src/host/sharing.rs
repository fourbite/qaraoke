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
    Library, SyncContents, SyncFailure, SyncFound, SyncLeft, SyncOnItsWay, SyncTrouble, Synced,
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
    /// A file of this computer is still in a folder that it does not share any more.
    is_left: bool,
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
    Failed(SyncFailure),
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
        Self::Failed(SyncFailure::Folder),
        Self::Failed(SyncFailure::NotSaved),
        Self::Failed(SyncFailure::TooLarge),
        Self::Singing,
        Self::Ended,
        Self::NotDeleted,
    ];
}

impl From<SyncFailure> for NotShared {
    fn from(failure: SyncFailure) -> Self {
        Self::Failed(failure)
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
        Synced::Together(file) => {
            file.write(words::about_shared())?;
            first_of(&file.troubles).map_or(Ok(()), Err)
        }
        Synced::Ended(left) => {
            remove(left)?;
            Err(NotShared::Ended)
        }
    }
}

/// Deletes the file of this computer. One that stays has names in it, so the next start tries again.
fn remove(left: SyncLeft) -> Result<(), NotShared> {
    left.remove().map_err(|_| NotShared::NotDeleted)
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
            Step::Deleting => folder.map_or(SharingNow::Stopping, SharingNow::Deleting),
            Step::Deleted => SharingNow::Deleted,
        }
    }

    pub fn not_shared(&self) -> Option<NotShared> {
        let left = self.sharing.is_left.then_some(NotShared::NotDeleted);
        self.sharing.trouble.or(left)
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

    /// The same after the file of this computer should have gone. One that stays is told until somebody lets it be.
    fn left(&mut self, result: Result<(), NotShared>) {
        let stays = result == Err(NotShared::NotDeleted);
        self.sharing.is_left |= stays;
        self.done(if stays { Ok(()) } else { result });
    }

    /// Whether a file of this computer may still be in a folder that it does not share any more.
    pub fn has_left(&self) -> bool {
        self.sharing.is_left
    }

    /// Tries no more to delete what is left, and says nothing about it any more.
    pub fn forget_left(&mut self, cx: &mut Context<Self>) {
        let library = self.library_mut().into_iter();
        library.for_each(Library::forget_left);
        self.sharing.is_left = false;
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
            let found = look(&place, &[]).map_err(SyncFailure::from)?;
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
            let together = library.begin_to_share(&folder, found);
            self.finish(Step::Beginning, together, cx);
        }
    }

    fn finish(&mut self, step: Step, together: SyncOnItsWay, cx: &mut Context<Self>) {
        let done = on_a_thread(move || finish(together));
        let then = |this: &mut Self, done: Result<(), NotShared>, _: &mut Context<Self>| {
            this.left(done);
        };
        self.work(step, done, then, cx);
    }

    /// Reads the folder when the app starts. Nobody waits for it.
    pub(crate) fn look_at_shared(&mut self, cx: &mut Context<Self>) {
        let Some(library) = self.library() else {
            return;
        };
        let Some(folder) = library.shared_folder().map(Path::to_owned) else {
            return;
        };
        let good = library.good_files().to_vec();
        let read = on_a_thread(move || look(&folder, &good));
        let take = |this: &mut Self, found: std::io::Result<SyncFound>, cx: &mut Context<Self>| {
            match found {
                Ok(found) => {
                    this.sharing.found = Some(found);
                    this.share_when_silent(cx);
                }
                Err(_) => this.sharing.trouble = Some(SyncFailure::Folder.into()),
            }
        };
        self.work(Step::Idle, read, take, cx);
    }

    /// Deletes what was still in a folder when its sharing ended. Nobody waits for it, and the look goes on beside it.
    pub(super) fn delete_left(&mut self, cx: &mut Context<Self>) {
        let left = self.library_mut().map(Library::take_left);
        for left in left.unwrap_or_default() {
            let removed = on_a_thread(move || remove(left));
            cx.spawn(async move |this, cx| {
                if let Ok(Err(_)) = removed.recv().await {
                    let _ = this.update(cx, |this, cx| {
                        this.sharing.is_left = true;
                        cx.notify();
                    });
                }
            })
            .detach();
        }
    }

    /// Whether the look found something that has to wait.
    #[cfg(test)]
    pub fn has_found(&self) -> bool {
        self.sharing.found.is_some()
    }

    /// Takes in what the look found, once no song is on. A song never waits for it.
    pub(super) fn share_when_silent(&mut self, cx: &mut Context<Self>) {
        if self.is_silent()
            && self.has_library()
            && let Some(found) = self.sharing.found.take()
            && let Some(library) = self.library()
        {
            let together = library.share(found);
            self.finish(Step::Idle, together, cx);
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
            let left = left.recv().map_err(|_| SyncFailure::NotSaved)?;
            remove(left)
        });
        self.sharing.found = None;
        let then = |this: &mut Self, result: Result<(), NotShared>, _: &mut Context<Self>| {
            this.left(result)
        };
        self.work(Step::Stopping, stopped, then, cx);
    }

    /// Deletes the files of all computers in the folder, and ends the sharing here. The others end it when they see that.
    pub fn delete_shared(&mut self, cx: &mut Context<Self>) {
        let folder = self.library().and_then(Library::shared_folder);
        let Some(folder) = folder.map(Path::to_owned) else {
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
        let left = self.library().map(Library::stop_sharing);
        let stopped = on_a_thread(move || {
            let left = left.and_then(|left| left.recv().ok());
            // The file is gone, and the library has to know that.
            left.map(remove).is_some()
        });
        let then = |this: &mut Self, is_stopped: bool, _: &mut Context<Self>| {
            let stopped = is_stopped.then_some(Step::Deleted);
            this.done(
                stopped
                    .as_ref()
                    .map(|_| ())
                    .ok_or(SyncFailure::NotSaved.into()),
            );
            this.sharing.step = stopped.unwrap_or_default();
        };
        self.work(Step::Deleting, stopped, then, cx);
    }

    /// Closes the library, and writes the own file with everything of today. What somebody did here is saved first, however
    /// long that takes. The rest holds up the end only for a moment, and the next start does what is not done by then. So
    /// what a look found and could not go in yet waits for that too.
    pub(super) fn close_library(&mut self) {
        self.sharing.found = None;
        let library = self.library.take().and_then(Result::ok);
        let library = library.filter(|library| library.shared_folder().is_some());
        if let Some(library) = library {
            library.flush();
            let together = library.share(SyncFound::default());
            let (send, done) = mpsc::channel();
            thread::spawn(move || {
                drop(library);
                send.send(finish(together))
            });
            let _ = done.recv_timeout(PATIENCE);
        }
    }
}
