//! The host of the party: has the songs and the queue, and knows which song is on.

mod own_songs;
pub(crate) mod plugins;
mod sharing;
mod sound;

#[cfg(not(test))]
use std::thread::sleep as pause;
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gpui::{App, AppContext, Context, Entity, EventEmitter, Subscription, Task};
use jiff::{Timestamp, ZonedDateTime, civil::Date};
use qaraoke_library::{
    Backup, BackupError, BackupOnItsWay, Folder, Library, News, Night, Now, OpenError, Queue,
    QueueEntry, ScanProgress, Song, SongList, SongSettings, Songs,
};
use qaraoke_song::SongError;

use crate::{
    demo, ending,
    player::{Player, PlayerEvent, SongOn, Trouble},
    reader::{self, Melody, Plugins, Reader, Unread, Wanted},
    score::SCORE,
    settings_page::{BACKGROUND, COUNTDOWN, GUESS, LANGUAGE, OFF, THEME},
};

/// A scan that waits in a test does so for no time. The clock of the tests runs much faster than a real one, so the idle
/// screen would come meanwhile.
#[cfg(test)]
fn pause(_: Duration) {}

/// The shortest time between two looks at what a scan found. Thousands of songs come one by one, and
/// putting them in order for each would leave no time for the keys.
const NEWS_PAUSE: Duration = Duration::from_millis(100);

/// The time between two looks for songs that came or went. A song is there after two of them.
const LOOK_PAUSE: Duration = Duration::from_secs(3);

pub use own_songs::OwnSong;
pub use plugins::NotOn;
pub use sharing::{NotShared, SharingNow};

/// Whether a setting goes into a backup and comes out of it. The speaker, the display and the files of this computer
/// mean nothing on another one. Whether the app updates itself is for each computer to say: a file from somebody else
/// must not turn that off.
pub fn goes_along(setting: &str) -> bool {
    let all = [
        BACKGROUND,
        COUNTDOWN,
        GUESS,
        LANGUAGE,
        SCORE,
        THEME,
        sound::VOLUME,
    ];
    all.contains(&setting)
}

pub struct Host {
    /// `None` while it opens.
    library: Option<Result<Library, OpenError>>,
    meanwhile: Option<Meanwhile>,
    player: Entity<Player>,
    /// The plugins that read other kinds of files. The library may close and open again, they stay.
    plugins: Plugins,
    run: plugins::Run,
    /// The one with the library.
    data_folder: PathBuf,
    /// The folder for the song that comes with the app.
    demo_folder: PathBuf,
    /// For the history, and for the lists that have another order each day.
    clock: Rc<dyn Fn() -> ZonedDateTime>,
    /// The entry of the song on the stage, which is the first of the queue.
    on: Option<u64>,
    /// The entry in the history of the song that is on, once it counts as sung.
    sung: Option<i64>,
    /// How the song that is on is played since a script changed that. The library knows nothing of it, so it goes with the song.
    passing: Option<SongSettings>,
    opening: Option<Opening>,
    /// Entries that could not be reached since the last song started. They keep their places.
    tried: Vec<u64>,
    /// Reads the words of a song in the encoding that was chosen last.
    reading_words: Option<Task<()>>,
    /// The folder that keeps other computers the same.
    sharing: sharing::Sharing,
    /// A scan that has seen more songs than a test can make files for.
    #[cfg(test)]
    pub large_scan: Option<ScanProgress>,
    _library_news: Task<()>,
    _looks: Task<()>,
    _subscriptions: [Subscription; 3],
}

/// What there is of the library while it is closed for a backup.
struct Meanwhile {
    /// Its entries keep their ids, by which phones know them.
    queue: Queue,
    settings: HashMap<String, String>,
    /// The settings that were changed since then, such as the words that somebody taps. The library gets them when it
    /// is open again.
    changed: HashMap<String, String>,
    /// The songs that were saved since then, each with its folder. The library takes them when it is open again.
    made: Vec<(PathBuf, PathBuf)>,
}

/// A song on its way to the stage. The queue changes when it is there.
struct Opening {
    path: PathBuf,
    /// The entry it had in the queue.
    entry: Option<u64>,
    /// Nobody waits for this one song, so the next one is as good when it does not open.
    goes_on: bool,
}

pub enum HostEvent {
    LibraryOpened,
    /// The library is open again, with what was in a backup when that worked.
    BroughtBack(Result<(), BackupError>),
    /// [`Host::library_trouble`] says why.
    LibraryNotOpened,
    /// Songs came, went or changed, or one of the lists did.
    SongsChanged,
    News(News),
    /// Somebody added a song from a phone while no song is on or on its way.
    GuestWaits {
        /// Nothing else waits that can be sung, so [`Host::sing_next`] sings this one.
        is_next: bool,
    },
    /// The song that the player has now is on.
    Started,
    /// The song that was on is over. Nothing is on until [`Host::sing_next`], unless
    /// [`Host::opening_title`] has a song that is on its way already.
    Ended,
    /// A song did not open, or there is no sound. The song from before may still be on.
    Failed {
        trouble: Trouble,
        title: Option<String>,
    },
    /// The song that is on has its words in another encoding now, or their colour follows another
    /// channel.
    WordsChanged,
    /// This name of a singer was deleted. It may be the one of the song that is on.
    SingerForgotten(String),
    /// A song that was made here is in this file now, or why it is not.
    SongSaved(Result<PathBuf, SongError>),
    /// A song cannot be read in the encoding that was chosen, so it keeps the one it had.
    WordsNotRead,
}

