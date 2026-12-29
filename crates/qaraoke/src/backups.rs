//! Saves everything to one file, and brings it back.

use std::path::PathBuf;

use gpui::{
    App, AppContext, AsyncApp, Context, Entity, PathPromptOptions, Subscription, WeakEntity,
};
use qaraoke_library::{Backup, BackupContents, BackupError};

use crate::{
    ending,
    host::{Host, HostEvent, goes_along},
    saving,
    words::{self, Text},
};

/// Where it is between the first key and the end.
#[derive(Default)]
enum Step {
    #[default]
    Idle,
    Saving,
    Saved(BackupContents),
    Reading,
    /// This is in the file. The next Enter brings it back.
    Asking(Box<Backup>),
    Merging,
    Done,
    Failed(Failure),
}

/// Why nothing was saved, or nothing came back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Somebody sings.
    Singing,
    /// The file cannot be written.
    NotWritten,
    /// The library has changes that are not on the disk.
    NotSaved,
    TooLarge,
    Broken,
    Newer,
    /// The file cannot be read.
    Unreadable,
    /// Reading was fine, and then the disk or the library was not.
    NotBroughtBack,
}

#[cfg(test)]
impl Failure {
    pub const ALL: [Self; 8] = [
        Self::Singing,
        Self::NotWritten,
        Self::NotSaved,
        Self::TooLarge,
        Self::Broken,
        Self::Newer,
        Self::Unreadable,
        Self::NotBroughtBack,
    ];
}

pub struct Backups {
    host: Entity<Host>,
    step: Step,
    _host: Subscription,
}

impl Backups {
    pub fn new(host: Entity<Host>, cx: &mut Context<Self>) -> Self {
        Self {
            _host: cx.subscribe(&host, |this, _, event, cx| {
                if let HostEvent::BroughtBack(result) = event {
                    let failure = result.as_ref().err();
                    let failure =
                        failure.map(|error| on_the_way_in(error, Failure::NotBroughtBack));
                    this.step = failure.map_or(Step::Done, Step::Failed);
                    cx.notify();
                }
            }),
            host,
            step: Step::default(),
        }
    }

    /// Does something that takes a while. The page may be closed before it is done.
    fn start(
        &mut self,
        busy: Step,
        work: impl AsyncFnOnce(&mut AsyncApp) -> Step + 'static,
        cx: &mut Context<Self>,
    ) {
        self.step = busy;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let step = work(cx).await;
            let _ = this.update(cx, |this, cx| {
                this.step = step;
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether a key does something now.
    fn is_ready(&self, cx: &App) -> bool {
        !self.is_busy() && self.host.read(cx).has_library()
    }

    fn is_busy(&self) -> bool {
        matches!(self.step, Step::Saving | Step::Reading | Step::Merging)
    }

    /// What it said has been seen, and a question has no for an answer.
    pub fn go_on(&mut self) {
        if !self.is_busy() {
            self.step = Step::Idle;
        }
    }

    /// Asks where the file goes, and puts it there. That goes on when the page is closed.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        if !self.is_ready(cx) {
            return;
        }
        let name = format!("Qaraoke {}.json", self.host.read(cx).today());
        let asked = cx.prompt_for_new_path(&saving::home_folder("Documents"), Some(&name));
        let host = self.host.downgrade();
        let work = async move |cx: &mut AsyncApp| match asked.await {
            Ok(Ok(Some(file))) => {
                let saved = write(host, file, cx).await;
                saved.map_or_else(|error| Step::Failed(on_the_way_out(&error)), Step::Saved)
            }
            // untested: there was no way to ask, which the platform of the tests always has
            Ok(Err(_)) => Step::Failed(Failure::NotWritten),
            Ok(Ok(None)) | Err(_) => Step::Idle,
        };
        self.start(Step::Saving, work, cx);
    }

    /// Asks for a file and reads it, or brings back the one that it asks about.
    pub fn bring_back(&mut self, cx: &mut Context<Self>) {
        if !self.is_ready(cx) {
            return;
        }
        let is_silent = self.host.read(cx).is_silent();
        match std::mem::take(&mut self.step) {
            _ if !is_silent => {
                self.step = Step::Failed(Failure::Singing);
                cx.notify();
            }
            Step::Asking(backup) => self.put_in(*backup, cx),
            _ => self.ask_for_file(cx),
        }
    }

    fn put_in(&mut self, backup: Backup, cx: &mut Context<Self>) {
        let saved = self.host.read(cx).back_up();
        let host = self.host.downgrade();
        let work = async move |cx: &mut AsyncApp| {
            // The library closes for this. What it could not save would be gone then.
            let saved = cx.background_spawn(async move { Some(saved?.wait(|_| false).is_ok()) });
            if saved.await != Some(true) {
                // untested: only a full or broken disk, which the tests of the library have
                return Step::Failed(Failure::NotSaved);
            }
            let begins = host.update(cx, |host, cx| host.bring_back(backup, cx));
            if begins.unwrap_or(true) {
                // The host says when it is done.
                Step::Merging
            } else {
                // untested: a song has to start in the moment since the key was pressed
                Step::Failed(Failure::Singing)
            }
        };
        self.start(Step::Merging, work, cx);
    }

    fn ask_for_file(&mut self, cx: &mut Context<Self>) {
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(words::CHOOSE_FILE.get(cx).into()),
        });
        let work = async move |cx: &mut AsyncApp| {
            let file = files.await.ok().and_then(Result::ok).flatten();
            let Some(file) = file.and_then(|files| files.into_iter().next()) else {
                return Step::Idle;
            };
            let read = cx.background_spawn(async move { Backup::open(&file, goes_along) });
            read.await.map_or_else(
                |error| Step::Failed(on_the_way_in(&error, Failure::Unreadable)),
                |backup| Step::Asking(Box::new(backup)),
            )
        };
        self.start(Step::Reading, work, cx);
    }

    /// What the row for saving says, and whether it is done.
    pub fn save_text(&self) -> (Text<String>, Text) {
        let text = match &self.step {
            Step::Saved(contents) => return (words::in_backup(contents), words::SAVED),
            Step::Saving => words::SAVING,
            _ => words::SAVE_BACKUP,
        };
        (text.into(), words::NO_STATUS)
    }

    /// What the row for bringing back says, and what the next Enter does when that is an answer.
    pub fn bring_back_text(&self) -> (Text<String>, Text) {
        let text = match &self.step {
            Step::Asking(backup) => {
                return (words::backup_question(&backup.contents()), words::PUT_IN);
            }
            Step::Reading => words::OPENING,
            Step::Merging => words::PUTTING_IN,
            Step::Done => words::BROUGHT_BACK,
            _ => words::BRING_BACK,
        };
        (text.into(), words::NO_STATUS)
    }

    /// More about the file that was saved or that it asks about.
    pub fn hint(&self) -> Option<Text<String>> {
        match &self.step {
            Step::Saved(contents) => words::made_in_backup(contents),
            Step::Asking(backup) => words::made_in_backup(&backup.contents()),
            _ => None,
        }
    }

    /// A sentence when something did not work, or not for every song.
    pub fn trouble(&self) -> Option<Text<String>> {
        match &self.step {
            Step::Failed(failure) => Some(words::no_backup(*failure).into()),
            Step::Saved(contents) => words::left_out(contents),
            _ => None,
        }
    }
}

