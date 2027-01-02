//! The storage thread. It saves every change, starts the scans, and tells the interface what is new.

use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, TryRecvError},
    },
    time::Instant,
};

use crate::{
    digest::Digest,
    folder,
    kept::{Files, Kept, Tuned},
    scan::{Between, Finding, Known, Target, Task},
    singers::known_as,
    song::{News, ScanProgress},
    store::{Change, Content, InFiles, Meets, Saved, Scanned, Store},
    sync::{self, Member, Random, SyncFailure, SyncFile, SyncFound, SyncLeft, Synced, Together},
    taste::TasteChange,
    watch::{Looked, Watches},
};

/// What the storage thread is asked to do. It is done in this order, but what a scan found waits until
/// nothing else does.
pub(crate) enum Job {
    /// Whether the folder is in the library from now on.
    Folder(PathBuf, bool),
    /// Looks for changes in every folder, with or without a word.
    Scan(fn(PathBuf) -> Target),
    Watch(WatchJob),
    /// Reads one song again.
    Read(PathBuf),
    Save(Change),
    Found(Finding),
    Answer(Question),
    Close,
}

/// Asked for after every change by the user before it is saved.
pub(crate) enum Question {
    /// Only whether it is so far.
    IsDone(#[expect(dead_code, reason = "dropping it is the answer")] Sender<()>),
    /// Everything for a backup. The answer is dropped when that cannot be read or was not saved.
    Kept(Sender<(Kept, Files)>),
    Share(ShareJob),
}

/// About the folder that is shared with other computers.
pub(crate) enum ShareJob {
    /// Brings together what is here and what a look found. With a folder, this is the first time.
    Together {
        begin: Option<PathBuf>,
        found: SyncFound,
        answer: Sender<Result<Synced, SyncFailure>>,
        /// For what is left in the folder when this ends the sharing.
        jobs: Sender<Job>,
    },
    /// From now on there is no folder.
    Stop {
        answer: Sender<SyncLeft>,
        jobs: Sender<Job>,
    },
    /// The file that a computer with this number left in this folder is gone.
    Removed(PathBuf, u32),
    /// Nobody tries any more to delete the files that are left in folders.
    ForgetLeft,
    /// Tells once more what is here now.
    TellAgain,
    /// The interface has everything that came in.
    Taken,
}

pub(crate) enum WatchJob {
    /// Looks whether a folder needs a scan. One that rests is left out, unless this ends its rest.
    Look {
        now: Instant,
        ends_rest: bool,
    },
    Looked(Looked),
    /// Answers when no look and no scan goes on.
    Wait(Sender<()>),
}

/// What changed for the interface.
pub(crate) enum Update {
    /// Every folder of the library, and the ones that cannot be listed now.
    Folders {
        all: Vec<PathBuf>,
        away: HashSet<PathBuf>,
    },
    Scanned(Scanned),
    /// What was kept for a song that was not here belongs to this path now.
    Found {
        digest: Digest,
        path: PathBuf,
        /// How many of its entries in the history were there twice.
        twice: u32,
        /// When the settings that were kept took the place of the ones at this path: how many changes by the user are in
        /// that.
        settings: Option<u64>,
    },
    Available(PathBuf, bool),
    Gone(Vec<PathBuf>),
    Share(ShareUpdate),
    /// `None` when no scan runs.
    Progress(Option<ScanProgress>),
    /// Whether everything that the user did is on disk now. Told when that changes.
    Saved(bool),
    News(News),
}

pub(crate) enum ShareUpdate {
    /// Something came in from another computer.
    CameIn(Box<CameIn>),
    /// The folder that is shared from now on.
    Folder(Option<PathBuf>),
}

/// What is here after something came in.
pub(crate) struct CameIn {
    /// Only [`Store::chosen`].
    pub chosen: Saved,
    /// How many changes by the user are in it. When there were more, they are still on their way.
    pub changes: u64,
    /// The names that were deleted elsewhere.
    pub forgotten: Vec<String>,
}

pub(crate) struct Keeper {
    store: Store,
    folders: Vec<PathBuf>,
    folders_away: HashSet<PathBuf>,
    tasks: Sender<Task>,
    updates: Sender<Update>,
    notify: Box<dyn Fn() + Send>,
    scans: Scans,
    watches: Watches,
    /// The songs that something is kept for and that are not here yet.
    waiting: HashSet<Digest>,
    /// Who waits until no look and no scan goes on.
    listeners: Vec<Sender<()>>,
    /// What the user did and the disk refused, in its order. It goes first whenever something is saved. What a
    /// scan found is not here, because the next scan finds it again.
    ///
    /// One that is refused for good would hold back all others until the app starts again. None is known.
    unsaved: Vec<Change>,
    /// What the interface knows about `unsaved`: whether it is empty.
    is_all_saved: bool,
    /// The user heard that something could not be saved, and since then nothing was.
    is_broken: bool,
    /// How many changes by the user came so far.
    changes: u64,
    /// The entries of the history that came in and that the interface does not have yet.
    unseen: BTreeSet<i64>,
    /// The interface asked what is here now, and waits until everything is saved.
    must_tell: bool,
}

/// One scan at a time, so that each starts from what the last one found.
#[derive(Default)]
struct Scans {
    running: Option<(Target, Arc<AtomicBool>)>,
    waiting: VecDeque<Target>,
    /// The single songs for the scan that runs. Only this thread adds to them.
    between: Between,
    /// The folders that no scan went through since the library opened. The last one before may have been cut short.
    unread: HashSet<PathBuf>,
    /// Over all folders, from the first scan until none waits.
    progress: Option<ScanProgress>,
}

impl Scans {
    /// Whether some files of the folders may be known as they were before. A single song says nothing about the others.
    fn is_partial(&self) -> bool {
        let running = self.running.iter().map(|(target, _)| target);
        let mut targets = running.chain(&self.waiting);
        !self.unread.is_empty() || targets.any(|target| target.folder().is_some())
    }