impl EventEmitter<HostEvent> for Host {}

impl Host {
    /// Opens the library in `data_folder`, in the background. After an end that was not normal, `is_careful` leaves all
    /// plugins off until somebody turns them on, or until the next start.
    pub fn new(
        data_folder: PathBuf,
        player: Entity<Player>,
        clock: Rc<dyn Fn() -> ZonedDateTime>,
        is_careful: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.subscribe(&player, |this, _, event, cx| this.on_player(event, cx)),
            // Dropping the library saves what is not saved yet.
            cx.on_app_quit(|this, cx| {
                this.keep_heard_so_far(cx);
                this.plugins.stop();
                this.close_library();
                async {}
            }),
            // With the last window, this goes before the app hears that it should quit.
            cx.on_release(|this, cx| {
                this.keep_heard_so_far(cx);
                this.close_library();
            }),
        ];
        // After the library, which must not have to wait for a speaker that hangs.
        player.update(cx, Player::let_go_at_end);
        let plugins = Plugins::default();
        Self {
            library: None,
            meanwhile: None,
            player,
            demo_folder: data_folder.join("Songs"),
            data_folder: data_folder.clone(),
            clock,
            on: None,
            sung: None,
            passing: None,
            opening: None,
            tried: Vec::new(),
            reading_words: None,
            sharing: sharing::Sharing::default(),
            #[cfg(test)]
            large_scan: None,
            _library_news: Self::open_library(data_folder, &plugins, is_careful, || None, cx),
            run: plugins::Run::new(is_careful),
            plugins,
            _looks: Self::keep_looking(cx),
            _subscriptions: subscriptions,
        }
    }

    /// `before` is done first, in the background too. It may bring back a backup and say how that went.
    fn open_library(
        data_folder: PathBuf,
        plugins: &Plugins,
        is_careful: bool,
        before: impl FnOnce() -> Option<Result<(), BackupError>> + Send + 'static,
        cx: &Context<Self>,
    ) -> Task<()> {
        // One signal is enough, however many things are new.
        let (signal, news) = async_channel::bounded(1);
        let plugins = plugins.clone();
        let opened = cx.background_spawn(async move {
            let brought_back = before();
            let reader = Reader::new(plugins.clone());
            let notify = move || {
                let _ = signal.try_send(());
            };
            let library = Library::open(&data_folder, reader, notify, pause);
            // Before the first scan, or it would find their songs out of reach. After a backup they are on already.
            if brought_back.is_none()
                && !is_careful
                && let Ok(library) = &library
            {
                plugins::restore(&plugins, &data_folder, library);
            }
            (library, brought_back)
        });
        cx.spawn(async move |this, cx| {
            let (library, brought_back) = opened.await;
            let _ = this.update(cx, |this, cx| match brought_back {
                Some(result) => this.library_is_back(library, result, cx),
                None => this.library_opened(library, cx),
            });
            while let Ok(()) = news.recv().await {
                if this.update(cx, Self::take_news).is_err() {
                    return;
                }
                cx.background_executor().timer(NEWS_PAUSE).await;
            }
        })
    }

    /// The library has no timer of its own, so that tests can use the clock of the app.
    fn keep_looking(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_PAUSE).await;
                let now = cx.background_executor().now();
                let looked = this.update(cx, |this, _| {
                    this.library().inspect(|library| library.look(now, false));
                });
                if looked.is_err() {
                    return;
                }
            }
        })
    }

    /// Looks for new songs now, also on a slow drive that is not looked at so often.
    pub fn look_everywhere(&self, cx: &Context<Self>) {
        if let Some(library) = self.library() {
            library.look(cx.background_executor().now(), true);
        }
    }

    #[cfg(test)]
    pub fn wait_for_looks(&self) {
        self.library().unwrap().wait_for_looks();
    }

    fn library_opened(&mut self, library: Result<Library, OpenError>, cx: &mut Context<Self>) {
        if let Ok(library) = &library {
            // Also finishes a first scan that was cut short when the app closed.
            library.scan();
            cx.emit(HostEvent::LibraryOpened);
            cx.emit(HostEvent::SongsChanged);
        } else {
            cx.emit(HostEvent::LibraryNotOpened);
        }
        self.library = Some(library);
        self.restore_sound(cx);
        self.delete_left(cx);
        self.look_at_shared(cx);
        cx.notify();
    }

    fn library_is_back(
        &mut self,
        mut library: Result<Library, OpenError>,
        result: Result<(), BackupError>,
        cx: &mut Context<Self>,
    ) {
        let meanwhile = self.meanwhile.take();
        if let (Ok(library), Some(meanwhile)) = (&mut library, meanwhile) {
            library.go_on_with_queue(meanwhile.queue);
            for (name, value) in meanwhile.changed {
                library.set_setting(&name, &value);
            }
            for (folder, song) in meanwhile.made {
                own_songs::take(library, &folder, &song);
            }
            library.scan();
        } else {
            // untested: another Qaraoke has to take it in this moment
            cx.emit(HostEvent::LibraryNotOpened);
        }
        self.library = Some(library);
        self.restore_volume(cx);
        cx.emit(HostEvent::SongsChanged);
        cx.emit(HostEvent::BroughtBack(result));
        cx.notify();
    }

    /// Everything for a backup, as it is now. `None` without a library.
    pub fn back_up(&self) -> Option<BackupOnItsWay> {
        self.library().map(Library::back_up)
    }

    /// Puts a backup together with what is here, and [`HostEvent::BroughtBack`] says how it went. The library is closed
    /// meanwhile, so nothing happens while a song is on or on its way, and this gives `false`. What is only in memory
    /// would be lost, so [`Host::back_up`] has to have worked just before.
    pub fn bring_back(&mut self, backup: Backup, cx: &mut Context<Self>) -> bool {
        if !self.is_silent() || !self.has_library() {
            return false;
        }
        self.meanwhile = self.library().map(|library| Meanwhile {
            queue: library.queue().clone(),
            settings: library.settings().clone(),
            changed: HashMap::new(),
            made: Vec::new(),
        });
        let library = self.library.take();
        self.sung = None;
        let (data, songs) = (self.data_folder.clone(), self.demo_folder.clone());
        let working = ending::begin(cx);
        let merge = move || {
            let _working = working;
            // This saves what is not saved yet.
            drop(library);
            Some(backup.bring_back(&data, &songs, goes_along))
        };
        self._library_news =
            Self::open_library(self.data_folder.clone(), &self.plugins, false, merge, cx);
        cx.notify();
        true
    }

    fn take_news(&mut self, cx: &mut Context<Self>) {
        let news = self.library_mut().map(Library::update);
        for news in news.unwrap_or_default() {
            cx.emit(HostEvent::News(news));
        }
        cx.emit(HostEvent::SongsChanged);
    }

    pub(crate) fn library(&self) -> Option<&Library> {
        self.library.as_ref()?.as_ref().ok()
    }

    pub(crate) fn library_mut(&mut self) -> Option<&mut Library> {
        self.library.as_mut()?.as_mut().ok()
    }

    pub fn has_library(&self) -> bool {
        self.library().is_some()
    }

    /// Whether everything that somebody did would still be there after the app ends.
    pub fn is_saved(&self) -> bool {
        self.library().is_some_and(Library::is_saved)
    }

    /// Why there are no songs, for as long as the app runs.
    pub fn library_trouble(&self) -> Option<&OpenError> {
        self.library.as_ref()?.as_ref().err()
    }

    pub fn search(&self, text: &str) -> Vec<Arc<Song>> {
        self.search_in(SongList::All, text)
    }

    pub fn search_in(&self, list: SongList, text: &str) -> Vec<Arc<Song>> {
        let now = self.now();
        let songs = self
            .library()
            .map(|library| library.search_in(list, text, now));
        songs.unwrap_or_default()
    }

    /// All songs as they are now, to search them on another thread.
    pub fn songs(&self) -> Songs {
        self.library().map(Library::songs).unwrap_or_default()
    }

    /// The line to show for a song that a search for this text finds by its lyrics.
    pub fn lyric_line(&self, path: &Path, text: &str) -> Option<&str> {
        self.library()?.lyric_line(path, text)
    }

    /// A song that nobody sang, or not for long. It is another one in each minute of the clock.
    pub fn suggestion(&self) -> Option<Arc<Song>> {
        self.library()?
            .suggestion(self.minute() as usize, self.now())
    }

    /// A song to guess, with one of its lines. It is another one in each minute of the clock too.
    pub fn puzzle(&self) -> Option<(Arc<Song>, &str)> {
        self.library()?.puzzle(self.minute() as usize, self.now())
    }

    /// The minutes since 1970.
    pub fn minute(&self) -> i64 {
        self.now().seconds / 60
    }

    fn now(&self) -> Now {
        let time = (self.clock)();
        // Enough for another number on each day.
        let day = i64::from(time.year()) * 366 + i64::from(time.day_of_year());
        let seconds = time.timestamp().as_second();
        Now { seconds, day }
    }

    pub fn song(&self, path: &Path) -> Option<&Arc<Song>> {
        self.library()?.song(path)
    }

    pub fn has_songs(&self) -> bool {
        !self.search("").is_empty()
    }

    /// The files that cannot be read, each with the code of its reason.
    pub fn skipped(&self) -> impl Iterator<Item = (&Path, &str)> {
        self.library().into_iter().flat_map(Library::skipped)
    }

    /// `None` when no scan runs.
    pub fn scan_progress(&self) -> Option<ScanProgress> {
        #[cfg(test)]
        if self.large_scan.is_some() {
            return self.large_scan;
        }
        self.library()?.scan_progress()
    }

    pub fn folders(&self) -> &[PathBuf] {
        self.library().map_or(&[], Library::folders)
    }

    /// Every folder with the number of its songs. Not for every frame, as in [`Library::folder_states`].
    pub fn folder_states(&self) -> Vec<Folder> {
        self.library()
            .map(Library::folder_states)
            .unwrap_or_default()
    }

    /// Looks for new, changed and removed files in every folder, and tells what it found.
    pub fn scan(&self) {
        if let Some(library) = self.library() {
            library.scan();
        }
    }

    pub fn add_folder(&self, folder: &Path) {
        if let Some(library) = self.library() {
            library.add_folder(folder);
        }
    }

    /// Makes the song that comes with the app, adds it to the library like any other, and gives its path.
    pub fn add_demo(&self, cx: &mut Context<Self>) -> Task<PathBuf> {
        let folder = self.demo_folder.clone();
        let written = cx.background_spawn({
            let folder = folder.clone();
            async move { demo::write(&folder) }
        });
        cx.spawn(async move |this, cx| {
            // Without its file the song does not open, and that is told like for every other song.
            if written.await.is_ok() {
                let _ = this.update(cx, |this, _| this.add_folder(&folder));
            }
            folder.join(demo::FILE_NAME)
        })
    }

    pub fn setting(&self, name: &str) -> Option<&str> {
        if let Some(meanwhile) = &self.meanwhile {
            let value = meanwhile.changed.get(name);
            return value.or(meanwhile.settings.get(name)).map(String::as_str);
        }
        self.library()?.setting(name)
    }

    /// The settings whose names begin with this, each with its value.
    pub fn settings_with(&self, start: &str) -> Vec<(&str, &str)> {
        let meanwhile = self.meanwhile.as_ref();
        let meanwhile = meanwhile.map(|it| [&it.settings, &it.changed]);
        let library = self.library().map(Library::settings);
        let all = meanwhile.into_iter().flatten().chain(library);
        let names = all.flat_map(HashMap::keys).map(String::as_str);
        let names: BTreeSet<_> = names.filter(|name| name.starts_with(start)).collect();
        let with_value = |name| Some((name, self.setting(name)?));
        names.into_iter().filter_map(with_value).collect()
    }

    /// Whether the idle screen has a song to guess, which is so until somebody turns it off.
    pub fn lets_guess(&self) -> bool {
        self.setting(GUESS) != Some(OFF)
    }

    /// Whether songs get a score when there is a microphone, which is so until somebody turns it off.
    pub fn wants_score(&self) -> bool {
        self.setting(SCORE) != Some(OFF)
    }

    pub fn set_setting(&mut self, name: &str, value: &str) {
        if let Some(meanwhile) = &mut self.meanwhile {
            let (name, value) = (name.to_owned(), value.to_owned());
            meanwhile.changed.insert(name, value);
        } else if let Some(library) = self.library_mut() {
            library.set_setting(name, value);
        }
    }
}

