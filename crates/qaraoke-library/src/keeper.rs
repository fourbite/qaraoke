//! The storage thread. It saves every change, starts the scans, and tells the interface what is new.

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender},
    },
};

use crate::{
    scan::{Finding, Known, Target, Task},
    song::{News, ScanProgress, SongSettings},
    store::{Change, Content, Scanned, Store},
};

/// What the storage thread is asked to do, in this order.
pub(crate) enum Job {
    AddFolder(PathBuf),
    RemoveFolder(PathBuf),
    /// Looks for changes in every folder.
    Scan,
    SetSongSettings {
        path: PathBuf,
        settings: SongSettings,
        /// The encoding is another one, so the song must be read again.
        must_read: bool,
    },
    SetSetting(String, String),
    SetQueue(Vec<PathBuf>),
    Found(Finding),
    ScanDone,
    /// Answers when everything before it is saved.
    Flush(Sender<()>),
    Close,
}

/// What changed for the interface.
pub(crate) enum Update {
    Folders(Vec<PathBuf>),
    Scanned(Scanned),
    Available(PathBuf, bool),
    Gone(Vec<PathBuf>),
    /// `None` when no scan runs.
    Progress(Option<ScanProgress>),
    News(News),
}

pub(crate) struct Keeper {
    pub store: Store,
    pub folders: Vec<PathBuf>,
    pub tasks: Sender<Task>,
    pub updates: Sender<Update>,
    pub notify: Box<dyn Fn() + Send>,
    pub scans: Scans,
}

/// One scan at a time, so that each starts from what the last one found.
#[derive(Default)]
pub(crate) struct Scans {
    running: Option<(Target, Arc<AtomicBool>)>,
    waiting: VecDeque<Target>,
    /// Over all folders, from the first scan until none waits.
    progress: Option<ScanProgress>,
    is_save_broken: bool,
}

impl Keeper {
    pub fn run(mut self, jobs: Receiver<Job>) {
        for job in jobs {
            if matches!(job, Job::Close) {
                break;
            }
            self.handle(job);
        }
        self.stop_scan();
    }

    fn handle(&mut self, job: Job) {
        match job {
            Job::AddFolder(folder) => self.add_folder(folder),
            Job::RemoveFolder(folder) => self.remove_folder(&folder),
            Job::Scan => {
                for folder in self.folders.clone() {
                    self.request(Target::Folder(folder));
                }
            }
            Job::SetSongSettings {
                path,
                settings,
                must_read,
            } => {
                self.save(&[Change::SongSettings(path.clone(), settings)]);
                if must_read {
                    self.request(Target::Song(path));
                }
            }
            Job::SetSetting(name, value) => self.save(&[Change::Setting(name, value)]),
            Job::SetQueue(paths) => self.save(&[Change::Queue(paths)]),
            Job::Found(finding) => self.take(finding),
            Job::ScanDone => {
                self.scans.running = None;
                self.start_next();
            }
            // Nobody waits any more when this fails.
            Job::Flush(done) => drop(done.send(())),
            Job::Close => unreachable!("the loop ends with it"),
        }
    }

    fn add_folder(&mut self, folder: PathBuf) {
        if !self.folders.contains(&folder) {
            self.save(&[Change::AddFolder(folder.clone())]);
            self.folders.push(folder.clone());
            self.tell(Update::Folders(self.folders.clone()));
        }
        self.request(Target::Folder(folder));
    }

    /// The songs go too, unless they are also inside another folder.
    fn remove_folder(&mut self, folder: &Path) {
        self.folders.retain(|other| other != folder);
        let target = Target::Folder(folder.to_owned());
        self.scans.waiting.retain(|waiting| *waiting != target);
        if self.scans.running.as_ref().is_some_and(|r| r.0 == target) {
            self.stop_scan();
        }
        let scanned = self.scanned().into_iter().map(|scanned| scanned.path);
        let gone: Vec<_> = scanned.filter(|path| self.owner(path).is_none()).collect();
        self.save(&[
            Change::RemoveFolder(folder.to_owned()),
            Change::Gone(gone.clone()),
        ]);
        self.tell(Update::Gone(gone));
        self.tell(Update::Folders(self.folders.clone()));
    }

    /// The folder of the library that a song belongs to: the nearest one around it.
    fn owner(&self, path: &Path) -> Option<&PathBuf> {
        let around = self
            .folders
            .iter()
            .filter(|folder| path.starts_with(folder));
        around.max_by_key(|folder| folder.components().count())
    }

    fn request(&mut self, target: Target) {
        if !self.scans.waiting.contains(&target) {
            self.scans.waiting.push_back(target);
        }
        self.start_next();
    }

    fn start_next(&mut self) {
        if self.scans.running.is_some() {
            return;
        }
        let Some(target) = self.scans.waiting.pop_front() else {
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
        let scanned = self.scanned();
        let is_inside = |path: &PathBuf| match &target {
            Target::Folder(folder) => self.owner(path) == Some(folder),
            Target::Song(song) => path == song,
        };
        let known = scanned
            .into_iter()
            .filter(|scanned| is_inside(&scanned.path))
            .map(|scanned| {
                let known = Known {
                    fingerprint: scanned.fingerprint,
                    is_song: matches!(scanned.content, Content::Song(_)),
                    is_available: scanned.is_available,
                };
                (scanned.path, known)
            })
            .collect();
        Task {
            known,
            encodings,
            others: self.folders.clone(),
            stop: Arc::default(),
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
        // What a removed folder had in it does not come back.
        if self.is_stopped() {
            return;
        }
        match finding {
            Finding::Changed {
                scanned,
                is_new_song,
            } => {
                // The folder of a single song may be gone by now.
                if self.owner(&scanned.path).is_some() {
                    let is_song = matches!(scanned.content, Content::Song(_));
                    self.save(&[Change::Scanned(scanned.clone())]);
                    self.tell(Update::Scanned(scanned));
                    self.count(is_song, is_new_song);
                }
            }
            Finding::Same {
                path,
                is_song,
                was_available,
            } => {
                // Writing each of thousands of songs that did not change would take long.
                if !was_available {
                    self.set_available(path, true);
                }
                self.count(is_song, false);
            }
            Finding::Unavailable(path) => self.set_available(path, false),
            Finding::Gone(paths) => {
                self.save(&[Change::Gone(paths.clone())]);
                self.tell(Update::Gone(paths));
            }
        }
    }

    fn set_available(&mut self, path: PathBuf, is_available: bool) {
        self.save(&[Change::Available(path.clone(), is_available)]);
        self.tell(Update::Available(path, is_available));
    }

    /// Counts one file of a folder. A song that is read again by itself is no progress.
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

    fn scanned(&mut self) -> Vec<Scanned> {
        let scanned = self.store.scanned();
        self.or_report(scanned)
    }

    fn save(&mut self, changes: &[Change]) {
        let result = self.store.save(changes);
        self.or_report(result);
    }

    /// The party goes on with what is in memory when the disk is full.
    fn or_report<T: Default>(&mut self, result: rusqlite::Result<T>) -> T {
        let was_broken = std::mem::replace(&mut self.scans.is_save_broken, result.is_err());
        result.unwrap_or_else(|error| {
            if !was_broken {
                self.tell(Update::News(News::NotSaved(error.to_string())));
            }
            T::default()
        })
    }

    fn tell(&self, update: Update) {
        // It fails only when the library is being closed.
        let _ = self.updates.send(update);
        (self.notify)();
    }
}