    fn end(&mut self) {
        if let Some((target, _)) = self.running.take()
            && let Some(folder) = target.folder()
        {
            self.unread.remove(folder);
        }
    }
}

impl Keeper {
    pub fn new(
        store: Store,
        folders: Vec<PathBuf>,
        waiting: HashSet<Digest>,
        tasks: Sender<Task>,
        updates: Sender<Update>,
        watches: Watches,
        notify: impl Fn() + Send + 'static,
    ) -> Self {
        let scans = Scans {
            unread: folders.iter().cloned().collect(),
            ..Scans::default()
        };
        Self {
            store,
            folders,
            folders_away: HashSet::new(),
            tasks,
            updates,
            notify: Box::new(notify),
            scans,
            watches,
            waiting,
            listeners: Vec::new(),
            unsaved: Vec::new(),
            is_all_saved: true,
            is_broken: false,
            changes: 0,
            unseen: BTreeSet::new(),
            must_tell: false,
        }
    }

    pub fn run(mut self, jobs: Receiver<Job>) {
        let mut found = VecDeque::new();
        while let Some(job) = next_job(&jobs, &mut found) {
            self.handle(job);
            self.answer_waiting();
        }
        self.stop_scan();
        self.save_again();
    }

    fn handle(&mut self, job: Job) {
        match job {
            Job::Folder(folder, is_in) => self.put_folder(folder, is_in),
            Job::Scan(target) => self.request_all(target),
            Job::Watch(job) => self.watch(job),
            Job::Read(path) => self.request(Target::Song(path)),
            Job::Save(change) => self.save_change(change),
            Job::Answer(question) => self.answer(question),
            Job::Found(finding) => self.take(finding),
            Job::Close => {} // untested: the loop ends before it gets here
        }
    }

    fn answer(&mut self, question: Question) {
        match question {
            Question::Kept(answer) => self.back_up(&answer),
            Question::Share(job) => self.share(job),
            // Whoever waits hears that the question is dropped.
            Question::IsDone(_) => {}
        }
    }

    fn watch(&mut self, job: WatchJob) {
        match job {
            WatchJob::Look { now, ends_rest } => {
                self.save_again();
                self.watches.look(&self.folders, now, ends_rest);
            }
            WatchJob::Looked(looked) => {
                if let Some(looked) = self.watches.take(looked) {
                    self.take_looked(looked);
                }
            }
            WatchJob::Wait(done) => self.listeners.push(done),
        }
    }

    fn take_looked(&mut self, looked: Looked) {
        if let Some(is_available) = looked.is_available {
            if is_available {
                self.folders_away.remove(&looked.folder);
            } else {
                self.folders_away.insert(looked.folder.clone());
            }
            self.tell_folders();
        }
        if looked.needs_scan {
            self.request(Target::Changes(looked.folder));
        }
    }

    fn answer_waiting(&mut self) {
        if self.scans.running.is_none() && !self.watches.is_looking() {
            // Dropping one answers it too.
            self.listeners.clear();
        }
    }

    fn put_folder(&mut self, folder: PathBuf, is_in: bool) {
        if is_in {
            self.add_folder(folder);
        } else {
            self.remove_folder(&folder);
        }
    }

    fn add_folder(&mut self, folder: PathBuf) {
        if !self.folders.contains(&folder) {
            self.save([Change::Folder(folder.clone(), true)]);
            self.folders.push(folder.clone());
            self.tell_folders();
        }
        self.request(Target::Folder(folder));
    }

    /// The songs go too, unless they are also inside another folder.
    fn remove_folder(&mut self, folder: &Path) {
        self.folders.retain(|other| other != folder);
        self.folders_away.remove(folder);
        self.watches.forget(folder);
        let is_in_it = |target: &Target| target.folder() == Some(folder);
        self.scans.waiting.retain(|waiting| !is_in_it(waiting));
        self.scans.unread.remove(folder);
        if self.scans.running.as_ref().is_some_and(|r| is_in_it(&r.0)) {
            self.stop_scan();
        }
        let paths = self.known().into_keys();
        let gone: Vec<_> = paths.filter(|path| self.owner(path).is_none()).collect();
        self.save([
            Change::Folder(folder.to_owned(), false),
            Change::Gone(gone.clone()),
        ]);
        self.tell(Update::Gone(gone));
        self.tell_folders();
    }

    fn owner(&self, path: &Path) -> Option<&PathBuf> {
        folder::owner(&self.folders, path)
    }

    fn request_all(&mut self, target: fn(PathBuf) -> Target) {
        let folders = self.folders.clone().into_iter();
        folders.for_each(|folder| self.request(target(folder)));
    }

    fn request(&mut self, target: Target) {
        let is_song = matches!(target, Target::Song(_));
        if is_song && self.scans.running.is_some() {
            let task = self.task(target);
            return self.scans.between.add(task);
        }
        if !self.scans.waiting.contains(&target) {
            self.scans.waiting.push_back(target);
        }
        self.start_next();
    }

    fn start_next(&mut self) {
        if self.scans.running.is_some() {
            return;
        }
        // One that came when the last scan had no more files. Its task may be older than what that scan found.
        let left = self.scans.between.take().map(|task| task.target);
        let Some(target) = left.or_else(|| self.scans.waiting.pop_front()) else {
            if let Some(progress) = self.scans.progress.take() {
                self.tell(Update::Progress(None));
                self.tell(Update::News(News::ScanFinished(progress)));
            }
            return;
        };
        if matches!(target, Target::Folder(_)) {
            let progress = *self.scans.progress.get_or_insert_default();
            self.tell(Update::Progress(Some(progress)));
        }
        let task = self.task(target);
        self.scans.running = Some((task.target.clone(), task.stop.clone()));
        // It fails only when the scan thread is gone, and then the app is closing.
        let _ = self.tasks.send(task);
    }

    fn task(&mut self, target: Target) -> Task {
        let encodings = self.store.encodings();
        let encodings = self.or_report(encodings);
        let mut known = self.known();
        let is_inside = |path: &PathBuf| match &target {
            Target::Folder(folder) | Target::Changes(folder) => self.owner(path) == Some(folder),
            Target::Song(song) => path == song,
        };
        known.retain(|path, _| is_inside(path));
        // A song that is read again by itself is one that somebody waits for.
        let folder = target.folder();
        let unsettled = folder.map(|folder| self.watches.unsettled(folder));
        Task {
            unsettled: unsettled.unwrap_or_default(),
            known,
            encodings,
            others: self.folders.clone(),
            stop: Arc::default(),
            between: self.scans.between.clone(),
            target,
        }
    }