/// What people liked and sang.
impl Host {
    pub fn is_favourite(&self, path: &Path) -> bool {
        self.library()
            .is_some_and(|library| library.is_favourite(path))
    }

    /// Makes a song a favourite, or takes that away again. Gives whether it is one now, or `None` without a
    /// library.
    pub fn toggle_favourite(&mut self, path: &Path, cx: &mut Context<Self>) -> Option<bool> {
        let is_favourite = self.library_mut()?.toggle_favourite(path);
        cx.emit(HostEvent::SongsChanged);
        cx.notify();
        Some(is_favourite)
    }

    /// The same for the song that is on. `None` when there is none.
    pub fn toggle_favourite_on(&mut self, cx: &mut Context<Self>) -> Option<bool> {
        let path = self.path_on()?.clone();
        self.toggle_favourite(&path, cx)
    }

    pub fn has_favourites(&self) -> bool {
        self.library().is_some_and(Library::has_favourites)
    }

    pub fn has_history(&self) -> bool {
        self.library().is_some_and(Library::has_history)
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        if let Some(library) = self.library_mut() {
            library.clear_history();
            cx.emit(HostEvent::SongsChanged);
            cx.notify();
        }
    }

    /// The last night of singing, also when it is over. `None` when nothing was sung.
    pub fn night(&self) -> Option<&Night> {
        let night = self.library()?.night();
        (night.songs() > 0).then_some(night)
    }

