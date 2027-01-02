//! The library as the interface sees it.

use std::{
    cell::Cell,
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::{
    backup::BackupOnItsWay,
    folder::{self, Folder},
    index::{Index, Songs},
    keeper::{CameIn, Job, Keeper, Question, ShareJob, ShareUpdate, Update, WatchJob},
    kept::{Origin, Tuned},
    night::{Night, SungSong},
    queue::Queue,
    scan::{self, Target},
    singers::Singers,
    song::{News, ScanProgress, Song, SongReader, SongSettings},
    store::{Change, OpenError, Saved, Store},
    sync::{SyncFound, SyncLeft, SyncOnItsWay},
    taste::{Now, SongList, Taste, TasteChange},
    watch::Watches,
};

/// The songs, the queue and what the user chose.
///
/// It is all in memory, and other threads read and write the files. So nothing here waits for a disk,
/// except [`Library::open`], [`Library::flush`] and dropping it.
pub struct Library {
    index: Index,
    folders: Vec<PathBuf>,
    /// The folders that cannot be listed now.
    folders_away: HashSet<PathBuf>,
    scan_progress: Option<ScanProgress>,
    song_settings: HashMap<PathBuf, SongSettings>,
    settings: HashMap<String, String>,
    /// Whether the storage thread has nothing left that was refused.
    is_saved: bool,
    /// How many changes the storage thread was told.
    changes: Cell<u64>,
    /// The folder that is shared with other computers.
    shared_folder: Option<PathBuf>,
    /// The files there that were good before the library was opened.
    good_files: Vec<u32>,
    /// The files of this computer in folders that it does not share any more.
    left: Vec<SyncLeft>,
    queue: Queue,
    taste: Taste,
    night: Night,
    singers: Singers,
    jobs: Sender<Job>,
    updates: Receiver<Update>,
    keeper: Option<JoinHandle<()>>,
}

impl Library {
    /// Opens the library in the data folder of the app, or makes one. `notify` is called from another
    /// thread when there is something for [`Library::update`].
    ///
    /// Call it outside the interface thread.
    pub fn open(
        folder: &Path,
        reader: impl SongReader,
        notify: impl Fn() + Send + 'static,
    ) -> Result<Self, OpenError> {
        Self::open_with_pause(folder, reader, notify, thread::sleep)
    }

    /// The same for tests that have a clock of their own. A scan that has to wait calls `pause` on its thread, in place
    /// of sleeping.
    #[doc(hidden)]
    pub fn open_with_pause(
        folder: &Path,
        reader: impl SongReader,
        notify: impl Fn() + Send + 'static,
        pause: impl Fn(Duration) + Send + 'static,
    ) -> Result<Self, OpenError> {
        let (store, saved, moved) = Store::open(folder)?;
        let (jobs, job_list) = mpsc::channel();
        let (tasks, task_list) = mpsc::channel::<scan::Task>();
        let (updates, update_list) = mpsc::channel();
        if let Some(path) = moved {
            let _ = updates.send(Update::News(News::DatabaseReplaced(path)));
            notify();
        }

        let looks = jobs.clone();
        let watches = Watches::new(move |looked| {
            let _ = looks.send(Job::Watch(WatchJob::Looked(looked)));
        });
        let folders = saved.folders.clone();
        let waiting = saved.waiting.clone();
        let keeper = Keeper::new(store, folders, waiting, tasks, updates, watches, notify);
        let keeper = thread::spawn(move || keeper.run(job_list));
        let findings = jobs.clone();
        // It ends by itself when the storage thread does. Nobody waits for it, because a network
        // drive can hold it for minutes.
        thread::spawn(move || {
            for mut task in task_list {
                scan::scan(&mut task, &reader, &pause, &mut |finding| {
                    let _ = findings.send(Job::Found(finding));
                });
            }
        });
        Ok(Self::new(saved, jobs, update_list, keeper))
    }

    fn new(
        saved: Saved,
        jobs: Sender<Job>,
        updates: Receiver<Update>,
        keeper: JoinHandle<()>,
    ) -> Self {
        let mut index = Index::default();
        for scanned in saved.scanned {
            index.put(scanned);
        }
        index.sort();
        let left = saved.left_behind.into_iter().map(|(folder, id)| SyncLeft {
            folder,
            id,
            jobs: jobs.clone(),
        });
        Self {
            left: left.collect(),
            index,
            folders: saved.folders,
            folders_away: HashSet::new(),
            scan_progress: None,
            song_settings: saved.song_settings,
            settings: saved.settings,
            is_saved: true,
            changes: Cell::new(0),
            shared_folder: saved.shared_folder,
            good_files: saved.good_files,
            queue: saved.queue,
            taste: saved.taste,
            night: saved.night,
            singers: saved.singers,
            jobs,
            updates,
            keeper: Some(keeper),
        }
    }

    /// Takes in what the other threads found, and gives what the user should hear about.
    pub fn update(&mut self) -> Vec<News> {
        let mut news = Vec::new();
        let mut has_new_songs = false;
        let updates: Vec<_> = self.updates.try_iter().collect();
        for update in updates {
            has_new_songs |= self.take(update, &mut news);
        }
        if has_new_songs {
            self.index.sort();
        }
        news
    }

    /// Gives whether the songs have to be put in order again.
    fn take(&mut self, update: Update, news: &mut Vec<News>) -> bool {
        match update {
            Update::Folders { all, away } => (self.folders, self.folders_away) = (all, away),
            Update::Progress(progress) => self.scan_progress = progress,
            Update::Saved(is_saved) => self.is_saved = is_saved,
            Update::Share(update) => self.take_shared(update),
            Update::News(one) => news.push(one),
            song @ (Update::Scanned(_)
            | Update::Found { .. }
            | Update::Available(..)
            | Update::Gone(_)) => return self.take_song(song),
        }
        false
    }

    /// The same for what a scan found.
    fn take_song(&mut self, update: Update) -> bool {
        match update {
            Update::Scanned(scanned) => {
                self.index.put(scanned);
                return true;
            }
            Update::Found {
                digest,
                path,
                twice,
                settings,
            } => self.found(&digest.waiting_path(), path, twice, settings),
            Update::Available(path, is_available) => {
                return self.index.set_available(&path, is_available);
            }
            Update::Gone(paths) => return self.index.remove_all(&paths),
            _ => {} // untested: nothing else is about a song
        }
        false
    }

    fn take_shared(&mut self, update: ShareUpdate) {
        match update {
            ShareUpdate::CameIn(came_in) => self.came_in(*came_in),
            ShareUpdate::Folder(folder) => self.shared_folder = folder,
        }
    }

    /// Takes what came in from another computer. What the user did in this moment is not in it yet, so then this asks again.
    fn came_in(&mut self, came_in: CameIn) {
        let CameIn {
            chosen,
            changes,
            forgotten,
        } = came_in;
        if !forgotten.is_empty() {
            self.edit_queue(|queue| {
                forgotten.iter().for_each(|name| queue.forget_singer(name));
            });
        }
        if changes != self.changes.get() {
            return self.ask(ShareJob::TellAgain);
        }
        self.song_settings = chosen.song_settings;
        self.taste = chosen.taste;
        self.night = chosen.night;
        self.singers = chosen.singers;
        // Of two ways to write one name only one stays. The other one would come back with the next song.
        let Self { queue, singers, .. } = self;
        queue.write_names_as(singers);
        self.save(Change::Queue(self.queue.clone()));
        self.ask(ShareJob::Taken);
    }

    /// What was kept for a song that was not here belongs to this path now.
    fn found(&mut self, waiting: &Path, path: PathBuf, twice: u32, settings: Option<u64>) {
        self.night.found(waiting, &path);
        self.taste.found(waiting, &path, twice);
        if settings.is_some_and(|changes| changes != self.changes.get()) {
            // The user may have changed them in this moment.
            return self.ask(ShareJob::TellAgain);
        }
        if let Some(new) = self.song_settings.remove(waiting) {
            let is_taken = settings.is_some() || !self.song_settings.contains_key(&path);
            if is_taken {
                self.song_settings.insert(path, new);
            }
        }
    }

    /// The songs that have every word of the text, the best first. The ones that need their lyrics for that
    /// are behind all others. Without a word, all songs.
    pub fn search(&self, text: &str) -> Vec<Arc<Song>> {
        // The order of this list is the same at any time.
        let now = Now { seconds: 0, day: 0 };
        self.search_in(SongList::All, text, now)
    }

    /// The same in one of the lists. Without a word, all of its songs in its order.
    pub fn search_in(&self, list: SongList, text: &str, now: Now) -> Vec<Arc<Song>> {
        self.index.search(list, &self.taste, text, now)
    }

    /// All songs as they are now, to search them on another thread.
    pub fn songs(&self) -> Songs {
        self.index.all().clone()
    }

    /// The line of a song to show when a search for this text finds it by its lyrics. `None` for a song that
    /// it does not find, or finds without them.
    pub fn lyric_line(&self, path: &Path, text: &str) -> Option<&str> {
        self.index.lyric_line(path, text)
    }

    /// A song that nobody sang, or not for long, and that can be sung now. Each number gives another one,
    /// until all had their turn.
    pub fn suggestion(&self, number: usize, now: Now) -> Option<Arc<Song>> {
        self.index.suggestion(&self.taste, number, now)
    }

    /// A song with one of its lines, for people to guess which song it is. It comes from the same songs as
    /// [`Library::suggestion`], or from all when there are none, and never has the title in its line.
    pub fn puzzle(&self, number: usize, now: Now) -> Option<(Arc<Song>, &str)> {
        self.index.puzzle(&self.taste, number, now)
    }

    pub fn song(&self, path: &Path) -> Option<&Arc<Song>> {
        self.index.song(path)
    }

    /// The files that cannot be read, each with the reason that the reader gave.
    pub fn skipped(&self) -> impl Iterator<Item = (&Path, &str)> {
        self.index.skipped()
    }

    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// Every folder with the number of its songs. It goes through all songs, so do not ask in every frame.
    pub fn folder_states(&self) -> Vec<Folder> {
        let mut songs: HashMap<&Path, usize> = HashMap::new();
        let paths = self.index.paths();
        for folder in paths.filter_map(|path| folder::owner(&self.folders, path)) {
            *songs.entry(folder).or_default() += 1;
        }
        let state = |path: &PathBuf| Folder {
            path: path.clone(),
            songs: songs.get(path.as_path()).copied().unwrap_or_default(),
            is_available: !self.folders_away.contains(path),
        };
        self.folders.iter().map(state).collect()
    }

    /// Whether a song would leave the library together with this folder. One that is also inside another
    /// folder stays.
    pub fn leaves_with(&self, folder: &Path, song: &Path) -> bool {
        let mut around = self.folders.iter().filter(|one| song.starts_with(one));
        around.next().is_some_and(|one| one == folder) && around.next().is_none()
    }

    /// Adds a folder and scans it. One that is already there is scanned again.
    pub fn add_folder(&self, folder: &Path) {
        self.send(Job::Folder(tidy(folder), true));
    }

    /// Forgets the folder and its songs. Its files, and the settings of its songs, stay.
    pub fn remove_folder(&self, folder: &Path) {
        self.send(Job::Folder(tidy(folder), false));
    }

    /// Looks for new, changed and removed files in every folder.
    pub fn scan(&self) {
        self.send(Job::Scan(Target::Folder));
    }

    /// The reader has another helper for some files from now on, or none: what [`SongReader::helper`] gives is not as it
    /// was. Only the songs of these files are read again, and it is done without a word, as in [`Library::look`].
    pub fn reader_changed(&self) {
        self.send(Job::Scan(Target::Changes));
    }

    /// Reads one song in a folder of the library now. A new one is there as soon as that is done.
    pub fn read_song(&self, path: &Path) {
        self.send(Job::Read(path.to_owned()));
    }

    /// Looks whether songs came, changed or went, and takes them in without a word. Call it every few
    /// seconds: a new song is there after the second look that finds its files as they were, when at
    /// least 2 seconds lie between the two. One that changes is seen within a minute.
    ///
    /// A look that goes `everywhere` sees changes at once, and does not leave out the folders on slow drives.
    /// That is for somebody who comes back to the app.
    pub fn look(&self, now: Instant, everywhere: bool) {
        let ends_rest = everywhere;
        self.send(Job::Watch(WatchJob::Look { now, ends_rest }));
    }

    /// Waits until no look and no scan goes on. Only for tests: a network drive can make this take
    /// minutes.
    #[doc(hidden)]
    pub fn wait_for_looks(&self) {
        self.wait(|done| Job::Watch(WatchJob::Wait(done)));
    }

    /// `None` when no scan runs that somebody asked for.
    pub fn scan_progress(&self) -> Option<ScanProgress> {
        self.scan_progress
    }

    pub fn song_settings(&self, path: &Path) -> SongSettings {
        self.song_settings.get(path).cloned().unwrap_or_default()
    }

    /// Another encoding also reads the song again.
    pub fn set_song_settings(&mut self, path: &Path, settings: SongSettings) {
        let path = path.to_owned();
        let old = self.song_settings.insert(path.clone(), settings.clone());
        let must_read = old.unwrap_or_default().encoding != settings.encoding;
        let tuned = Tuned {
            settings,
            origin: Origin::Chosen,
        };
        self.save(Change::SongSettings(path.clone(), tuned));
        if must_read {
            self.send(Job::Read(path));
        }
    }

    /// A setting of the app, as the app wrote it.
    pub fn setting(&self, name: &str) -> Option<&str> {
        self.settings.get(name).map(String::as_str)
    }

    pub fn set_setting(&mut self, name: &str, value: &str) {
        self.settings.insert(name.to_owned(), value.to_owned());
        let change = Change::Setting(name.to_owned(), value.to_owned());
        self.save(change);
    }

    /// All of them with their names.
    pub fn settings(&self) -> &HashMap<String, String> {
        &self.settings
    }

    /// Whether everything that the user did is on disk, as far as it is known. The answer to the last change can still
    /// be on its way. What was refused is tried again with the next change and with each [`Library::look`].
    pub fn is_saved(&self) -> bool {
        self.is_saved
    }

    pub fn is_favourite(&self, path: &Path) -> bool {
        self.taste.favourites.contains(path)
    }

    /// Makes a song a favourite, or takes that away again. Gives whether it is one now.
    pub fn toggle_favourite(&mut self, path: &Path) -> bool {
        let is_favourite = self.taste.toggle_favourite(path);
        self.save_taste(TasteChange::Favourite(path.to_owned(), is_favourite));
        is_favourite
    }

    /// Adds a song that was sung to the history, with who sang it and the time in seconds since 1970. Gives
    /// the id of the entry, for [`Library::set_heard`].
    pub fn add_sung(&mut self, path: &Path, singer: Option<&str>, at: i64) -> i64 {
        let song = SungSong {
            id: self.taste.add(path, at),
            path: path.to_owned(),
            singer: singer.map(str::to_owned),
            at,
            seconds: 0,
            score: None,
            song: None,
        };
        let id = song.id;
        self.night.add(song.clone());
        self.save_taste(TasteChange::Sung(song));
        if let Some(singer) = singer {
            self.use_name(singer, at);
        }
        id
    }

    /// Says how many seconds of a song were heard. Does nothing when its entry was cleared since then.
    pub fn set_heard(&mut self, id: i64, seconds: u32) {
        self.night.set_heard(id, seconds);
        self.save_taste(TasteChange::Heard(id, seconds));
    }

    /// Keeps the score of a song that was sung, from 1 to 100. Does nothing when nobody is named in its entry, or
    /// when that was cleared since then.
    pub fn set_score(&mut self, id: i64, score: u8) {
        self.night.set_score(id, score);
        self.save_taste(TasteChange::Score(id, score));
    }

    /// The last night of singing.
    pub fn night(&self) -> &Night {
        &self.night
    }

    /// Whether there is one, also when its song is not in the library now.
    pub fn has_favourites(&self) -> bool {
        !self.taste.favourites.is_empty()
    }

    /// The same for what was sung.
    pub fn has_history(&self) -> bool {
        !self.taste.sung.is_empty()
    }

    /// Forgets what was sung. The favourites stay.
    pub fn clear_history(&mut self) {
        self.taste.sung.clear();
        self.night = Night::default();
        self.save_taste(TasteChange::ClearHistory(BTreeSet::new()));
    }

    fn save_taste(&self, change: TasteChange) {
        self.save(Change::Taste(change));
    }

    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    /// Takes the queue from before the library was closed and opened again. It is the same one, but its entries have
    /// the ids that others know them by.
    pub fn go_on_with_queue(&mut self, queue: Queue) {
        self.queue = queue;
    }

    /// Changes the queue and saves it.
    pub fn edit_queue<T>(&mut self, edit: impl FnOnce(&mut Queue) -> T) -> T {
        let result = edit(&mut self.queue);
        self.save(Change::Queue(self.queue.clone()));
        result
    }

    /// Says who sings an entry of the queue and the songs that are added next, at a time in seconds since
    /// 1970. A text without a name in it means nobody. Does nothing when the entry is gone.
    pub fn name_singer(&mut self, id: u64, name: &str, at: i64) {
        let name = self.spell(name);
        if self.edit_queue(|queue| queue.name(id, name.clone()))
            && let Some(name) = name
        {
            self.use_name(&name, at);
        }
    }

    /// Puts a song at the end of the queue for somebody who asks from elsewhere, and gives the id of its entry. The
    /// songs that are added here next keep the singer that they would have had.
    ///
    /// The name is offered here only after [`Library::add_sung`], so that nobody fills the names from elsewhere.
    pub fn add_for(&mut self, path: &Path, name: &str) -> u64 {
        let name = self.spell(name);
        self.edit_queue(|queue| queue.add_for(path, name))
    }

    /// A name as it is known, or as it waits in the queue already: there it is one singer who takes turns.
    fn spell(&self, name: &str) -> Option<String> {
        let entries = self.queue.entries().iter();
        let waiting = entries.filter_map(|entry| entry.singer.as_deref());
        self.singers.spell(name, waiting)
    }

    fn use_name(&mut self, name: &str, at: i64) {
        self.singers.use_name(name, at);
        self.save_taste(TasteChange::Singer(name.to_owned(), at));
    }

    /// The names of the last months that have the text in them, the one that was used last first. An older
    /// name is there when the text is all of it.
    pub fn singers(&self, text: &str, now: i64) -> Vec<&str> {
        self.singers.find(text, now)
    }

    /// Deletes a name everywhere. The songs of this singer stay in the queue and in the history.
    pub fn forget_singer(&mut self, name: &str) {
        self.singers.forget(name);
        self.queue.forget_singer(name);
        self.night.forget_singer(name);
        let change = TasteChange::ForgetSinger(name.to_owned(), self.queue.clone());
        self.save_taste(change);
    }

    /// Remembers that somebody made this song here, so that its file goes into a backup.
    pub fn mark_made_here(&self, path: &Path) {
        self.save_taste(TasteChange::MadeHere(path.to_owned()));
    }

    /// Everything of a moment, with the changes made here until now. It has no song from elsewhere in it.
    pub fn back_up(&self) -> BackupOnItsWay {
        let (answer, kept) = mpsc::channel();
        self.send(Job::Answer(Question::Kept(answer)));
        BackupOnItsWay(kept)
    }

    /// The folder that this computer shares with others. `None` until somebody chooses one.
    pub fn shared_folder(&self) -> Option<&Path> {
        self.shared_folder.as_deref()
    }

    /// The numbers of the files in the shared folder that were good before the library was opened, for the
    /// [`look`](crate::look) at it.
    pub fn good_files(&self) -> &[u32] {
        &self.good_files
    }

    /// Begins to share a folder, with everything that the look at it found. What was taken away here before does not
    /// matter to anybody.
    pub fn begin_to_share(&self, folder: &Path, found: SyncFound) -> SyncOnItsWay {
        self.come_together(Some(folder.to_owned()), found)
    }

    /// Brings together what is here and what a look at the shared folder found, or writes down only what is here when
    /// that is empty. All that comes in is there after an [`update`](Self::update) as if somebody had just done it here,
    /// so do this while no song is on.
    pub fn share(&self, found: SyncFound) -> SyncOnItsWay {
        self.come_together(None, found)
    }

    fn come_together(&self, begin: Option<PathBuf>, found: SyncFound) -> SyncOnItsWay {
        let (answer, together) = mpsc::channel();
        self.ask(ShareJob::Together {
            begin,
            found,
            answer,
            jobs: self.jobs.clone(),
        });
        SyncOnItsWay(together)
    }

    /// Ends the sharing. Everything here stays. There is no answer when that cannot be saved.
    pub fn stop_sharing(&self) -> Receiver<SyncLeft> {
        let (answer, left) = mpsc::channel();
        let jobs = self.jobs.clone();
        self.ask(ShareJob::Stop { answer, jobs });
        left
    }

    /// The files that this computer could not delete when it stopped sharing their folders, for another try.
    pub fn take_left(&mut self) -> Vec<SyncLeft> {
        std::mem::take(&mut self.left)
    }

    /// Somebody does not want another try. The files may still be in their folders.
    pub fn forget_left(&mut self) {
        self.left.clear();
        self.ask(ShareJob::ForgetLeft);
    }

    /// Waits until every change made here is saved. What a scan found may still be waiting. For the moment before the app ends.
    pub fn flush(&self) {
        self.wait(|done| Job::Answer(Question::IsDone(done)));
    }

    fn wait(&self, job: impl FnOnce(Sender<()>) -> Job) {
        let (done, wait) = mpsc::channel();
        self.send(job(done));
        // An error means that the thread ended, and then there is nothing to wait for.
        let _ = wait.recv();
    }

    fn save(&self, change: Change) {
        self.changes.set(self.changes.get() + 1);
        self.send(Job::Save(change));
    }

    fn ask(&self, job: ShareJob) {
        self.send(Job::Answer(Question::Share(job)));
    }

    fn send(&self, job: Job) {
        // The storage thread runs until the library is dropped.
        let _ = self.jobs.send(job);
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        self.send(Job::Close);
        if let Some(keeper) = self.keeper.take() {
            let _ = keeper.join();
        }
    }
}

/// One way to write the path of a folder, so that it is not added twice.
pub(crate) fn tidy(folder: &Path) -> PathBuf {
    let absolute = std::path::absolute(folder);
    absolute.as_deref().unwrap_or(folder).components().collect()
}