    fn stop_scan(&self) {
        if let Some((_, stop)) = &self.scans.running {
            stop.store(true, Ordering::Relaxed);
        }
    }

    fn is_stopped(&self) -> bool {
        let running = self.scans.running.as_ref();
        running.is_some_and(|(_, stop)| stop.load(Ordering::Relaxed))
    }

    fn take(&mut self, finding: Finding) {
        match finding {
            Finding::Done => {
                self.scans.end();
                self.start_next();
            }
            // It is no part of the scan that runs, which may be stopped by now.
            Finding::Single(finding) => self.take_single(*finding),
            // What a removed folder had in it does not come back.
            _ if self.is_stopped() => {}
            Finding::Changed {
                scanned,
                digest,
                is_new_song,
            } => self.take_changed(scanned, digest, is_new_song),
            Finding::Same {
                path,
                is_song,
                was_available,
            } => {
                self.take_same(path, was_available);
                self.count(is_song, false);
            }
            Finding::Left(caught) => self.take_left(caught),
            Finding::Unavailable(path, unread) => self.set_available(path, false, unread),
            Finding::Gone(paths) => {
                self.save_found(&[Change::Gone(paths.clone())]);
                self.tell(Update::Gone(paths));
            }
        }
    }

    fn take_left(&mut self, caught: Option<PathBuf>) {
        if let Some(path) = caught
            && let Some(folder) = self.owner(&path).cloned()
        {
            self.watches.caught(&folder, path);
        }
    }

    fn take_single(&mut self, finding: Finding) {
        match finding {
            Finding::Changed {
                scanned, digest, ..
            } => _ = self.save_scanned(scanned, digest),
            Finding::Unavailable(path, unread) => self.set_available(path, false, unread),
            Finding::Same {
                path,
                was_available,
                ..
            } => self.take_same(path, was_available),
            _ => {}
        }
    }

    fn take_same(&mut self, path: PathBuf, was_available: bool) {
        // Writing each of thousands of songs that did not change would take long.
        if !was_available {
            self.set_available(path, true, None);
        }
    }

    fn take_changed(&mut self, scanned: Scanned, digest: Option<Digest>, is_new_song: bool) {
        let is_song = matches!(scanned.content, Content::Song(_));
        if self.save_scanned(scanned, digest) {
            self.count(is_song, is_new_song);
        }
    }

    /// Gives `false` for a single song whose folder is gone by now.
    fn save_scanned(&mut self, scanned: Scanned, digest: Option<Digest>) -> bool {
        if self.owner(&scanned.path).is_none() {
            return false;
        }
        let path = scanned.path.clone();
        let awaited = digest.clone().filter(|one| self.waiting.contains(one));
        let awaited = awaited.map(|digest| {
            let meets = self.store.meets(&path, &digest);
            (digest, self.or_report(meets))
        });
        let files = digest.map(|digest| InFiles {
            digest,
            awaited: awaited.as_ref().map(|(_, meets)| *meets),
        });
        let change = Change::Scanned(scanned.clone(), files);
        // Before the song itself, so that nobody sees it without what was kept for it.
        match awaited {
            Some((digest, meets)) => self.found(path, digest, meets, change),
            None => _ = self.save_found(&[change]),
        }
        self.tell(Update::Scanned(scanned));
        true
    }

    /// Something was kept for this song before it was here. When it cannot be saved, it waits for the next scan.
    fn found(&mut self, path: PathBuf, digest: Digest, meets: Meets, scanned: Change) {
        let Meets { twice, gives_way } = meets;
        if !self.save_found(&[scanned]) {
            return;
        }
        self.waiting.remove(&digest);
        self.tell(Update::Found {
            digest,
            path: path.clone(),
            twice,
            settings: gives_way.then_some(self.changes),
        });
        let encodings = self.store.encodings();
        // It was read with the encoding of before.
        if self.or_report(encodings).contains_key(&path) || gives_way {
            self.request(Target::Song(path));
        }
    }

    fn back_up(&mut self, answer: &Sender<(Kept, Files)>) {
        self.save_again();
        if let Ok((_, kept, files)) = self.look_alone()
            && self.unsaved.is_empty()
        {
            let _ = answer.send((kept, files));
        }
    }

    /// Everything that is kept: as it is, and as it belongs to the songs that are in the files now.
    fn look_alone(&self) -> rusqlite::Result<(Kept, Kept, Files)> {
        let before = self.store.kept()?;
        let files = Files {
            is_last: true,
            ..self.store.files()?
        };
        let after = match self.store.member()? {
            Some(member) => member.look_alone(before.clone(), &files),
            None => before.clone(),
        };
        Ok((before, after, files))
    }

    fn save_change(&mut self, change: Change) {
        self.changes += 1;
        let change = match change {
            // Nobody clears what is not on the screen yet.
            Change::Taste(TasteChange::ClearHistory(_)) => {
                Change::Taste(TasteChange::ClearHistory(self.unseen.clone()))
            }
            change => change,
        };
        self.save([change]);
    }

    fn share(&mut self, job: ShareJob) {
        match job {
            ShareJob::Together {
                begin,
                found,
                answer,
                jobs,
            } => {
                let _ = answer.send(self.come_together(begin, found, jobs));
            }
            ShareJob::Stop { answer, jobs } => {
                // Without an answer, nothing was stopped.
                if let Ok(Some(left)) = self.stop_sharing(jobs) {
                    let _ = answer.send(left);
                }
            }
            // When one of these stays there, the next start tries once more.
            ShareJob::Removed(folder, id) => _ = self.store.forget_left(&folder, id),
            ShareJob::ForgetLeft => _ = self.store.forget_all_left(),
            ShareJob::TellAgain => {
                self.must_tell = true;
                self.save_again();
                self.tell_when_saved();
            }
            ShareJob::Taken => self.unseen.clear(),
        }
    }