    pub fn today(&self) -> Date {
        (self.clock)().date()
    }

    /// The day of a moment in seconds since 1970, where the user is.
    pub fn day_of(&self, seconds: i64) -> Date {
        let zone = (self.clock)().time_zone().clone();
        let time = Timestamp::from_second(seconds).unwrap_or_default();
        time.to_zoned_datetime(zone).date()
    }

    fn keep_sung(&mut self, heard: Duration, cx: &mut Context<Self>) {
        let at = self.now().seconds;
        let Some(QueueEntry { path, singer, .. }) = self.entry_on().cloned() else {
            return;
        };
        if let Some(library) = self.library_mut() {
            self.sung = Some(library.add_sung(&path, singer.as_deref(), at));
            cx.emit(HostEvent::SongsChanged);
        }
        self.keep_heard(heard);
    }

    /// Keeps the score of the song that has just come to its end, when somebody is named as its singer.
    pub fn keep_score(&mut self, score: u8) {
        self.change_sung(|library, id| library.set_score(id, score));
    }

    /// For the song that is cut off by the end of the app.
    fn keep_heard_so_far(&mut self, cx: &App) {
        if let Some(heard) = self.player.read(cx).song().map(SongOn::heard) {
            self.keep_heard(heard);
        }
    }

    /// How much of the song that is on was heard so far. One that does not count yet has no entry for it.
    fn keep_heard(&mut self, heard: Duration) {
        let seconds = heard.as_secs().try_into().unwrap_or(u32::MAX);
        self.change_sung(|library, id| library.set_heard(id, seconds));
    }