/// Everything as it is now, and not when the place was asked for: somebody may have sung or deleted a name since.
async fn write(
    host: WeakEntity<Host>,
    file: PathBuf,
    cx: &mut AsyncApp,
) -> Result<BackupContents, BackupError> {
    let backup = host.read_with(cx, |host, _| host.back_up()).ok().flatten();
    let working = cx.update(|cx| ending::begin(cx));
    let written = cx.background_spawn(async move {
        let _working = working;
        let backup = backup.ok_or(BackupError::NotSaved)?.wait(goes_along)?;
        let bytes = backup.to_bytes(words::about_backup())?;
        saving::write(&saving::with_ending(file, "json"), &bytes)?;
        Ok(backup.contents())
    });
    written.await
}

fn on_the_way_out(error: &BackupError) -> Failure {
    match error {
        BackupError::NotSaved => Failure::NotSaved,
        BackupError::TooLarge => Failure::TooLarge,
        _ => Failure::NotWritten,
    }
}

/// `otherwise` is for a file or a library that cannot be used just now.
fn on_the_way_in(error: &BackupError, otherwise: Failure) -> Failure {
    match error {
        BackupError::Newer => Failure::Newer,
        BackupError::TooLarge => Failure::TooLarge,
        // It is no backup, or a song in it is no song.
        BackupError::Broken => Failure::Broken,
        _ => otherwise,
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use qaraoke_library::OpenError;

    use super::*;

    #[test]
    fn each_error_has_the_sentence_that_helps() {
        let library = || BackupError::Library(OpenError::InUse);
        let io = || BackupError::Io(io::ErrorKind::StorageFull.into());
        let out = [
            (BackupError::NotSaved, Failure::NotSaved),
            (BackupError::TooLarge, Failure::TooLarge),
            (io(), Failure::NotWritten),
        ];
        for (error, failure) in out {
            assert_eq!(on_the_way_out(&error), failure);
        }
        let back = [
            (BackupError::Broken, Failure::Broken),
            (BackupError::TooLarge, Failure::TooLarge),
            (io(), Failure::NotBroughtBack),
            (library(), Failure::NotBroughtBack),
        ];
        for (error, failure) in back {
            assert_eq!(on_the_way_in(&error, Failure::NotBroughtBack), failure);
        }
    }
}