    fn come_together(
        &mut self,
        begin: Option<PathBuf>,
        found: SyncFound,
        jobs: Sender<Job>,
    ) -> Result<Synced, SyncFailure> {
        self.save_again();
        if !self.unsaved.is_empty() {
            return Err(SyncFailure::NotSaved);
        }
        let mut random = sync::random()?;
        if let Some(folder) = begin {
            return self.begin_to_share(folder, found, &mut random);
        }
        let member = self.store.member()?.ok_or(SyncFailure::NotSaved)?;
        if member.is_ended(&found) {
            let left = self.stop_sharing(jobs)?;
            return left.map(Synced::Ended).ok_or(SyncFailure::NotSaved);
        }
        let file = self.share_as(member, found, &mut random)?;
        Ok(Synced::Together(Box::new(file)))
    }

    fn begin_to_share(
        &mut self,
        folder: PathBuf,
        found: SyncFound,
        random: &mut Random,
    ) -> Result<Synced, SyncFailure> {
        let member = Member::new(folder.clone(), &found, random);
        let file = self.share_as(member, found, random)?;
        self.tell(Update::Share(ShareUpdate::Folder(Some(folder))));
        Ok(Synced::Together(Box::new(file)))
    }

    fn share_as(
        &mut self,
        mut member: Member,
        found: SyncFound,
        random: &mut Random,
    ) -> Result<SyncFile, SyncFailure> {
        let before = self.store.kept()?;
        let files = Files {
            is_partial: self.is_partial(),
            ..self.store.files()?
        };
        let Together { kept, file } = member.come_together(before.clone(), &files, found, random);
        self.store.save_together(&before, &kept, &member, &files)?;
        if kept != before {
            self.take_in(&before, &kept)?;
        }
        Ok(file)
    }

    /// Whether files may have other songs by now than the library knows. A scan leaves out the ones that are still written to.
    fn is_partial(&self) -> bool {
        let mut folders = self.folders.iter();
        let is_unsettled = |folder: &PathBuf| !self.watches.unsettled(folder).is_empty();
        self.scans.is_partial() || folders.any(is_unsettled)
    }

    /// Everything is saved already, and now the others have to know.
    fn take_in(&mut self, before: &Kept, after: &Kept) -> rusqlite::Result<()> {
        let known: HashSet<_> = before.history.iter().map(|sung| sung.id).collect();
        let ids = after.history.iter().map(|sung| sung.id);
        self.unseen.extend(ids.filter(|id| !known.contains(id)));
        self.waiting = self.store.waiting()?;
        // Of two ways to write one name only one stays. Its songs in the queue keep their singer.
        let known: HashSet<_> = after.singers.keys().map(|name| known_as(name)).collect();
        let gone = before.singers.keys();
        let gone = gone.filter(|name| !known.contains(&known_as(name)));
        self.tell_came_in(gone.cloned().collect());
        let encoding = |tuned: &Tuned| tuned.settings.encoding.clone();
        for (path, tuned) in &after.song_settings {
            let old = before.song_settings.get(path);
            if old.and_then(encoding) != encoding(tuned) && self.owner(path).is_some() {
                self.request(Target::Song(path.clone()));
            }
        }
        Ok(())
    }

    fn tell_came_in(&mut self, forgotten: Vec<String>) {
        match self.store.chosen() {
            Ok(chosen) => self.tell(Update::Share(ShareUpdate::CameIn(Box::new(CameIn {
                chosen,
                changes: self.changes,
                forgotten,
            })))),
            // untested: the disk has to break after everything was read a moment ago
            Err(error) => self.or_report(Err(error)),
        }
    }

    /// What was refused is not in the database. The interface would take that for gone, and give its number to the next
    /// song.
    fn tell_when_saved(&mut self) {
        if self.unsaved.is_empty() && std::mem::take(&mut self.must_tell) {
            self.tell_came_in(Vec::new());
        }
    }

    /// Gives nothing when nobody shares a folder, or when something that the user did is not saved yet.
    fn stop_sharing(&mut self, jobs: Sender<Job>) -> rusqlite::Result<Option<SyncLeft>> {
        self.save_again();
        let member = self.store.member()?;
        if !self.unsaved.is_empty() {
            return Ok(None);
        }
        let (before, after, _) = self.look_alone()?;
        self.store.stop_sharing(&before, &after)?;
        if after != before {
            // The sharing has ended by now, whatever comes of this.
            let told = self.take_in(&before, &after);
            self.or_report(told);
        }
        self.tell(Update::Share(ShareUpdate::Folder(None)));
        Ok(member.map(|Member { folder, id, .. }| SyncLeft { folder, id, jobs }))
    }

    /// With a new fingerprint for a file that cannot be read.
    fn set_available(&mut self, path: PathBuf, is_available: bool, unread: Option<String>) {
        self.save_found(&[Change::Available(path.clone(), is_available, unread)]);
        self.tell(Update::Available(path, is_available));
    }

    /// Counts one file of a folder that somebody asked to scan.
    fn count(&mut self, is_song: bool, is_new_song: bool) {
        let is_folder = matches!(self.scans.running, Some((Target::Folder(_), _)));
        if let Some(progress) = self.scans.progress.as_mut().filter(|_| is_folder) {
            progress.songs += usize::from(is_song);
            progress.added += usize::from(is_new_song);
            progress.skipped += usize::from(!is_song);
            let progress = *progress;
            self.tell(Update::Progress(Some(progress)));
        }
    }

    fn known(&mut self) -> HashMap<PathBuf, Known> {
        let known = self.store.known();
        self.or_report(known)
    }

    /// Saves what the user did, now or as soon as the disk takes it.
    fn save(&mut self, changes: impl IntoIterator<Item = Change>) {
        for change in changes {
            // Only the last value counts, and the work of a long evening with a full disk would fill the memory.
            if let Change::Setting(name, _) = &change {
                self.unsaved
                    .retain(|old| !matches!(old, Change::Setting(other, _) if other == name));
            }
            self.unsaved.push(change);
        }
        self.save_found(&[]);
    }