    /// Does something with the entry in the history of the song that is on, once there is one.
    fn change_sung(&mut self, change: impl FnOnce(&mut Library, i64)) {
        let sung = self.sung;
        if let Some((library, id)) = self.library_mut().zip(sung) {
            change(library, id);
        }
    }
}

/// Who sings.
impl Host {
    /// The names that have the text in them, the one that was used last first.
    pub fn singers(&self, text: &str) -> Vec<&str> {
        let now = self.now().seconds;
        let singers = self.library().map(|library| library.singers(text, now));
        singers.unwrap_or_default()
    }

    /// Says who sings a song that waits, and the ones that are added next. Without a name, nobody in
    /// particular.
    pub fn name_singer(&mut self, id: u64, name: &str, cx: &mut Context<Self>) {
        let at = self.now().seconds;
        if let Some(library) = self.library_mut() {
            library.name_singer(id, name, at);
            cx.notify();
        }
    }

    /// Deletes a name everywhere.
    pub fn forget_singer(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(library) = self.library_mut() {
            library.forget_singer(name);
            cx.emit(HostEvent::SingerForgotten(name.to_owned()));
            cx.notify();
        }
    }

    pub fn takes_turns(&self) -> bool {
        self.library()
            .is_some_and(|library| library.queue().takes_turns())
    }

    /// Lets singers take turns, or leaves the order to the keys again.
    pub fn toggle_turns(&mut self, cx: &mut Context<Self>) {
        let takes_turns = !self.takes_turns();
        self.edit_queue(|queue| queue.set_takes_turns(takes_turns), cx);
    }

    /// Who sings the song that is on.
    pub fn singer_on(&self) -> Option<&str> {
        self.entry_on()?.singer.as_deref()
    }

    /// Who sings the song that is on its way, or else the next one of the queue.
    pub fn next_singer(&self) -> Option<&str> {
        let next = match &self.opening {
            Some(Opening { entry: None, .. }) => return self.library()?.queue().singer(),
            Some(Opening { entry, .. }) => {
                let mut waiting = self.waiting().iter();
                waiting.find(|waiting| Some(waiting.id) == *entry)
            }
            None => self.next_song(),
        };
        next?.singer.as_deref()
    }
}

/// The queue.
impl Host {
    /// The songs that are not on yet, the next one first. After a restart that is the song that was
    /// cut off.
    pub fn waiting(&self) -> &[QueueEntry] {
        let queue = self.library().map(Library::queue);
        let queue = queue.or(self.meanwhile.as_ref().map(|meanwhile| &meanwhile.queue));
        let entries = queue.map_or(&[][..], Queue::entries);
        entries.get(self.first_waiting()..).unwrap_or_default()
    }

    fn first_waiting(&self) -> usize {
        usize::from(self.on.is_some())
    }

    fn edit_queue(&mut self, edit: impl FnOnce(&mut Queue), cx: &mut Context<Self>) {
        if let Some(library) = self.library_mut() {
            library.edit_queue(edit);
            cx.notify();
        }
    }

    /// Whether no song is on, and none is on its way.
    pub fn is_silent(&self) -> bool {
        self.on.is_none() && self.opening.is_none()
    }

    /// Whether a song that is added now is sung at once: nothing is on and nobody waits.
    pub fn is_idle(&self) -> bool {
        self.is_silent() && self.waiting().is_empty()
    }

    /// Puts a song at the end of the queue. Gives whether it is sung at once.
    pub fn add(&mut self, path: &Path, cx: &mut Context<Self>) -> bool {
        // Somebody who saw nothing happen yet presses the key again.
        if self.is_on_its_way(path) {
            return false;
        }
        let is_idle = self.is_idle();
        self.edit_queue(|queue| _ = queue.add(path), cx);
        if let Some(first) = self.waiting().first().filter(|_| is_idle) {
            self.sing_entry(first.id, cx);
        }
        is_idle
    }

    /// Puts a song at the end of the queue for a guest who asks for it from a phone, and gives the id of its entry.
    /// `None` when it cannot be sung now. The same song may be on its way for somebody else. Whether it starts by
    /// itself is up to whoever hears [`HostEvent::GuestWaits`].
    pub fn add_for(&mut self, path: &Path, name: &str, cx: &mut Context<Self>) -> Option<u64> {
        self.song(path).filter(|song| song.is_available)?;
        let is_next = self.next_song().is_none();
        let id = self.library_mut()?.add_for(path, name);
        if self.on.is_none() {
            match &mut self.opening {
                // Whoever chose that one may be gone when it does not open.
                Some(opening) => opening.goes_on = true,
                None => cx.emit(HostEvent::GuestWaits { is_next }),
            }
        }
        cx.notify();
        Some(id)
    }

    /// The song itself is not touched when it is on already.
    pub fn remove(&mut self, id: u64, cx: &mut Context<Self>) {
        self.remove_all(&[id], cx);
    }

    /// Takes a folder out of the library, and its songs out of the queue. Only the one that is on stays, and
    /// is sung to its end. The files are not touched.
    pub fn remove_folder(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some(library) = self.library() else {
            return;
        };
        let waiting = self.waiting().iter();
        let leaving = waiting.filter(|entry| library.leaves_with(folder, &entry.path));
        let leaving: Vec<_> = leaving.map(|entry| entry.id).collect();
        library.remove_folder(folder);
        if !leaving.is_empty() {
            self.remove_all(&leaving, cx);
        }
    }

    fn remove_all(&mut self, ids: &[u64], cx: &mut Context<Self>) {
        let is_leaving = |opening: &mut Opening| opening.entry.is_some_and(|id| ids.contains(&id));
        let was_opening = self.opening.take_if(is_leaving);
        self.edit_queue(|queue| ids.iter().for_each(|id| queue.remove(*id)), cx);
        if let Some(opening) = was_opening {
            self.player.update(cx, |player, _| player.cancel());
            if opening.goes_on {
                self.sing_next(cx);
                self.tell_when_silent(cx);
            }
        }
    }

    /// Moves a waiting song by some places, later when positive, and stops at both ends.
    pub fn move_by(&mut self, id: u64, by: isize, cx: &mut Context<Self>) {
        let first = self.first_waiting();
        let place = self.waiting().iter().position(|entry| entry.id == id);
        if let Some(place) = place {
            let place = first + place.saturating_add_signed(by);
            self.edit_queue(|queue| queue.move_to(id, place), cx);
        }
    }
}

/// What is kept for a song, with what somebody has just changed from `before` to `after`, and nothing of what was different already.
fn with_changes(kept: &SongSettings, before: &SongSettings, after: &SongSettings) -> SongSettings {
    fn changed<T: Clone + PartialEq>(kept: &T, before: &T, after: &T) -> T {
        if before == after { kept } else { after }.clone()
    }
    SongSettings {
        key: changed(&kept.key, &before.key, &after.key),
        speed: changed(&kept.speed, &before.speed, &after.speed),
        has_guide_melody: changed(
            &kept.has_guide_melody,
            &before.has_guide_melody,
            &after.has_guide_melody,
        ),
        // A script changes nothing else.
        ..after.clone()
    }
}

type ReadSong = Result<(qaraoke_song::Song, Melody), Unread>;

/// What is remembered for the song that is on.
impl Host {
    /// The entry of the song that is on.
    pub fn entry_on(&self) -> Option<&QueueEntry> {
        self.on?;
        self.library()?.queue().entries().first()
    }

    fn path_on(&self) -> Option<&PathBuf> {
        self.entry_on().map(|entry| &entry.path)
    }

    /// How the song that is on is played. `None` when there is none.
    pub fn song_settings(&self) -> Option<SongSettings> {
        let kept = self.library()?.song_settings(self.path_on()?);
        Some(self.passing.clone().unwrap_or(kept))
    }

    /// Changes how the song that is on is played this one time. Only for the key, the speed and whether the guide melody is on.
    pub fn change_song_once(
        &mut self,
        change: impl FnOnce(&mut SongSettings),
        cx: &mut Context<Self>,
    ) -> Option<SongSettings> {
        let mut settings = self.song_settings()?;
        change(&mut settings);
        self.passing = Some(settings.clone());
        self.player
            .update(cx, |player, cx| player.tune(&settings, cx));
        cx.notify();
        Some(settings)
    }