    /// Tries what was refused once more.
    fn save_again(&mut self) {
        if !self.unsaved.is_empty() {
            self.save_found(&[]);
        }
    }

    /// Saves what a scan found, behind all that was refused before. Gives whether that worked.
    fn save_found(&mut self, changes: &[Change]) -> bool {
        let result = self.store.save(self.unsaved.iter().chain(changes));
        let is_saved = result.is_ok();
        if is_saved {
            self.unsaved.clear();
            self.is_broken = false;
        }
        let is_all_saved = self.unsaved.is_empty();
        if std::mem::replace(&mut self.is_all_saved, is_all_saved) != is_all_saved {
            self.tell(Update::Saved(is_all_saved));
        }
        self.or_report(result);
        self.tell_when_saved();
        is_saved
    }

    /// The party goes on with what is in memory when the disk is full. The user hears it once.
    fn or_report<T: Default>(&mut self, result: rusqlite::Result<T>) -> T {
        result.unwrap_or_else(|error| {
            if !std::mem::replace(&mut self.is_broken, true) {
                self.tell(Update::News(News::NotSaved(error.to_string())));
            }
            T::default()
        })
    }

    fn tell_folders(&self) {
        let (all, away) = (self.folders.clone(), self.folders_away.clone());
        self.tell(Update::Folders { all, away });
    }