    /// Changes how the song that is on is played, now and the next time. Gives what it has then, or
    /// `None` when no song is on. The encoding has [`Host::choose_encoding`].
    pub fn change_song(
        &mut self,
        change: impl FnOnce(&mut SongSettings),
        cx: &mut Context<Self>,
    ) -> Option<SongSettings> {
        let path = self.path_on()?.clone();
        self.change_settings(&path, change, cx)
    }

    fn change_settings(
        &mut self,
        path: &Path,
        change: impl FnOnce(&mut SongSettings),
        cx: &mut Context<Self>,
    ) -> Option<SongSettings> {
        let is_on = self.path_on().is_some_and(|on| on == path);
        let is_next = self.is_on_its_way(path);
        let plugins = self.plugins.clone();
        let passing = self.passing.clone().filter(|_| is_on);
        let library = self.library_mut()?;
        let kept = library.song_settings(path);
        let before = passing.unwrap_or_else(|| kept.clone());
        let mut settings = before.clone();
        change(&mut settings);
        let new = with_changes(&kept, &before, &settings);
        if new != kept {
            library.set_song_settings(path, new.clone());
        }
        self.go_on_passing(is_on, &settings);
        self.player.update(cx, |player, cx| {
            if is_on {
                player.tune(&settings, cx);
            }
            if is_next && settings.encoding != before.encoding {
                player.sing(path, new, plugins, cx);
            } else if is_next {
                player.prepare(new);
            }
        });
        if is_on && settings.guide_channel != before.guide_channel {
            cx.emit(HostEvent::WordsChanged);
        }
        cx.notify();
        Some(settings)
    }

    /// What somebody changed also counts for a song that a script plays in its own way.
    fn go_on_passing(&mut self, is_on: bool, settings: &SongSettings) {
        if let Some(passing) = self.passing.as_mut().filter(|_| is_on) {
            passing.clone_from(settings);
        }
    }

    /// Reads the words of the song that is on in another encoding, or in the one that fits when it is
    /// `None`. It is kept only when that works: with the wrong one, the times of a song may not fit
    /// its letters, and the library would take the song for a broken one.
    pub fn choose_encoding(&mut self, encoding: Option<&'static str>, cx: &mut Context<Self>) {
        // What was chosen before does not come after this.
        self.reading_words = None;
        let Some(settings) = self.song_settings() else {
            return;
        };
        if settings.encoding.as_deref() == encoding {
            return;
        }
        let Some(path) = self.path_on().cloned() else {
            return;
        };
        let file = path.clone();
        let wanted = Wanted::default();
        let (plugins, cancelled) = (self.plugins.clone(), wanted.cancelled());
        let song =
            cx.background_spawn(
                async move { reader::read_song(&file, encoding, &plugins, &cancelled) },
            );
        self.reading_words = Some(cx.spawn(async move |this, cx| {
            let _wanted = wanted;
            let song = song.await;
            let _ = this.update(cx, |this, cx| this.words_read(&path, encoding, song, cx));
        }));
    }

    /// Another song may be on by now. Then this one has its words the next time.
    fn words_read(
        &mut self,
        path: &Path,
        encoding: Option<&str>,
        song: ReadSong,
        cx: &mut Context<Self>,
    ) {
        let Ok((song, melody)) = song else {
            cx.emit(HostEvent::WordsNotRead);
            return;
        };
        let is_on = self.path_on().is_some_and(|on| on == path);
        if is_on {
            self.player
                .update(cx, |player, cx| player.set_words(song, melody, cx));
        }
        let encoding = encoding.map(str::to_owned);
        self.change_settings(path, |settings| settings.encoding = encoding, cx);
        if is_on {
            cx.emit(HostEvent::WordsChanged);
        }
    }
}

/// What is sung.
impl Host {
    /// Sings a song that is not in the queue. The one that is on goes on until this one is read.
    pub fn sing(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.tried.clear();
        self.open(path.to_owned(), None, false, cx);
    }

    /// Sings a song from the queue before the others.
    pub fn sing_entry(&mut self, id: u64, cx: &mut Context<Self>) {
        self.tried.clear();
        self.open_entry(id, false, cx);
    }

    /// The first song that waits, without the ones that could not be reached just now.
    pub fn next_song(&self) -> Option<&QueueEntry> {
        let is_new = |entry: &&QueueEntry| !self.tried.contains(&entry.id);
        self.waiting().iter().find(is_new)
    }

    /// Sings the first song that waits and that opens. Does nothing while a song is on its way.
    pub fn sing_next(&mut self, cx: &mut Context<Self>) {
        let next = self.next_song().map(|entry| entry.id);
        if let Some(id) = next.filter(|_| self.opening.is_none()) {
            self.open_entry(id, true, cx);
        }
    }

    /// Leaves the song that is on for the next one, or for silence when nobody waits.
    pub fn skip(&mut self, cx: &mut Context<Self>) {
        if self.waiting().is_empty() && self.opening.is_none() {
            self.player.update(cx, Player::stop);
        } else {
            self.tried.clear();
            self.sing_next(cx);
        }
    }

    fn open_entry(&mut self, id: u64, goes_on: bool, cx: &mut Context<Self>) {
        let entry = self.waiting().iter().find(|entry| entry.id == id);
        if let Some(path) = entry.map(|entry| entry.path.clone()) {
            self.open(path, Some(id), goes_on, cx);
        }
    }

    fn open(&mut self, path: PathBuf, entry: Option<u64>, goes_on: bool, cx: &mut Context<Self>) {
        let Some(library) = self.library().filter(|_| !self.is_on_its_way(&path)) else {
            return;
        };
        let settings = library.song_settings(&path);
        let plugins = self.plugins.clone();
        self.player
            .update(cx, |player, cx| player.sing(&path, settings, plugins, cx));
        self.opening = Some(Opening {
            path,
            entry,
            goes_on,
        });
        cx.notify();
    }

    fn is_on_its_way(&self, path: &Path) -> bool {
        self.opening
            .as_ref()
            .is_some_and(|opening| opening.path == path)
    }

    /// The song that is on its way to the stage.
    pub fn opening_title(&self) -> Option<String> {
        self.opening
            .as_ref()
            .map(|opening| self.title(&opening.path))
    }

    /// The title of a song, or the name of its file when the library does not have it.
    pub fn title(&self, path: &Path) -> String {
        match self.song(path) {
            Some(song) => song.title.clone(),
            None => {
                let name = path.file_stem().unwrap_or(path.as_os_str());
                name.to_string_lossy().into_owned()
            }
        }
    }

    fn on_player(&mut self, event: &PlayerEvent, cx: &mut Context<Self>) {
        match event {
            PlayerEvent::SoundFontOpened(_)
            | PlayerEvent::SoundFontRefused
            | PlayerEvent::Finished
            | PlayerEvent::SpeakerLost => {}
            PlayerEvent::SpeakerOpened => self.restore_lyric_delay(cx),
            PlayerEvent::Started => self.started(cx),
            PlayerEvent::Sung(heard) => self.keep_sung(*heard, cx),
            PlayerEvent::Left(heard) => {
                self.keep_heard(*heard);
                (self.sung, self.passing) = (None, None);
            }
            PlayerEvent::Ended => self.ended(cx),
            PlayerEvent::Failed(Trouble::Song(why)) => self.did_not_open(*why, cx),
            PlayerEvent::Failed(trouble) => {
                self.on = None;
                self.keep_for_later(cx);
                self.failed(*trouble, None, cx);
            }
        }
        self.share_when_silent(cx);
        cx.notify();
    }

    fn ended(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.on.take() {
            self.edit_queue(|queue| queue.remove(id), cx);
        }
        if self.opening.is_none() {
            self.tried.clear();
        }
        self.tell_when_silent(cx);
    }

    fn started(&mut self, cx: &mut Context<Self>) {
        let Some(opening) = self.opening.take() else {
            return;
        };
        let before = self.on.take();
        self.tried.clear();
        let Some(library) = self.library_mut() else {
            return;
        };
        self.on = Some(library.edit_queue(|queue| {
            if let Some(before) = before {
                queue.remove(before);
            }
            let new = || queue.insert(0, &opening.path);
            let id = opening.entry.unwrap_or_else(new);
            queue.start(id);
            id
        }));
        cx.emit(HostEvent::Started);
    }

    /// Without sound, the song that was asked for is the first to be sung when there is some again.
    fn keep_for_later(&mut self, cx: &mut Context<Self>) {
        let opening = self.opening.take();
        let new = opening.filter(|opening| opening.entry.is_none());
        let first = self.waiting().first().map(|entry| &entry.path);
        // Trying again and again does not fill the queue.
        if let Some(Opening { path, .. }) = new.filter(|new| Some(&new.path) != first) {
            self.edit_queue(|queue| _ = queue.insert(0, &path), cx);
        }
    }

    /// Whoever waits for a song that is on its way now waits for any song.
    fn tell_when_silent(&mut self, cx: &mut Context<Self>) {
        if self.on.is_none() {
            if let Some(opening) = &mut self.opening {
                opening.goes_on = true;
            }
            cx.emit(HostEvent::Ended);
        }
    }

    /// A broken song leaves the queue. One that cannot be reached may be back later, so it stays.
    fn did_not_open(&mut self, why: Unread, cx: &mut Context<Self>) {
        let Some(opening) = self.opening.take() else {
            return;
        };
        let title = self.title(&opening.path);
        if let Some(id) = opening.entry {
            if why.is_away() {
                self.tried.push(id);
                self.edit_queue(|queue| queue.pass_over(id), cx);
            } else {
                self.edit_queue(|queue| queue.remove(id), cx);
            }
        }
        if opening.goes_on {
            self.sing_next(cx);
        }
        self.failed(Trouble::Song(why), Some(title), cx);
    }

    fn failed(&self, trouble: Trouble, title: Option<String>, cx: &mut Context<Self>) {
        cx.emit(HostEvent::Failed { trouble, title });
    }
}