    fn tell(&self, update: Update) {
        // It fails only when the library is being closed.
        let _ = self.updates.send(update);
        (self.notify)();
    }
}

/// What the user did goes first, because it cannot be found again after a crash. A scan can have
/// thousands of findings waiting. Gives `None` when the library closes, and the next scan finds what
/// is left then.
fn next_job(jobs: &Receiver<Job>, found: &mut VecDeque<Finding>) -> Option<Job> {
    loop {
        let job = match jobs.try_recv() {
            Ok(Job::Found(finding)) => {
                found.push_back(finding);
                continue;
            }
            Err(TryRecvError::Empty) => match found.pop_front() {
                Some(finding) => Some(Job::Found(finding)),
                None => jobs.recv().ok(),
            },
            job => job.ok(),
        };
        return job.filter(|job| !matches!(job, Job::Close));
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::mpsc, time::Duration};

    use super::*;
    use crate::{kept::Origin, night::SungSong, song::SongSettings};

    fn not_saved(updates: &Receiver<Update>) -> usize {
        let is_not_saved = |update: &Update| matches!(update, Update::News(News::NotSaved(_)));
        updates.try_iter().filter(is_not_saved).count()
    }

    fn back_up(keeper: &mut Keeper) -> Result<(Kept, Files), mpsc::RecvError> {
        let (answer, kept) = mpsc::channel();
        keeper.handle(Job::Answer(Question::Kept(answer)));
        kept.recv()
    }

    fn data_folder(name: &str) -> PathBuf {
        let name = format!("qaraoke-keeper-{name}-{}", std::process::id());
        std::env::temp_dir().join(name)
    }

    /// One without folders, with what it asks the scan thread and what it tells the interface.
    fn keeper_in(folder: &Path) -> (Keeper, Receiver<Task>, Receiver<Update>) {
        let (store, ..) = Store::open(folder).unwrap();
        let (tasks, task_list) = mpsc::channel();
        let (updates, update_list) = mpsc::channel();
        let watches = Watches::new(|_| {});
        let keeper = Keeper::new(
            store,
            Vec::new(),
            HashSet::new(),
            tasks,
            updates,
            watches,
            || {},
        );
        (keeper, task_list, update_list)
    }

    #[test]
    fn a_look_that_ends_after_its_folder_was_taken_out_changes_nothing() {
        let folder = data_folder("late-look");
        let (mut keeper, tasks, updates) = keeper_in(&folder);
        let looked = Looked {
            folder: "/songs".into(),
            needs_scan: true,
            is_available: Some(false),
            unsettled: HashSet::new(),
        };
        keeper.handle(Job::Watch(WatchJob::Looked(looked)));
        assert_eq!(updates.try_iter().count(), 0);
        assert_eq!(tasks.try_iter().count(), 0);
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_is_found_about_a_single_song_counts_when_the_scan_was_stopped() {
        let folder = data_folder("single");
        let (mut keeper, tasks, updates) = keeper_in(&folder);
        for name in ["/a", "/b"] {
            keeper.handle(Job::Folder(name.into(), true));
        }
        let song = PathBuf::from("/b/1.song");
        keeper.handle(Job::Read(song.clone()));
        let task = tasks.try_recv().unwrap();
        assert_eq!(task.target, Target::Folder("/a".into()));
        assert_eq!(
            task.between.take().unwrap().target,
            Target::Song(song.clone())
        );
        keeper.handle(Job::Folder("/a".into(), false));
        assert!(keeper.is_stopped());

        let mut told = |finding| {
            updates.try_iter().for_each(drop);
            keeper.handle(Job::Found(Finding::Single(Box::new(finding))));
            let of_song = |update| match update {
                Update::Scanned(scanned) => Some(scanned.path == song),
                Update::Available(path, is_available) => Some(path == song && is_available),
                Update::Progress(_) => panic!("it is no part of the scan"),
                _ => None,
            };
            updates.try_iter().filter_map(of_song).collect::<Vec<_>>()
        };
        let same = |was_available| Finding::Same {
            path: song.clone(),
            is_song: true,
            was_available,
        };
        let scanned = Scanned {
            path: song.clone(),
            fingerprint: String::new(),
            is_available: true,
            content: Content::Skipped("broken".into()),
        };
        let changed = Finding::Changed {
            scanned,
            digest: None,
            is_new_song: false,
        };
        assert_eq!(told(changed), [true]);
        assert_eq!(told(Finding::Unavailable(song.clone(), None)), [false]);
        assert_eq!(told(same(false)), [true]);
        assert_eq!(told(same(true)), [false; 0]);
        assert_eq!(told(Finding::Left(None)), [false; 0]);

        // One that came too late for the scan is the next one.
        keeper.handle(Job::Read(song.clone()));
        keeper.handle(Job::Found(Finding::Done));
        assert_eq!(tasks.try_recv().unwrap().target, Target::Song(song));
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    /// Only then is a song that is not at its path any more really gone.
    #[test]
    fn files_are_known_when_every_folder_was_scanned_and_nothing_is_still_written() {
        let folder = data_folder("partial");
        let (mut keeper, _tasks, _updates) = keeper_in(&folder);
        assert!(!keeper.is_partial());
        // As after a start: one was there before, and nobody looked into it yet.
        keeper.folders.push("/a".into());
        keeper.scans.unread.insert("/a".into());
        assert!(keeper.is_partial());
        keeper.handle(Job::Folder("/b".into(), true));
        keeper.handle(Job::Found(Finding::Done));
        assert!(keeper.is_partial());
        keeper.handle(Job::Scan(Target::Folder));
        keeper.handle(Job::Found(Finding::Done));
        // The other folder is read now.
        assert!(keeper.is_partial());
        keeper.handle(Job::Found(Finding::Done));
        assert!(!keeper.is_partial());
        // A single song says nothing about the others.
        keeper.handle(Job::Read("/a/1.song".into()));
        assert!(!keeper.is_partial());
        keeper.handle(Job::Scan(Target::Changes));
        assert!(keeper.is_partial());
        (0..3).for_each(|_| keeper.handle(Job::Found(Finding::Done)));
        assert!(!keeper.is_partial());

        keeper.handle(Job::Watch(WatchJob::Look {
            now: Instant::now(),
            ends_rest: false,
        }));
        for is_written in [true, false] {
            let file = is_written.then(|| PathBuf::from("/a/2.song"));
            keeper.handle(Job::Watch(WatchJob::Looked(Looked {
                folder: "/a".into(),
                needs_scan: false,
                is_available: None,
                unsettled: file.into_iter().collect(),
            })));
            assert_eq!(keeper.is_partial(), is_written);
        }

        // A scan can see that too, before any look does.
        keeper.handle(Job::Found(Finding::Left(Some("/a/2.song".into()))));
        assert!(keeper.is_partial());

        // One that is taken out holds up nothing.
        keeper.scans.unread.insert("/a".into());
        keeper.handle(Job::Folder("/a".into(), false));
        assert!(!keeper.is_partial());
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    /// The copy ends while the scan waits, and a look comes before the scan says that it caught the file. To the looks it
    /// is whole from then on.
    #[test]
    fn a_file_that_a_look_saw_whole_before_it_was_caught_is_scanned_again() {
        let data = data_folder("caught");
        let (mut keeper, tasks, _updates) = keeper_in(&data);
        let (sender, looks) = mpsc::channel();
        keeper.watches = Watches::new(move |looked| _ = sender.send(looked));
        let songs = data.join("songs");
        fs::create_dir_all(&songs).unwrap();
        let song = songs.join("1.song");
        fs::write(&song, "One").unwrap();
        let start = Instant::now();
        let look = |keeper: &mut Keeper, seconds| {
            let now = start + Duration::from_secs(seconds);
            let ends_rest = false;
            keeper.handle(Job::Watch(WatchJob::Look { now, ends_rest }));
            let looked = looks.recv_timeout(Duration::from_secs(60)).unwrap();
            keeper.handle(Job::Watch(WatchJob::Looked(looked)));
        };

        keeper.handle(Job::Folder(songs, true));
        assert!(tasks.try_recv().is_ok());
        look(&mut keeper, 0);
        keeper.handle(Job::Found(Finding::Left(Some(song))));
        keeper.handle(Job::Found(Finding::Done));
        // The scan that the look asked for.
        assert!(tasks.try_recv().is_ok());
        keeper.handle(Job::Found(Finding::Done));
        assert!(keeper.is_partial());

        look(&mut keeper, 3);
        let task = tasks.try_recv().expect("nobody reads the file again");
        assert!(task.unsettled.is_empty());
        keeper.handle(Job::Found(Finding::Done));
        assert!(!keeper.is_partial());
        look(&mut keeper, 6);
        assert!(tasks.try_recv().is_err());
        drop(keeper);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn what_the_user_did_goes_before_what_a_scan_found() {
        let (sender, jobs) = mpsc::channel();
        let find = |name: &str| Job::Found(Finding::Unavailable(name.into(), None));
        let mut waiting = VecDeque::new();
        for job in [find("a"), find("b"), Job::Scan(Target::Folder), find("c")] {
            sender.send(job).unwrap();
        }
        let mut next = || match next_job(&jobs, &mut waiting) {
            Some(Job::Found(Finding::Unavailable(path, _))) => path.to_str().unwrap().to_owned(),
            Some(Job::Scan(_)) => "scan".to_owned(),
            Some(_) => "another".to_owned(),
            None => "end".to_owned(),
        };
        assert_eq!([next(), next()], ["scan", "a"]);
        sender.send(Job::Scan(Target::Folder)).unwrap();
        assert_eq!([next(), next(), next()], ["scan", "b", "c"]);
        // With nothing waiting, it waits for the next one.
        sender.send(find("d")).unwrap();
        assert_eq!(next(), "d");
        sender.send(find("e")).unwrap();
        sender.send(Job::Close).unwrap();
        assert_eq!(next(), "end");
    }

    #[test]
    fn trouble_with_saving_is_told_once_until_it_works_again() {
        let folder = data_folder("saving");
        let (mut keeper, _tasks, updates) = keeper_in(&folder);
        let set = || {
            let change = Change::Setting("volume".to_owned(), "80".to_owned());
            Job::Save(change)
        };

        for _ in 0..2 {
            keeper.store.refuse_changes(true);
            keeper.handle(set());
            assert_eq!(not_saved(&updates), 1);
            // Reading still works, which says nothing about saving.
            keeper.handle(Job::Read("/a.kar".into()));
            keeper.handle(set());
            assert_eq!(not_saved(&updates), 0);
            // What is only in memory would be missing in a backup.
            assert!(back_up(&mut keeper).is_err());
            keeper.store.refuse_changes(false);
            keeper.handle(set());
            assert_eq!(not_saved(&updates), 0);
            assert!(back_up(&mut keeper).is_ok());
        }
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_was_refused_is_saved_as_soon_as_that_works() {
        let folder = data_folder("refused");
        let (mut keeper, _tasks, _updates) = keeper_in(&folder);
        let set = |value: &str| Job::Save(Change::Setting("volume".into(), value.into()));
        let volume = |keeper: &Keeper| keeper.store.kept().unwrap().settings.remove("volume");
        let look = || {
            Job::Watch(WatchJob::Look {
                now: Instant::now(),
                ends_rest: false,
            })
        };
        // Another change takes it along, in the order in which the user did it.
        keeper.store.refuse_changes(true);
        keeper.handle(set("10"));
        keeper.handle(set("20"));
        keeper.store.refuse_changes(false);
        keeper.handle(Job::Save(Change::Setting("theme".into(), "sea".into())));
        assert_eq!(volume(&keeper).as_deref(), Some("20"));
        // Without one, the next look does it.
        keeper.store.refuse_changes(true);
        keeper.handle(set("30"));
        keeper.handle(look());
        keeper.store.refuse_changes(false);
        assert_eq!(volume(&keeper).as_deref(), Some("20"));
        keeper.handle(look());
        assert_eq!(volume(&keeper).as_deref(), Some("30"));
        // A backup has it, and does not go out without it.
        keeper.store.refuse_changes(true);
        keeper.handle(set("40"));
        assert!(back_up(&mut keeper).is_err());
        keeper.store.refuse_changes(false);
        let (kept, _) = back_up(&mut keeper).unwrap();
        assert_eq!(kept.settings["volume"], "40");
        // Only the last value of a setting waits, however often it changes.
        keeper.store.refuse_changes(true);
        for job in [
            set("45"),
            Job::Save(Change::Setting("theme".into(), "day".into())),
            set("46"),
        ] {
            keeper.handle(job);
        }
        assert_eq!(keeper.unsaved.len(), 2);
        keeper.store.refuse_changes(false);
        // The end is the last time to try.
        keeper.store.refuse_changes(true);
        keeper.handle(set("50"));
        keeper.store.refuse_changes(false);
        let (sender, jobs) = mpsc::channel();
        drop(sender);
        keeper.run(jobs);
        let (store, ..) = Store::open(&folder).unwrap();
        assert_eq!(store.kept().unwrap().settings["volume"], "50");
        drop(store);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_song_that_was_not_saved_does_not_stop_a_backup() {
        let folder = data_folder("scan");
        let (mut keeper, _tasks, updates) = keeper_in(&folder);
        keeper.store.refuse_changes(true);
        keeper.handle(Job::Found(Finding::Gone(vec!["/a.kar".into()])));
        assert_eq!(not_saved(&updates), 1);
        // The next scan finds that again.
        assert!(back_up(&mut keeper).is_ok());
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    /// Each song that comes looks for what was kept for it, and must not go through the whole history for that.
    #[test]
    fn many_songs_that_were_awaited_come_in_a_time_that_nobody_notices() {
        const SONGS: usize = 300;
        let folder = data_folder("awaited");
        let (mut keeper, _tasks, updates) = keeper_in(&folder);
        keeper.folders.push("/songs".into());
        let digests: Vec<_> = (0..SONGS)
            .map(|number| Digest::of_bytes(&number.to_le_bytes()))
            .collect();
        // One entry for each of them, and a long history of another song.
        let sung = |at: usize| SungSong {
            id: 0,
            path: digests
                .get(at)
                .map_or("/songs/a.kar".into(), Digest::waiting_path),
            singer: None,
            at: at as i64,
            seconds: 0,
            score: None,
            song: None,
        };
        let kept = Kept {
            history: (0..200_000).map(sung).collect(),
            ..Kept::default()
        };
        keeper
            .store
            .replace_kept(&kept, &BTreeSet::new(), None)
            .unwrap();
        keeper.waiting = digests.iter().cloned().collect();
        let begin = Instant::now();
        for (number, digest) in digests.iter().enumerate() {
            keeper.handle(Job::Found(Finding::Changed {
                scanned: Scanned {
                    path: format!("/songs/{number}.kar").into(),
                    fingerprint: String::new(),
                    is_available: true,
                    content: Content::Skipped(String::new()),
                },
                digest: Some(digest.clone()),
                is_new_song: false,
            }));
        }
        // It takes most of a minute when each of them reads all entries, and less than a second otherwise.
        let took = begin.elapsed();
        assert!(took < std::time::Duration::from_secs(20), "{took:?}");
        let is_found = |update: &Update| matches!(update, Update::Found { .. });
        assert_eq!(updates.try_iter().filter(is_found).count(), SONGS);
        let history = keeper.store.kept().unwrap().history;
        assert!(history.iter().all(|sung| sung.path.starts_with("/songs")));
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn entries_that_are_there_twice_are_counted() {
        let folder = data_folder("twice");
        let (mut keeper, _tasks, _updates) = keeper_in(&folder);
        let digest = Digest::of_bytes(b"a song");
        let (song, waiting) = (PathBuf::from("/a.kar"), digest.waiting_path());
        let sung = [
            (&song, 100),
            (&song, 200),
            (&song, 300),
            (&waiting, 200),
            (&waiting, 300),
            (&waiting, 400),
        ];
        assert_eq!(keeper.store.meets(&song, &digest).unwrap().twice, 0);
        for (id, (path, at)) in (1..).zip(sung) {
            let song = SungSong {
                id,
                path: path.clone(),
                singer: None,
                at,
                seconds: 0,
                score: None,
                song: None,
            };
            keeper.handle(Job::Save(Change::Taste(TasteChange::Sung(song))));
        }
        assert_eq!(keeper.store.meets(&song, &digest).unwrap().twice, 2);
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    fn share(keeper: &mut Keeper, begin: Option<&str>) -> Result<Synced, SyncFailure> {
        let (answer, together) = mpsc::channel();
        keeper.handle(Job::Answer(Question::Share(ShareJob::Together {
            begin: begin.map(PathBuf::from),
            found: SyncFound::default(),
            answer,
            jobs: mpsc::channel().0,
        })));
        together.recv().unwrap()
    }

    /// Something came in, and the disk is full when somebody sings before the interface has it.
    #[test]
    fn what_is_told_again_waits_until_everything_is_saved() {
        let folder = data_folder("again");
        let (mut keeper, _tasks, updates) = keeper_in(&folder);
        let song = Digest::of_bytes(b"a").waiting_path();
        let sing = |at| {
            Job::Save(Change::Taste(TasteChange::Sung(SungSong {
                id: at,
                path: song.clone(),
                singer: None,
                at,
                seconds: 0,
                score: None,
                song: None,
            })))
        };
        let told = || {
            let came_in = updates.try_iter().filter_map(|update| match update {
                Update::Share(ShareUpdate::CameIn(came_in)) => {
                    let times = came_in.chosen.taste.sung[&song].times;
                    Some((came_in.changes, times))
                }
                _ => None,
            });
            came_in.collect::<Vec<_>>()
        };
        let ask = || Job::Answer(Question::Share(ShareJob::TellAgain));
        keeper.handle(sing(100));
        keeper.handle(ask());
        assert_eq!(told(), [(1, 1)]);
        keeper.store.refuse_changes(true);
        keeper.handle(sing(200));
        keeper.handle(ask());
        assert_eq!(told(), []);
        keeper.store.refuse_changes(false);
        keeper.handle(sing(300));
        assert_eq!(told(), [(3, 3)]);
        // Once is enough.
        keeper.handle(sing(400));
        assert_eq!(told(), []);
        // The question itself tries it once more.
        keeper.store.refuse_changes(true);
        keeper.handle(sing(500));
        keeper.store.refuse_changes(false);
        keeper.handle(ask());
        assert_eq!(told(), [(5, 5)]);
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_disk_that_is_full_shares_nothing_and_changes_nothing() {
        let folder = data_folder("share");
        let (mut keeper, _tasks, _updates) = keeper_in(&folder);
        let like = |song: &[u8], is_liked| {
            let song = Digest::of_bytes(song).waiting_path();
            Job::Save(Change::Taste(TasteChange::Favourite(song, is_liked)))
        };
        keeper.handle(like(b"a", true));
        keeper.store.refuse_changes(true);
        assert!(matches!(
            share(&mut keeper, Some("/a")),
            Err(SyncFailure::NotSaved)
        ));
        keeper.store.refuse_changes(false);
        assert_eq!(keeper.store.member().unwrap(), None);

        share(&mut keeper, Some("/a")).unwrap();
        let before = keeper.store.member().unwrap().unwrap();
        // What the disk refused would be missing in the file, and the others would take that for an answer.
        keeper.store.refuse_changes(true);
        keeper.handle(like(b"a", false));
        assert!(share(&mut keeper, None).is_err());
        assert_eq!(keeper.store.member().unwrap().as_ref(), Some(&before));
        keeper.store.refuse_changes(false);
        share(&mut keeper, None).unwrap();
        let after = keeper.store.member().unwrap().unwrap();
        assert!(after.shared.unwrap().favourites.is_empty());
        assert!(keeper.store.kept().unwrap().favourites.is_empty());
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    /// The interface would take what is not on the disk for gone.
    #[test]
    fn the_sharing_does_not_end_before_everything_is_saved() {
        let folder = data_folder("stop");
        let (mut keeper, _tasks, _updates) = keeper_in(&folder);
        share(&mut keeper, Some("/a")).unwrap();
        // For a moment, the disk refuses only this one.
        let refused = Change::Setting("volume".into(), "10".into());
        keeper.unsaved.push(refused);
        keeper.store.refuse_changes(true);
        let mut stop = || {
            let (answer, left) = mpsc::channel();
            let (jobs, _) = mpsc::channel();
            let job = ShareJob::Stop { answer, jobs };
            keeper.handle(Job::Answer(Question::Share(job)));
            let is_over = left.recv().is_ok();
            keeper.store.refuse_changes(false);
            (is_over, keeper.store.member().unwrap().is_some())
        };
        assert_eq!(stop(), (false, true));
        assert_eq!(stop(), (true, false));
        assert_eq!(keeper.store.kept().unwrap().settings["volume"], "10");
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }

    /// The disk is full when somebody chooses a key, and a scan that asked before that finds the song with an older one.
    #[test]
    fn a_choice_that_is_not_saved_yet_does_not_give_way() {
        let folder = data_folder("choice");
        let (mut keeper, _tasks, _updates) = keeper_in(&folder);
        keeper.folders.push("/songs".into());
        share(&mut keeper, Some("/a")).unwrap();
        let digest = Digest::of_bytes(b"a song");
        let song = PathBuf::from("/songs/a.kar");
        let tuned = |key, origin| Tuned {
            settings: SongSettings {
                key,
                ..SongSettings::default()
            },
            origin,
        };
        let old = tuned(1, Origin::FromBefore);
        let waiting = tuned(2, Origin::SharedFor(digest.clone()));
        let kept = Kept {
            song_settings: [(song.clone(), old), (digest.waiting_path(), waiting)].into(),
            ..Kept::default()
        };
        keeper
            .store
            .replace_kept(&kept, &BTreeSet::new(), None)
            .unwrap();
        keeper.waiting = [digest.clone()].into();
        keeper.store.refuse_changes(true);
        let chosen = tuned(3, Origin::Chosen);
        keeper.handle(Job::Save(Change::SongSettings(
            song.clone(),
            chosen.clone(),
        )));
        keeper.store.refuse_changes(false);
        keeper.handle(Job::Found(Finding::Changed {
            scanned: Scanned {
                path: song.clone(),
                fingerprint: String::new(),
                is_available: true,
                content: Content::Skipped(String::new()),
            },
            digest: Some(digest),
            is_new_song: false,
        }));
        let settings = keeper.store.kept().unwrap().song_settings;
        assert_eq!(settings, [(song, chosen)].into());
        drop(keeper);
        fs::remove_dir_all(folder).unwrap();
    }
}
