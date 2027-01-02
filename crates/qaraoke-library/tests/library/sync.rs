//! Two or three computers with a folder that a service keeps the same.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use qaraoke_library::{
    Backup, Library, SongList, SongSettings, SyncContents, SyncFailure, SyncFound, SyncLeft,
    SyncTrouble, Synced, delete_everything, look,
};
use rusqlite::Connection;

use crate::common::{NOW, TestFolder, TestLibrary, TestReader};

struct Computer {
    folder: TestFolder,
    library: TestLibrary,
    reader: TestReader,
}

impl Computer {
    /// One with the songs Moon, Sun and Rain.
    fn new() -> Self {
        let folder = TestFolder::new();
        for title in ["Moon", "Sun", "Rain"] {
            folder.write_song(title, title);
        }
        let reader = TestReader::default();
        let library = TestLibrary::with_songs(&folder, &reader);
        Self {
            folder,
            library,
            reader,
        }
    }

    /// One with what is in this folder.
    fn open(folder: TestFolder) -> Self {
        Self::open_with(folder, TestReader::default())
    }

    fn open_with(folder: TestFolder, reader: TestReader) -> Self {
        let library = TestLibrary::open(&folder, &reader);
        Self {
            folder,
            library,
            reader,
        }
    }

    /// One that shares the folder already.
    fn sharing(shared: &Path) -> Self {
        let mut computer = Self::new();
        computer.begin(shared);
        computer
    }

    fn song(&self, title: &str) -> PathBuf {
        self.folder.songs().join(title).with_extension("song")
    }

    fn like(&mut self, title: &str) {
        let song = self.song(title);
        self.library.library.toggle_favourite(&song);
    }

    fn sing(&mut self, title: &str, singer: &str, at: i64) -> i64 {
        let song = self.song(title);
        self.library.library.add_sung(&song, Some(singer), at)
    }

    fn begin(&mut self, shared: &Path) {
        let found = look(shared, &[]).unwrap();
        let together = self.library.library.begin_to_share(shared, found).wait();
        self.write(together);
    }

    /// Everything as the app does it. Gives why some files were left alone.
    fn look(&mut self, shared: &Path) -> Vec<SyncTrouble> {
        let found = look(shared, self.library.library.good_files()).unwrap();
        let together = self.library.library.share(found).wait();
        self.write(together)
    }

    /// Saves what comes in, and the window does not know of it yet.
    fn take_in_unseen(&mut self, shared: &Path) {
        let found = look(shared, self.library.library.good_files()).unwrap();
        let together = self.library.library.share(found).wait();
        assert!(matches!(together, Ok(Synced::Together(_))));
    }

    fn write(&mut self, together: Result<Synced, SyncFailure>) -> Vec<SyncTrouble> {
        let Ok(Synced::Together(file)) = together else {
            panic!("{together:?}");
        };
        file.write(vec!["about".into()]).unwrap();
        self.settle();
        file.troubles
    }

    fn stop(&mut self) -> SyncLeft {
        let left = self.library.library.stop_sharing().recv().unwrap();
        self.settle();
        left
    }

    /// Somebody corrects the words of a song.
    fn edit(&mut self, title: &str, words: &str) {
        self.folder.write_words(title, words);
        self.library.scan();
    }

    fn set_key(&mut self, title: &str, key: i8) {
        let song = self.song(title);
        self.library.library.set_song_settings(&song, with_key(key));
    }

    fn key(&self, title: &str) -> i8 {
        self.library.library.song_settings(&self.song(title)).key
    }

    /// Who sings each song that waits.
    fn queue_singers(&self) -> Vec<Option<&str>> {
        let entries = self.library.library.queue().entries().iter();
        entries.map(|entry| entry.singer.as_deref()).collect()
    }

    /// Takes in all that is on its way.
    fn settle(&mut self) {
        for _ in 0..3 {
            self.library.library.flush();
            self.library.library.update();
        }
    }

    fn reopen(self) -> Self {
        self.reopen_with("")
    }

    /// The same after something was done to the database.
    fn reopen_with(self, sql: &str) -> Self {
        let Self {
            folder, library, ..
        } = self;
        drop(library);
        let connection = Connection::open(folder.data().join("library.db")).unwrap();
        connection.execute_batch(sql).unwrap();
        drop(connection);
        Self::open(folder)
    }

    /// A backup that went through a file.
    fn back_up(&self) -> Backup {
        let backup = self.library.library.back_up().wait(|_| true).unwrap();
        let file = self.folder.path().join("backup.json");
        fs::write(&file, backup.to_bytes(Vec::new()).unwrap()).unwrap();
        Backup::open(&file, |_| true).unwrap()
    }

    fn bring_back(self, backup: Backup) -> Self {
        let Self {
            folder, library, ..
        } = self;
        drop(library);
        let brought = backup.bring_back(&folder.data(), &folder.songs(), |_| true);
        brought.unwrap();
        Self::open(folder)
    }

    /// One without songs, which get here later.
    fn without_songs() -> Self {
        Self::open(TestFolder::new())
    }

    /// Somebody copies Moon, Sun and Rain here.
    fn get_songs(&mut self) {
        for title in ["Moon", "Sun", "Rain"] {
            self.folder.write_song(title, title);
        }
        self.library.library.add_folder(&self.folder.songs());
        self.library.wait_for_scan();
    }

    /// Does this while the drive with the songs is not there.
    fn without_drive(&mut self, act: impl FnOnce(&mut Self)) {
        let away = self.folder.path().join("away");
        fs::rename(self.folder.songs(), &away).unwrap();
        self.library.scan();
        act(self);
        fs::rename(&away, self.folder.songs()).unwrap();
        self.library.scan();
    }

    /// A new song gets the name of Moon, and that gets another one.
    fn put_in_front_of_moon(&mut self) {
        self.folder.write_song("New", "New");
        self.rename(&[("New", "Moon"), ("Moon", "Tree")]);
    }

    /// Somebody copies Moon here as it is after it was edited.
    fn get_moon(&mut self, words: &str) {
        self.folder.write_song("Moon", "Moon");
        self.folder.write_words("Moon", words);
        self.library.library.add_folder(&self.folder.songs());
        self.library.wait_for_scan();
    }

    fn list(&self, list: SongList) -> Vec<String> {
        let songs = self.library.library.search_in(list, "", NOW);
        songs.iter().map(|song| song.title.clone()).collect()
    }

    /// The files at which the history is shown.
    fn sung_at(&self) -> Vec<PathBuf> {
        let songs = self.library.library.search_in(SongList::Lately, "", NOW);
        songs.iter().map(|song| song.path.clone()).collect()
    }

    fn names(&self) -> Vec<&str> {
        self.library.library.singers("", NOW.seconds)
    }

    /// The history as it is on the disk: when, who, for how long and with which score.
    fn history(&self) -> Vec<(i64, Option<String>, u32, Option<u8>)> {
        self.library.library.flush();
        // The library has the file for itself, so this reads a copy.
        let copy = self.folder.path().join("copy");
        copy_folder(&self.folder.data(), &copy);
        let connection = Connection::open(copy.join("library.db")).unwrap();
        let sql = "SELECT sung_at, singer, seconds, score FROM history ORDER BY id";
        let mut rows = connection.prepare(sql).unwrap();
        let rows = rows.query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        });
        rows.unwrap().map(Result::unwrap).collect()
    }

    fn times(&self) -> Vec<i64> {
        self.history().into_iter().map(|(at, ..)| at).collect()
    }
}

fn with_key(key: i8) -> SongSettings {
    SongSettings {
        key,
        ..SongSettings::default()
    }
}

fn copy_folder(from: &Path, to: &Path) {
    let _ = fs::remove_dir_all(to);
    fs::create_dir_all(to).unwrap();
    for file in fs::read_dir(from).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), to.join(file.file_name())).unwrap();
    }
}

/// The folder that both have, and what is in it.
struct Shared(TestFolder);

impl Shared {
    fn new() -> Self {
        let folder = TestFolder::new();
        fs::write(folder.songs().join("Letter.txt"), "to somebody").unwrap();
        Self(folder)
    }

    fn path(&self) -> PathBuf {
        self.0.songs()
    }

    /// The files of ours.
    fn files(&self) -> Vec<String> {
        let letter = fs::read_to_string(self.path().join("Letter.txt")).unwrap();
        assert_eq!(letter, "to somebody");
        let names = fs::read_dir(self.path()).unwrap();
        let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.filter(|name| name != "Letter.txt").collect();
        names.sort();
        names
    }
}

#[test]
fn two_computers_get_what_the_other_one_has() {
    let shared = Shared::new();
    let (mut one, mut two) = (Computer::new(), Computer::new());
    one.like("Moon");
    let id = one.sing("Sun", "Ann", 300);
    one.library.library.set_heard(id, 90);
    one.library.library.set_score(id, 77);
    two.like("Rain");
    two.sing("Moon", "Bo", 200);
    two.sing("Rain", "Bo", 400);
    one.begin(&shared.path());
    two.begin(&shared.path());
    one.look(&shared.path());
    assert_eq!(shared.files().len(), 2);

    let all = [
        (200, Some("Bo".to_owned()), 0, None),
        (300, Some("Ann".to_owned()), 90, Some(77)),
        (400, Some("Bo".to_owned()), 0, None),
    ];
    for computer in [&one, &two] {
        assert_eq!(computer.list(SongList::Favourites), ["Moon", "Rain"]);
        assert_eq!(computer.list(SongList::Lately), ["Rain", "Sun", "Moon"]);
        assert_eq!(computer.names(), ["Bo", "Ann"]);
        assert_eq!(computer.history(), all);
        assert_eq!(computer.library.library.night().songs(), 3);
        let folder = computer.library.library.shared_folder();
        assert_eq!(folder, Some(shared.path().as_path()));
    }
    // Nothing is new, so nothing is written.
    let written = |name: &String| fs::metadata(shared.path().join(name)).unwrap().modified();
    let before: Vec<_> = shared
        .files()
        .iter()
        .map(|name| written(name).unwrap())
        .collect();
    two.look(&shared.path());
    let after: Vec<_> = shared
        .files()
        .iter()
        .map(|name| written(name).unwrap())
        .collect();
    assert_eq!(before, after);

    // What is sung next is the last one, and it is all there after a restart.
    one.sing("Moon", "Ann", 500);
    let one = one.reopen();
    assert_eq!(one.times(), [200, 300, 400, 500]);
    assert_eq!(one.list(SongList::Lately), ["Moon", "Rain", "Sun"]);
    assert!(one.library.library.shared_folder().is_some());
}

#[test]
fn what_is_taken_away_goes_from_the_other_one_too() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.like("Moon");
    one.like("Sun");
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    let song = two.song("Rain");
    let entry = two.library.library.add_for(&song, "Ann");
    assert_eq!(two.names(), ["Ann"]);

    one.like("Moon");
    one.library.library.clear_history();
    one.sing("Sun", "Bo", 200);
    one.library.library.forget_singer("Ann");
    one.look(&shared.path());
    two.look(&shared.path());
    assert_eq!(two.list(SongList::Favourites), ["Sun"]);
    assert_eq!(two.times(), [200]);
    assert_eq!(two.names(), ["Bo"]);
    // Otherwise the next song brings the name back.
    let queue = two.library.library.queue().entries();
    assert_eq!((queue[0].id, &queue[0].singer), (entry, &None));
    assert_eq!(
        two.reopen().library.library.queue().entries()[0].singer,
        None
    );
    // The name is not in any file of ours any more, packed or not.
    one.look(&shared.path());
    for name in shared.files() {
        let bytes = fs::read(shared.path().join(name)).unwrap();
        let mut text = String::new();
        let mut unpacked = flate2::read::GzDecoder::new(bytes.as_slice());
        std::io::Read::read_to_string(&mut unpacked, &mut text).unwrap();
        assert!(text.contains("Bo") && !text.contains("Ann"));
    }
}

/// An older version took the two for two names.
#[test]
fn of_two_ways_to_write_a_name_one_stays_in_the_queue_too() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Mali\u{202e}", 100);
    one.sing("Sun", "Mali", 200);
    one.sing("Rain", "\u{2800}", 300);
    let sql = "INSERT INTO queue (path, singer, is_placed) VALUES ('/a', 'Mali\u{202e}', 0),
        ('/b', '\u{2800}', 0)";
    let mut one = one.reopen_with(sql);
    one.begin(&shared.path());
    assert_eq!(one.names(), ["\u{2800}", "Mali"]);
    let singers = one.history().into_iter().map(|(_, singer, ..)| singer);
    let expected = ["Mali", "Mali", "\u{2800}"].map(|name| Some(name.to_owned()));
    assert_eq!(singers.collect::<Vec<_>>(), expected);
    let queue = one.library.library.queue().entries().iter();
    let singers: Vec<_> = queue.map(|entry| entry.singer.as_deref()).collect();
    assert_eq!(singers, [Some("Mali"), Some("\u{2800}")]);
    assert_eq!(Computer::sharing(&shared.path()).names(), ["Mali"]);
}

#[test]
fn a_name_with_two_ways_to_write_it_is_one_singer_and_does_not_come_back_from_the_queue() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Mali\u{202e}", 100);
    one.sing("Sun", "Mali", 200);
    let sql = "INSERT INTO queue (path, singer, is_placed) VALUES ('/a', 'Mali\u{202e}', 0),
        ('/b', 'Mali', 0), ('/c', 'Bo', 0)";
    let mut one = one.reopen_with(sql);
    let library = &mut one.library.library;
    library.edit_queue(|queue| queue.set_takes_turns(true));
    one.begin(&shared.path());
    let waiting = |one: &Computer| {
        let queue = one.library.library.queue().entries().iter();
        let entries = queue.map(|entry| (entry.path.clone(), entry.singer.clone()));
        entries.collect::<Vec<_>>()
    };
    let expected = |mali: Option<&str>| {
        let songs = [("/a", mali), ("/c", Some("Bo")), ("/b", mali)];
        songs.map(|(path, singer)| (PathBuf::from(path), singer.map(str::to_owned)))
    };
    assert_eq!(waiting(&one), expected(Some("Mali")));
    let mut one = one.reopen();
    assert_eq!(waiting(&one), expected(Some("Mali")));

    let mut two = Computer::sharing(&shared.path());
    two.library.library.forget_singer("Mali");
    two.look(&shared.path());
    one.look(&shared.path());
    assert_eq!(waiting(&one), expected(None));
    let (_, singer) = waiting(&one).remove(0);
    let song = one.song("Rain");
    one.library.library.add_sung(&song, singer.as_deref(), 300);
    one.look(&shared.path());
    two.look(&shared.path());
    for computer in [&one, &two] {
        assert!(computer.names().is_empty());
    }
}

#[test]
fn the_question_says_how_much_comes_in_and_changes_nothing() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.like("Moon");
    one.like("Sun");
    one.sing("Moon", "Ann", 100);
    one.sing("Moon", "Bo", 200);
    one.begin(&shared.path());
    let mut two = Computer::new();
    two.like("Sun");
    two.sing("Moon", "ann", 100);
    let found = look(&shared.path(), &[]).unwrap();
    let brings = found.brings(two.library.library.back_up()).unwrap();
    let expected = SyncContents {
        favourites: 1,
        sung: 1,
        names: 1,
    };
    assert_eq!(brings, expected);
    two.settle();
    assert_eq!(two.list(SongList::Favourites), ["Sun"]);
    assert_eq!(two.library.library.shared_folder(), None);
    assert_eq!(shared.files().len(), 1);
}

#[test]
fn without_a_folder_nothing_is_shared() {
    let mut one = Computer::new();
    one.like("Moon");
    one.library.library.clear_history();
    let result = one.library.library.share(Default::default()).wait();
    assert!(matches!(result, Err(SyncFailure::NotSaved)));
    // It says so by not answering.
    assert!(one.library.library.stop_sharing().recv().is_err());
    one.settle();
    assert_eq!(one.library.library.shared_folder(), None);
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
}

#[test]
fn a_song_that_comes_later_finds_what_came_in_for_it() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.like("Moon");
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    // The library stays open from here on.
    let folder = TestFolder::new();
    let mut two = Computer::open(folder);
    two.begin(&shared.path());
    assert!(two.library.library.has_favourites() && two.library.library.has_history());
    two.folder.write_song("Moon", "Moon");
    two.library.library.add_folder(&two.folder.songs());
    two.library.wait_for_scan();
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
    assert_eq!(two.list(SongList::Lately), ["Moon"]);
    // That it is here now is no news for the others.
    two.look(&shared.path());
    one.look(&shared.path());
    assert_eq!(one.times(), [100]);
}

#[test]
fn settings_go_along_and_another_encoding_reads_the_song_again() {
    let shared = Shared::new();
    let (mut one, mut two) = (Computer::new(), Computer::new());
    let settings = SongSettings {
        key: 3,
        encoding: Some("utf-8".into()),
        ..SongSettings::default()
    };
    let song = one.song("Moon");
    one.library
        .library
        .set_song_settings(&song, settings.clone());
    one.begin(&shared.path());
    two.begin(&shared.path());
    let song = two.song("Moon");
    assert_eq!(two.library.library.song_settings(&song), settings);
    two.library
        .wait_until(|library| !library.search("Moon (utf-8)").is_empty());
}

#[test]
fn of_two_copies_of_a_song_both_have_what_was_chosen_last() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.folder.write_song("Moon again", "Moon");
    one.library.scan();
    let [first, second] = ["Moon", "Moon again"].map(|title| one.song(title));
    let key = |key| SongSettings {
        key,
        ..SongSettings::default()
    };
    let library = &mut one.library.library;
    library.set_song_settings(&first, key(1));
    library.set_song_settings(&second, key(2));
    library.toggle_favourite(&first);
    library.toggle_favourite(&second);
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    // The name of the other file goes first.
    assert_eq!(two.library.library.song_settings(&two.song("Moon")), key(2));

    one.library.library.set_song_settings(&second, key(5));
    // The other copy is still a favourite.
    one.library.library.toggle_favourite(&first);
    one.look(&shared.path());
    two.look(&shared.path());
    for song in [&first, &second] {
        assert_eq!(one.library.library.song_settings(song), key(5));
    }
    assert_eq!(two.library.library.song_settings(&two.song("Moon")), key(5));
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
    one.library.library.toggle_favourite(&second);
    one.look(&shared.path());
    two.look(&shared.path());
    assert!(two.list(SongList::Favourites).is_empty());
}

#[test]
fn what_the_user_does_while_something_comes_in_stays() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Ann", 100);
    one.sing("Rain", "Ann", 900);
    one.begin(&shared.path());
    let mut two = Computer::new();
    two.sing("Sun", "Bo", 500);
    let found = look(&shared.path(), &[]).unwrap();
    let together = two
        .library
        .library
        .begin_to_share(&shared.path(), found)
        .wait();
    // It is on the disk, and the interface does not have it yet.
    assert_eq!(two.list(SongList::Lately), ["Sun"]);
    let id = two.sing("Moon", "Bo", 600);
    two.library.library.set_heard(id, 42);
    two.like("Rain");
    two.write(together);
    assert_eq!(two.times(), [100, 500, 900, 600]);
    assert_eq!(two.list(SongList::Lately), ["Moon", "Rain", "Sun"]);
    assert_eq!(two.list(SongList::Favourites), ["Rain"]);
    assert!(two.history().contains(&(600, Some("Bo".into()), 42, None)));
}

#[test]
fn a_name_that_is_deleted_elsewhere_leaves_the_saved_queue_in_the_same_step() {
    // Who was named last also sings the songs that are added next.
    for (names, queue, next) in [
        (["Bo", "Ann"], [Some("Bo"), None], None),
        (["Ann", "Bo"], [None, Some("Bo")], Some("Bo")),
    ] {
        let shared = Shared::new();
        let mut one = Computer::sharing(&shared.path());
        let mut two = Computer::sharing(&shared.path());
        for (title, name) in ["Moon", "Sun"].into_iter().zip(names) {
            let song = two.song(title);
            let id = two.library.library.edit_queue(|queue| queue.add(&song));
            two.library.library.name_singer(id, name, 300);
        }
        two.look(&shared.path());
        one.look(&shared.path());
        one.library.library.forget_singer("Ann");
        one.look(&shared.path());
        // The app ends before its window hears of anything.
        two.take_in_unseen(&shared.path());
        let two = two.reopen();
        assert_eq!(two.names(), ["Bo"]);
        assert_eq!(two.queue_singers(), queue);
        assert_eq!(two.library.library.queue().singer(), next);
    }
}

/// Two computers wrote it in two ways. The app ends before its window hears that they are one name.
#[test]
fn the_saved_queue_takes_the_way_to_write_a_name_that_stays() {
    let shared = Shared::new();
    let one = Computer::sharing(&shared.path());
    let mut one = one.reopen_with(
        "INSERT INTO singers VALUES ('Ann', 100), ('ann', 200);
         INSERT INTO queue (path, singer, is_placed) VALUES ('/a', 'ann', 0), ('/b', 'Ann', 0);
         INSERT INTO settings VALUES ('queue_singer', 'ann');",
    );
    one.take_in_unseen(&shared.path());
    let one = one.reopen();
    assert_eq!(one.names(), ["Ann"]);
    assert_eq!(one.queue_singers(), [Some("Ann"), Some("Ann")]);
    assert_eq!(one.library.library.queue().singer(), Some("Ann"));
}

/// The app ends before its window hears that the name is deleted.
#[test]
fn a_deleted_name_leaves_the_saved_queue_in_every_way_to_write_it() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    one.sing("Moon", "Ann", 100);
    one.look(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    // Nobody sees anything in the last two, so they are not shared and nobody else can delete them.
    let mut one = one.reopen_with(
        "INSERT INTO singers VALUES ('\u{2800}', 100);
         INSERT INTO queue (path, singer, is_placed) VALUES ('/a', 'ann', 0), ('/b', ' ANN', 0),
             ('/c', 'Cat', 0), ('/d', '\u{2800}', 0), ('/e', '\u{3164}', 0);
         INSERT INTO settings VALUES ('queue_singer', 'ann');",
    );
    two.library.library.forget_singer("Ann");
    two.look(&shared.path());
    one.take_in_unseen(&shared.path());
    let one = one.reopen();
    assert_eq!(one.names(), ["\u{2800}"]);
    let others = [Some("Cat"), Some("\u{2800}"), Some("\u{3164}")];
    assert_eq!(
        one.queue_singers(),
        [[None; 2].as_slice(), &others].concat()
    );
    assert_eq!(one.library.library.queue().singer(), None);
}

#[test]
fn what_comes_in_while_a_song_starts_goes_before_it() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    two.sing("Moon", "Bo", 500);
    for at in [900, 910, 920] {
        one.sing("Sun", "Ann", at);
    }
    one.look(&shared.path());
    two.take_in_unseen(&shared.path());
    two.sing("Rain", "Bo", 1000);
    two.settle();
    assert_eq!(two.times(), [500, 900, 910, 920, 1000]);
    // The next ones go behind it.
    one.sing("Sun", "Ann", 1100);
    one.look(&shared.path());
    two.look(&shared.path());
    two.sing("Rain", "Bo", 1200);
    assert_eq!(two.times(), [500, 900, 910, 920, 1000, 1100, 1200]);
}

#[test]
fn a_history_that_is_cleared_while_something_comes_in_keeps_that() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    let mut two = Computer::new();
    two.sing("Sun", "Bo", 500);
    two.begin(&shared.path());
    one.look(&shared.path());
    one.sing("Rain", "Ann", 900);
    one.look(&shared.path());

    let together = two
        .library
        .library
        .share(look(&shared.path(), &[]).unwrap())
        .wait();
    two.library.library.clear_history();
    two.write(together);
    assert_eq!(two.times(), [900]);
    assert_eq!(two.list(SongList::Lately), ["Rain"]);
    two.look(&shared.path());
    one.look(&shared.path());
    assert_eq!(one.times(), [900]);
    // Now it is on the screen, and goes too.
    two.library.library.clear_history();
    two.look(&shared.path());
    one.look(&shared.path());
    assert!(one.times().is_empty() && !one.library.library.has_history());
}

#[test]
fn stopping_takes_only_the_file_of_this_computer() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.like("Moon");
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    two.library
        .library
        .stop_sharing()
        .recv()
        .unwrap()
        .remove()
        .unwrap();
    two.settle();
    assert_eq!(two.library.library.shared_folder(), None);
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
    assert_eq!(shared.files().len(), 1);
    // What is taken away now is of no interest to the other one, and comes back with the folder.
    two.like("Moon");
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    let mut two = two.reopen();
    assert_eq!(two.library.library.shared_folder(), None);
    two.begin(&shared.path());
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
}

#[test]
fn deleting_everything_ends_it_on_every_computer() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.like("Moon");
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    let mut three = Computer::sharing(&shared.path());
    let last = |computer: &Computer| computer.library.library.share(Default::default()).wait();
    let Ok(Synced::Together(late)) = last(&two) else {
        panic!("it shares the folder");
    };

    delete_everything(&shared.path(), &["Qaraoke".to_owned()]).unwrap();
    one.library
        .library
        .stop_sharing()
        .recv()
        .unwrap()
        .remove()
        .unwrap();
    one.settle();
    let notice = shared.files();
    assert!(notice.len() == 1 && notice[0].starts_with("Qaraoke deleted "));
    // This one was open, and writes nothing at its end.
    late.write(Vec::new()).unwrap();
    assert_eq!(shared.files(), notice);
    // A service sends another file late.
    let file = shared.path().join("Qaraoke 0000000a.sync");
    fs::write(file, "late").unwrap();

    for computer in [&mut two, &mut three] {
        let found = look(&shared.path(), &[]).unwrap();
        assert_eq!(found.troubles, [SyncTrouble::Broken]);
        match computer.library.library.share(found).wait() {
            Ok(Synced::Ended(left)) => left.remove().unwrap(),
            other => panic!("{other:?}"),
        }
        computer.settle();
        assert_eq!(computer.library.library.shared_folder(), None);
        assert_eq!(computer.list(SongList::Favourites), ["Moon"]);
    }
    // Whoever chooses the folder once more knows of the notice.
    one.begin(&shared.path());
    one.look(&shared.path());
    assert_eq!(shared.files().len(), 3);
}

#[test]
fn a_copied_computer_gets_a_file_of_its_own() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.like("Moon");
    one.begin(&shared.path());
    let file = shared.files();
    // Everything of the first one, with the songs in another place.
    let mut one = one.reopen();
    one.library.library.flush();
    let folder = TestFolder::new();
    copy_folder(&one.folder.data(), &folder.data());
    let mut copy = Computer::open(folder);
    copy.library.library.remove_folder(&one.folder.songs());
    for title in ["Moon", "Sun", "Rain"] {
        copy.folder.write_song(title, title);
    }
    copy.library.library.add_folder(&copy.folder.songs());
    copy.library.wait_for_scan();

    one.like("Sun");
    copy.like("Rain");
    one.look(&shared.path());
    copy.look(&shared.path());
    // Its own file has all of the one that it left.
    assert!(shared.files().len() == 1 && shared.files() != file);
    one.look(&shared.path());
    assert_eq!(shared.files().len(), 2);
    copy.look(&shared.path());
    for computer in [&one, &copy] {
        assert_eq!(computer.list(SongList::Favourites), ["Moon", "Rain", "Sun"]);
    }
}

#[test]
fn a_file_that_is_no_good_takes_nothing_away() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.like("Moon");
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    let own = shared.files();
    for name in &own {
        let path = shared.path().join(name);
        let bytes = fs::read(&path).unwrap();
        fs::write(path, &bytes[..bytes.len() / 2]).unwrap();
    }
    let found = look(&shared.path(), &[]).unwrap();
    assert_eq!(found.troubles, [SyncTrouble::Broken; 2]);
    let together = two.library.library.share(found).wait();
    two.write(together);
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
    assert_eq!(two.times(), [100]);
    // Its own one is whole again.
    assert_eq!(
        look(&shared.path(), &[]).unwrap().troubles,
        [SyncTrouble::Broken]
    );
}

#[test]
fn a_folder_that_went_away_is_the_reason() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    one.like("Moon");
    let together = one
        .library
        .library
        .share(look(&shared.path(), &[]).unwrap());
    let Ok(Synced::Together(file)) = together.wait() else {
        panic!("nothing to write");
    };
    fs::remove_dir_all(shared.path()).unwrap();
    assert_eq!(file.write(Vec::new()), Err(SyncFailure::Folder));
    assert_eq!(
        delete_everything(&shared.path(), &[]),
        Err(SyncFailure::Folder)
    );
}

#[test]
fn a_favourite_that_nobody_looked_into_can_go_while_a_folder_is_shared() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    one.like("Gone");
    one.like("Moon");
    one.like("Gone");
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
}

#[test]
fn what_is_kept_for_a_file_that_is_gone_goes_to_the_copy_that_is_left() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.folder.write_song("Moon again", "Moon");
    one.library.scan();
    let [gone, left] = ["Moon", "Moon again"].map(|title| one.song(title));
    let settings = SongSettings {
        key: 4,
        ..SongSettings::default()
    };
    one.library
        .library
        .set_song_settings(&gone, settings.clone());
    one.library.library.mark_made_here(&gone);
    fs::remove_file(&gone).unwrap();
    one.library.scan();
    one.begin(&shared.path());
    assert_eq!(one.library.library.song_settings(&left), settings);
    let one = one.reopen();
    assert_eq!(one.library.library.song_settings(&left), settings);
    // Only the copy that is left has something on the disk.
    let copy = one.folder.path().join("copy");
    copy_folder(&one.folder.data(), &copy);
    let connection = Connection::open(copy.join("library.db")).unwrap();
    for table in ["song_settings", "made_here"] {
        let sql = format!("SELECT path FROM {table}");
        let mut rows = connection.prepare(&sql).unwrap();
        let paths = rows.query_map([], |row| row.get::<_, String>(0)).unwrap();
        let paths: Vec<_> = paths.map(Result::unwrap).collect();
        assert_eq!(paths, [left.to_str().unwrap()], "{table}");
    }
}

#[test]
fn an_entry_goes_between_two_from_before_there_was_room() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Sun", "Ann", 500);
    one.begin(&shared.path());
    let mut two = Computer::new();
    two.sing("Moon", "Bo", 100);
    two.sing("Rain", "Bo", 900);
    // As older versions numbered them.
    let mut two = two.reopen_with("UPDATE history SET id = id / 4294967296");
    two.begin(&shared.path());
    assert_eq!(two.times(), [100, 500, 900]);
}

#[test]
fn a_song_is_looked_at_again_only_for_another_encoding() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    let song = one.song("Moon");
    let settings = SongSettings {
        key: 2,
        ..SongSettings::default()
    };
    one.library
        .library
        .set_song_settings(&song, settings.clone());
    one.look(&shared.path());
    let scans = two.reader.scans();
    two.look(&shared.path());
    let song = two.song("Moon");
    assert_eq!(two.library.library.song_settings(&song), settings);
    two.library.scan();
    // Only the one of just now.
    assert_eq!(two.reader.scans(), scans + 1);
}

#[test]
fn an_entry_stays_one_when_its_song_is_edited() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Ann", 100);
    one.sing("Moon", "Ann", 200);
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    for words in ["better", "right"] {
        one.edit("Moon", words);
        one.look(&shared.path());
        two.look(&shared.path());
        assert_eq!((one.times(), two.times()), (vec![100, 200], vec![100, 200]));
    }
    assert_eq!(one.library.library.night().songs(), 2);
    // The other one gets the better file later.
    two.edit("Moon", "right");
    for _ in 0..2 {
        two.look(&shared.path());
        one.look(&shared.path());
    }
    // It is still the same entry for somebody who stops and begins again.
    one.stop().remove().unwrap();
    one.edit("Moon", "once more");
    one.begin(&shared.path());
    two.look(&shared.path());
    for computer in [&one, &two] {
        assert_eq!(computer.times(), [100, 200]);
        assert_eq!(computer.list(SongList::Lately), ["Moon"]);
    }
    let one = one.reopen();
    assert_eq!(one.library.library.night().songs(), 2);
}

#[test]
fn a_backup_from_before_an_edit_brings_no_entry_twice() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    let backup = one.back_up();
    one.edit("Moon", "better");
    let mut one = one.bring_back(backup);
    one.look(&shared.path());
    assert_eq!(one.times(), [100]);
    assert_eq!(one.list(SongList::Lately), ["Moon"]);
}

/// One that shares the folder, and has settings for Moon from before that. Nobody read its songs yet, as after the update to
/// this version.
fn with_old_settings(settings: SongSettings, shared: &Path) -> Computer {
    let mut computer = Computer::new();
    let song = computer.song("Moon");
    computer.library.library.set_song_settings(&song, settings);
    let sql = "DELETE FROM digests; UPDATE scanned SET fingerprint = ''";
    let mut computer = computer.reopen_with(sql);
    computer.begin(shared);
    computer
}

/// One that shares the folder and chose another key for Moon.
fn with_new_key(key: i8, shared: &Path) -> Computer {
    let mut computer = Computer::sharing(shared);
    computer.set_key("Moon", key);
    computer.look(shared);
    computer
}

#[test]
fn settings_from_before_never_undo_newer_ones() {
    let shared = Shared::new();
    let mut one = with_new_key(7, &shared.path());
    let old = SongSettings {
        encoding: Some("utf-8".into()),
        ..with_key(1)
    };
    let mut two = with_old_settings(old, &shared.path());
    assert_eq!(two.key("Moon"), 1);
    two.library.scan();
    assert_eq!(two.key("Moon"), 7);
    // It was read with the encoding of before.
    two.library
        .wait_until(|library| library.search("Moon (utf-8)").is_empty());
    two.look(&shared.path());
    one.look(&shared.path());
    assert_eq!((one.key("Moon"), two.key("Moon")), (7, 7));
    assert_eq!(two.reopen().key("Moon"), 7);
}

#[test]
fn what_was_chosen_after_joining_wins_when_the_song_is_read() {
    let shared = Shared::new();
    let mut one = with_new_key(7, &shared.path());
    let mut two = with_old_settings(with_key(1), &shared.path());
    two.set_key("Moon", 5);
    two.library.scan();
    assert_eq!(two.key("Moon"), 5);
    two.look(&shared.path());
    one.look(&shared.path());
    assert_eq!((one.key("Moon"), two.key("Moon")), (5, 5));
}

/// The song is read, and the interface does not know it yet.
#[test]
fn a_choice_in_the_moment_when_newer_settings_come_in_stays() {
    for (title, keys) in [("Moon", (5, 0)), ("Rain", (7, 5))] {
        let shared = Shared::new();
        let _one = with_new_key(7, &shared.path());
        let mut two = with_old_settings(with_key(1), &shared.path());
        two.library.library.scan();
        two.library.library.wait_for_looks();
        two.set_key(title, 5);
        two.settle();
        assert_eq!((two.key("Moon"), two.key("Rain")), keys);
        let two = two.reopen();
        assert_eq!((two.key("Moon"), two.key("Rain")), keys);
    }
}

#[test]
fn settings_from_before_that_nobody_else_has_go_along() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    let mut two = with_old_settings(with_key(1), &shared.path());
    two.library.scan();
    two.look(&shared.path());
    one.look(&shared.path());
    assert_eq!((one.key("Moon"), two.key("Moon")), (1, 1));
}

#[test]
fn without_a_folder_what_is_here_stays_when_a_song_is_read() {
    let shared = Shared::new();
    let _one = with_new_key(7, &shared.path());
    let mut two = with_old_settings(with_key(1), &shared.path());
    two.stop().remove().unwrap();
    two.library.scan();
    assert_eq!(two.key("Moon"), 1);
}

/// A file with so many writes, as somebody could make it.
fn flood(shared: &Path, id: u32, writes: u32) {
    let writes: Vec<_> = (0..writes).map(|mark| (1, id, mark)).collect();
    let file = serde_json::json!({"about": [], "format": 1, "writes": writes, "songs": [], "favourites": [],
        "settings": [], "names": [], "gone_names": [], "history": [], "cleared": []});
    let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    serde_json::to_writer(&mut packed, &file).unwrap();
    let path = shared.join(format!("Qaraoke {id:08x}.sync"));
    fs::write(path, packed.finish().unwrap()).unwrap();
}

#[test]
fn one_file_that_is_too_much_stops_neither_this_computer_nor_the_others() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    two.like("Sun");
    two.look(&shared.path());
    // The first one is more than one file may bring. The other two fit, but not both.
    flood(&shared.path(), 0xa1, 299_999);
    assert_eq!(one.look(&shared.path()), [SyncTrouble::TooLarge]);
    flood(&shared.path(), 0xa2, 180_000);
    flood(&shared.path(), 0xa3, 180_000);
    assert_eq!(one.look(&shared.path()), [SyncTrouble::TooLarge; 2]);
    assert_eq!(one.list(SongList::Favourites), ["Sun"]);

    // What happens later goes along, in both directions, also after a restart.
    one.like("Moon");
    two.like("Rain");
    let mut one = one.reopen();
    one.library.library.flush();
    two.look(&shared.path());
    one.look(&shared.path());
    two.look(&shared.path());
    for computer in [&one, &two] {
        assert_eq!(computer.list(SongList::Favourites), ["Moon", "Rain", "Sun"]);
    }
    // The question counts only what would come in.
    let found = look(&shared.path(), &[]).unwrap();
    let brings = found.brings(Computer::new().library.library.back_up());
    assert_eq!(brings.unwrap().favourites, 3);
}

#[test]
fn a_file_that_could_not_be_deleted_is_remembered_until_it_is_gone() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    let file = shared.files().remove(0);
    // Nobody can delete this one as a file.
    let stuck = shared.path().join(file.replace(".sync", " 2.sync"));
    fs::create_dir(&stuck).unwrap();
    assert_eq!(one.stop().remove(), Err(SyncFailure::Folder));
    for _ in 0..2 {
        one = one.reopen();
        assert_eq!(one.library.library.shared_folder(), None);
        let left = one.library.library.take_left().remove(0);
        assert_eq!(left.remove(), Err(SyncFailure::Folder));
    }
    let mut one = one.reopen();
    fs::remove_dir(stuck).unwrap();
    fs::write(shared.path().join(file), "back from the service").unwrap();
    let left = one.library.library.take_left();
    assert_eq!(left.len(), 1);
    left.into_iter().for_each(|left| left.remove().unwrap());
    assert!(shared.files().is_empty());
    one.settle();
    assert!(one.reopen().library.library.take_left().is_empty());
}

/// One that shares the folder, and edited Moon after it was sung.
fn with_edited_moon(shared: &Path) -> Computer {
    let mut computer = Computer::new();
    computer.sing("Moon", "Ann", 100);
    computer.begin(shared);
    computer.edit("Moon", "better");
    computer.look(shared);
    computer
}

#[test]
fn a_new_computer_that_begins_from_a_backup_of_an_edited_song_has_no_entry_twice() {
    for comes_first in [true, false] {
        let shared = Shared::new();
        let mut one = with_edited_moon(&shared.path());
        one.sing("Moon", "Ann", 200);
        let mut two = Computer::without_songs().bring_back(one.back_up());
        if comes_first {
            two.get_moon("better");
        }
        two.begin(&shared.path());
        if !comes_first {
            two.get_moon("better");
        }
        for _ in 0..2 {
            one.look(&shared.path());
            two.look(&shared.path());
        }
        for computer in [&one, &two] {
            assert_eq!(computer.times(), [100, 200], "{comes_first}");
            assert_eq!(computer.list(SongList::Lately), ["Moon"]);
        }
    }
}

#[test]
fn a_backup_from_between_two_edits_brings_no_entry_twice() {
    let shared = Shared::new();
    let mut one = with_edited_moon(&shared.path());
    let backup = one.back_up();
    one.edit("Moon", "right");
    let mut one = one.bring_back(backup);
    for _ in 0..2 {
        assert_eq!(one.times(), [100]);
        assert_eq!(one.list(SongList::Lately), ["Moon"]);
        one.look(&shared.path());
    }
}

#[test]
fn whoever_joins_after_an_edit_sees_the_entries_at_the_song() {
    for comes_first in [true, false] {
        let shared = Shared::new();
        let mut one = with_edited_moon(&shared.path());
        let mut two = Computer::without_songs();
        if comes_first {
            two.get_moon("better");
        }
        two.begin(&shared.path());
        if !comes_first {
            two.get_moon("better");
        }
        assert_eq!(two.list(SongList::Lately), ["Moon"], "{comes_first}");
        two.look(&shared.path());
        one.look(&shared.path());
        assert_eq!((one.times(), two.times()), (vec![100], vec![100]));
    }
}

/// Two that have key 2 for Moon.
fn with_the_same_key(shared: &Path) -> [Computer; 2] {
    let one = with_new_key(2, shared);
    [one, Computer::sharing(shared)]
}

#[test]
fn a_setting_that_only_moved_along_gives_way_to_a_choice() {
    for looks_first in [true, false] {
        // Without a rule, the one with the higher number wins, and that number is random.
        for _ in 0..5 {
            let shared = Shared::new();
            let [mut one, mut two] = with_the_same_key(&shared.path());
            one.edit("Moon", "better");
            one.set_key("Moon", 5);
            one.look(&shared.path());
            if looks_first {
                two.look(&shared.path());
            }
            two.edit("Moon", "better");
            if looks_first {
                assert_eq!(two.key("Moon"), 5);
            }
            two.look(&shared.path());
            one.look(&shared.path());
            let keys = (one.key("Moon"), two.key("Moon"));
            assert_eq!(keys, (5, 5), "{looks_first}");
            assert_eq!(two.reopen().key("Moon"), 5);
        }
    }
}

#[test]
fn of_two_settings_that_moved_along_the_later_choice_wins() {
    for looks_first in [true, false] {
        for _ in 0..5 {
            let shared = Shared::new();
            let [mut one, mut two] = with_the_same_key(&shared.path());
            // The first one did not see this when it edits the song.
            two.set_key("Moon", 7);
            let late = look(&shared.path(), &[]).unwrap();
            two.look(&shared.path());
            one.edit("Moon", "better");
            let together = one.library.library.share(late).wait();
            one.write(together);
            if looks_first {
                two.look(&shared.path());
            }
            two.edit("Moon", "better");
            assert_eq!(two.key("Moon"), 7, "{looks_first}");
            two.look(&shared.path());
            one.look(&shared.path());
            let keys = (one.key("Moon"), two.key("Moon"));
            assert_eq!(keys, (7, 7), "{looks_first}");
        }
    }
}

#[test]
fn a_backup_makes_no_old_setting_a_new_one() {
    let shared = Shared::new();
    let mut one = with_new_key(7, &shared.path());
    // The drive with the songs is away while it joins.
    let two = with_old_settings(with_key(1), &shared.path());
    let backup = two.back_up();
    let mut two = two.bring_back(backup);
    two.library.scan();
    assert_eq!(two.key("Moon"), 7);
    two.look(&shared.path());
    one.look(&shared.path());
    assert_eq!((one.key("Moon"), two.key("Moon")), (7, 7));
}

#[test]
fn a_file_on_a_drive_that_is_away_is_not_forgotten() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    let away = shared.0.path().join("away");
    fs::rename(shared.path(), &away).unwrap();
    // The system keeps the place of the drive.
    fs::create_dir(shared.path()).unwrap();
    assert_eq!(one.stop().remove(), Err(SyncFailure::Folder));
    let mut one = one.reopen();
    let left = one.library.library.take_left().remove(0);
    assert_eq!(left.remove(), Err(SyncFailure::Folder));
    let mut one = one.reopen();
    fs::remove_dir(shared.path()).unwrap();
    fs::rename(away, shared.path()).unwrap();
    let left = one.library.library.take_left().remove(0);
    left.remove().unwrap();
    assert!(shared.files().is_empty());
    one.settle();
    assert!(one.reopen().library.library.take_left().is_empty());
}

#[test]
fn a_file_that_somebody_lets_be_is_not_tried_again() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    drop(one.stop());
    let mut one = one.reopen();
    one.library.library.forget_left();
    assert!(one.library.library.take_left().is_empty());
    let mut one = one.reopen();
    assert!(one.library.library.take_left().is_empty());
    assert_eq!(shared.files().len(), 1);
}

/// As after the update to this version, with a drive that is away while the computer joins.
#[test]
fn an_entry_of_a_song_that_was_read_late_is_the_one_that_the_others_know() {
    let shared = Shared::new();
    let mut one = with_edited_moon(&shared.path());
    let mut two = Computer::new();
    two.sing("Moon", "Ann", 100);
    two.edit("Moon", "better");
    let sql =
        "DELETE FROM digests; UPDATE scanned SET fingerprint = ''; UPDATE history SET song = NULL";
    let mut two = two.reopen_with(sql);
    two.begin(&shared.path());
    two.library.scan();
    for _ in 0..2 {
        two.look(&shared.path());
        one.look(&shared.path());
        assert_eq!((one.times(), two.times()), (vec![100], vec![100]));
    }
}

#[test]
fn a_choice_that_was_seen_stays_when_the_song_is_edited_and_the_sharing_ends() {
    let shared = Shared::new();
    let [_one, mut two] = with_the_same_key(&shared.path());
    two.stop().remove().unwrap();
    two.edit("Moon", "better");
    assert_eq!(two.key("Moon"), 2);
    two.set_key("Moon", 3);
    two.begin(&shared.path());
    assert_eq!(two.reopen().key("Moon"), 3);
}

impl Computer {
    /// Somebody gives the files of songs other names, all at once. Each pair has the name of before and the one of now.
    fn rename(&mut self, names: &[(&str, &str)]) {
        self.rename_files(names);
        self.library.scan();
    }

    /// The same before anybody looks for it.
    fn rename_files(&self, names: &[(&str, &str)]) {
        let songs = self.folder.songs();
        let parts =
            |name: &str| ["song", "words"].map(|part| songs.join(name).with_extension(part));
        let files: Vec<_> = names
            .iter()
            .map(|(before, _)| parts(before).map(|part| fs::read(part).unwrap()))
            .collect();
        for (before, _) in names {
            for part in parts(before) {
                fs::remove_file(part).unwrap();
            }
        }
        for ((_, now), files) in names.iter().zip(files) {
            for (part, bytes) in parts(now).iter().zip(files) {
                fs::write(part, bytes).unwrap();
            }
        }
    }

    fn delete(&self, title: &str) {
        for part in ["song", "words"] {
            fs::remove_file(self.song(title).with_extension(part)).unwrap();
        }
    }

    fn keys<const N: usize>(&self, titles: [&str; N]) -> [i8; N] {
        titles.map(|title| self.key(title))
    }
}

/// Two that share these keys, each chosen after the one before it.
fn with_keys(shared: &Path, keys: &[(&str, i8)]) -> [Computer; 2] {
    let mut one = Computer::sharing(shared);
    for (title, key) in keys {
        one.set_key(title, *key);
        one.look(shared);
    }
    [one, Computer::sharing(shared)]
}

fn look_at_each_other(shared: &Path, [one, two]: [&mut Computer; 2]) {
    for _ in 0..2 {
        one.look(shared);
        two.look(shared);
    }
}

#[test]
fn songs_that_swap_their_names_keep_their_keys() {
    let shared = Shared::new();
    let [mut one, mut two] = with_keys(&shared.path(), &[("Moon", 2), ("Sun", 7)]);
    one.sing("Moon", "Ann", 100);
    let names = [("Moon", "Sun"), ("Sun", "Moon")];
    for moon_is_at in ["Sun", "Moon"] {
        one.rename(&names);
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        let expected = if moon_is_at == "Sun" { [7, 2] } else { [2, 7] };
        assert_eq!(one.keys(["Moon", "Sun"]), expected);
        assert_eq!(two.keys(["Moon", "Sun"]), [2, 7]);
        let title = |computer: &Computer| computer.list(SongList::Lately);
        assert_eq!(
            (title(&one), title(&two)),
            (vec!["Moon".into()], vec!["Moon".into()])
        );
    }
}

/// A backup in which these songs have a key.
fn backup_with_keys(keys: &[(&str, i8)]) -> Backup {
    let mut old = Computer::new();
    keys.iter()
        .for_each(|(title, key)| old.set_key(title, *key));
    old.back_up()
}

/// Until the next look, the library has the key of Moon at the name that Sun has now.
#[test]
fn a_key_from_a_backup_comes_to_a_song_that_just_got_the_name_of_another_one() {
    let only_sun: &[&[_]] = &[&[("Sun", 5)]];
    let twice: &[&[_]] = &[&[("Sun", 5)], &[("Sun", 5)]];
    let another_after_it: &[&[_]] = &[&[("Sun", 5)], &[("Rain", 4), ("Sun", 6)]];
    for (backups, rain) in [(only_sun, 0), (twice, 0), (another_after_it, 4)] {
        let shared = Shared::new();
        let [mut one, mut two] = with_keys(&shared.path(), &[("Moon", 2)]);
        one.rename(&[("Moon", "Sun"), ("Sun", "Moon")]);
        for keys in backups {
            one = one.bring_back(backup_with_keys(keys));
        }
        // Each is at its song already, also when the file is read again before the look.
        assert_eq!(one.keys(["Moon", "Sun", "Rain"]), [5, 2, rain]);
        let file = fs::File::options().write(true).open(one.song("Moon"));
        file.unwrap().set_modified(UNIX_EPOCH).unwrap();
        one.library.scan();
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        assert_eq!(one.keys(["Moon", "Sun", "Rain"]), [5, 2, rain]);
        assert_eq!(two.keys(["Moon", "Sun", "Rain"]), [2, 5, rain]);
    }
}

#[test]
fn a_key_from_a_backup_comes_to_its_song_while_the_drive_is_away() {
    let shared = Shared::new();
    let [mut one, _] = with_keys(&shared.path(), &[("Moon", 2)]);
    one.rename(&[("Moon", "Sun"), ("Sun", "Moon")]);
    let away = one.folder.path().join("away");
    fs::rename(one.folder.songs(), &away).unwrap();
    one.library.scan();
    let mut one = one.bring_back(backup_with_keys(&[("Sun", 5)]));
    fs::rename(&away, one.folder.songs()).unwrap();
    one.library.scan();
    one.look(&shared.path());
    assert_eq!(one.keys(["Moon", "Sun"]), [5, 2]);
}

#[test]
fn a_key_from_a_backup_waits_when_its_song_is_deleted_after_it_got_another_name() {
    for looks_before_a_scan in [false, true] {
        let shared = Shared::new();
        let [mut one, mut two] = with_keys(&shared.path(), &[("Moon", 2)]);
        one.rename(&[("Moon", "Sun"), ("Sun", "Moon")]);
        one.delete("Moon");
        one.library.scan();
        if looks_before_a_scan {
            one = one.reopen();
            one.look(&shared.path());
        }
        let mut one = one.bring_back(backup_with_keys(&[("Sun", 5)]));
        one.library.scan();
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        assert_eq!(one.key("Sun"), 2);
        assert_eq!(two.keys(["Moon", "Sun"]), [2, 5]);
    }
}

#[test]
fn a_key_that_is_here_stays_when_files_swap_their_names_before_a_backup() {
    for is_shared in [false, true] {
        let shared = Shared::new();
        let keys: &[_] = if is_shared {
            &[("Moon", 2), ("Sun", 7)]
        } else {
            &[("Moon", 2)]
        };
        let [mut one, mut two] = with_keys(&shared.path(), keys);
        one.rename(&[("Moon", "Sun"), ("Sun", "Moon")]);
        if !is_shared {
            // Sun has this name now.
            one.set_key("Moon", 7);
        }
        let mut one = one.bring_back(backup_with_keys(&[("Moon", 4), ("Sun", 5)]));
        one.library.scan();
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        assert_eq!(one.keys(["Moon", "Sun"]), [7, 2]);
        assert_eq!(two.keys(["Moon", "Sun"]), [2, 7]);
    }
}

/// A look before the first scan ends cannot tell that Moon was edited. Its key is from before the folder was shared, so it is
/// not newer than the one of the backup, and chance would choose between the two.
#[test]
fn the_key_of_an_edited_song_stays_when_a_backup_has_another_one() {
    let mut old = Computer::new();
    old.edit("Moon", "other words");
    old.set_key("Moon", 5);
    let backup = old.back_up();
    for _ in 0..8 {
        let shared = Shared::new();
        let mut one = Computer::new();
        one.set_key("Moon", 2);
        one.begin(&shared.path());
        one.edit("Moon", "other words");
        let mut one = one.bring_back(backup.clone());
        one.look(&shared.path());
        one.library.scan();
        one.look(&shared.path());
        assert_eq!(one.key("Moon"), 2);
    }
}

/// The backup puts each key at its song. When the names go back before the next look, no file has another song than at the last
/// one, so nobody edited anything.
#[test]
fn keys_stay_at_their_songs_when_names_go_back_after_a_backup() {
    let swap = [("Moon", "Sun"), ("Sun", "Moon")];
    for chosen in [[("Moon", 2), ("Sun", 7)], [("Sun", 7), ("Moon", 2)]] {
        for backup in [&[][..], &[("Moon", 4), ("Sun", 5)]] {
            for has_another_backup in [false, true] {
                let shared = Shared::new();
                let [mut one, mut two] = with_keys(&shared.path(), &chosen);
                one.rename(&swap);
                let mut one = one.bring_back(backup_with_keys(backup));
                assert_eq!(one.keys(["Moon", "Sun"]), [7, 2]);
                one.rename(&swap);
                if has_another_backup {
                    one = one.bring_back(backup_with_keys(backup));
                    assert_eq!(one.keys(["Moon", "Sun"]), [2, 7]);
                    one.library.scan();
                }
                look_at_each_other(&shared.path(), [&mut one, &mut two]);
                assert_eq!(one.keys(["Moon", "Sun"]), [2, 7]);
                assert_eq!(two.keys(["Moon", "Sun"]), [2, 7]);
            }
        }
    }
}

/// The key of Sun waits for it, and the copy has the one of Moon, as after a look. That is so also for a key that is not shared
/// yet. It was chosen for Moon, so it does not stay with the file when Sun is there again.
#[test]
fn a_copy_over_another_song_has_the_key_of_its_song_after_a_backup() {
    for is_shared in [true, false] {
        let shared = Shared::new();
        let [mut one, mut two] = with_keys(&shared.path(), &[("Moon", 2), ("Sun", 7)]);
        let parts = ["song", "words"];
        let sun = parts.map(|part| fs::read(one.song("Sun").with_extension(part)).unwrap());
        for part in parts {
            let [from, to] = ["Moon", "Sun"].map(|title| one.song(title).with_extension(part));
            fs::copy(from, to).unwrap();
        }
        one.library.scan();
        let key = if is_shared { 2 } else { 3 };
        if !is_shared {
            one.set_key("Moon", key);
        }
        let mut one = one.bring_back(backup_with_keys(&[]));
        assert_eq!(one.keys(["Moon", "Sun"]), [key, key]);
        if is_shared {
            one.library.scan();
            one.look(&shared.path());
            assert_eq!(one.keys(["Moon", "Sun"]), [key, key]);
        }
        for (part, bytes) in parts.iter().zip(sun) {
            fs::write(one.song("Sun").with_extension(part), bytes).unwrap();
        }
        one.library.scan();
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        assert_eq!(one.keys(["Moon", "Sun"]), [key, 7]);
        assert_eq!(two.keys(["Moon", "Sun"]), [key, 7]);
    }
}

#[test]
fn a_new_song_in_front_of_numbered_ones_takes_no_key() {
    let shared = Shared::new();
    let keys = [("Moon", 1), ("Rain", 2), ("Sun", 3)];
    let [mut one, mut two] = with_keys(&shared.path(), &keys);
    one.folder.write_song("New", "New");
    one.rename(&[
        ("New", "Moon"),
        ("Moon", "Rain"),
        ("Rain", "Sun"),
        ("Sun", "Tree"),
    ]);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.keys(["Moon", "Rain", "Sun", "Tree"]), [0, 1, 2, 3]);
    assert_eq!(two.keys(["Moon", "Rain", "Sun"]), [1, 2, 3]);
}

/// The other way round: the first one goes, and the song that gets its name was here before.
#[test]
fn songs_that_move_up_after_one_was_deleted_keep_their_keys() {
    let shared = Shared::new();
    // The one that goes has the last choice.
    let keys = [("Rain", 2), ("Sun", 3), ("Moon", 1)];
    let [mut one, mut two] = with_keys(&shared.path(), &keys);
    one.rename(&[("Moon", "gone"), ("Rain", "Moon"), ("Sun", "Rain")]);
    one.delete("gone");
    one.library.scan();
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.keys(["Moon", "Rain"]), [2, 3]);
    assert_eq!(two.keys(["Moon", "Rain", "Sun"]), [1, 2, 3]);
}

/// Nobody can tell that from an edit. So the entry is at the other song, but only until its own comes.
#[test]
fn an_entry_of_a_song_that_was_replaced_goes_to_its_own_song_when_that_comes() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    one.folder.write_song("Moon", "Star");
    one.library.scan();
    one.look(&shared.path());
    let mut two = Computer::without_songs();
    two.folder.write_song("Star", "Star");
    let songs = two.folder.songs();
    two.library.library.add_folder(&songs);
    two.library.wait_for_scan();
    two.begin(&shared.path());
    assert_eq!(two.list(SongList::Lately), ["Star"]);
    two.folder.write_song("Moon", "Moon");
    two.library.scan();
    two.look(&shared.path());
    assert_eq!(two.list(SongList::Lately), ["Moon"]);
    assert_eq!(two.times(), [100]);
}

#[test]
fn an_entry_of_an_edited_song_stays_with_it_when_files_swap_their_names() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    one.edit("Moon", "better");
    two.edit("Moon", "better");
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    for _ in 0..2 {
        one.rename(&[("Moon", "Sun"), ("Sun", "Moon")]);
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        for computer in [&one, &two] {
            assert_eq!(computer.list(SongList::Lately), ["Moon"]);
            assert_eq!(computer.times(), [100]);
        }
    }
}

/// Nobody knew the song that gets the name of the edited one.
#[test]
fn an_entry_of_an_edited_song_stays_with_it_when_a_new_song_goes_in_front() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    one.edit("Moon", "better");
    two.edit("Moon", "better");
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    one.folder.write_song("New", "New");
    one.rename(&[("New", "Moon"), ("Moon", "Tree")]);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.sung_at(), [one.song("Tree")]);
    assert_eq!(two.sung_at(), [two.song("Moon")]);
}

/// A new song was saved over the file by mistake. Then both have a file of their own.
#[test]
fn an_entry_stays_with_its_song_when_that_comes_back_and_is_edited() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.sing("Moon", "Ann", 100);
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    one.folder.write_song("Moon", "Star");
    one.library.scan();
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    one.folder.write_song("Star", "Star");
    one.folder.write_song("Moon", "Moon");
    one.library.scan();
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.sung_at(), [one.song("Moon")]);
    one.edit("Moon", "better");
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.sung_at(), [one.song("Moon")]);
    assert_eq!(two.sung_at(), [two.song("Moon")]);
}

/// The song that gets the name of the one that is gone was here before, and nobody chose anything for it.
#[test]
fn a_song_without_settings_takes_nothing_from_one_that_was_deleted() {
    let shared = Shared::new();
    let [mut one, mut two] = with_keys(&shared.path(), &[("Moon", 4)]);
    one.sing("Moon", "Ann", 100);
    one.look(&shared.path());
    one.delete("Moon");
    one.rename(&[("Rain", "Moon")]);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.key("Moon"), 0);
    assert_eq!(one.list(SongList::Lately), [""; 0]);
    assert_eq!(two.keys(["Moon", "Rain"]), [4, 0]);
    assert_eq!(two.list(SongList::Lately), ["Moon"]);
}

#[test]
fn a_copy_that_was_there_before_does_not_keep_the_key_from_an_edited_song() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.folder.write_song("Copy", "Moon");
    one.library.scan();
    one.set_key("Moon", 4);
    one.begin(&shared.path());
    one.edit("Moon", "better");
    one.look(&shared.path());
    assert_eq!(one.keys(["Moon", "Copy"]), [4, 4]);
}

/// At the start, the app scans and looks at the same time.
#[test]
fn a_look_in_the_middle_of_a_scan_takes_nothing_for_an_edit() {
    for closes in [false, true] {
        let shared = Shared::new();
        let [mut one, mut two] = with_keys(&shared.path(), &[("Moon", 4)]);
        one.sing("Moon", "Ann", 100);
        one.like("Moon");
        one.look(&shared.path());
        one.folder.write_song("New", "New");
        one.rename_files(&[
            ("New", "Moon"),
            ("Moon", "Rain"),
            ("Rain", "Sun"),
            ("Sun", "Tree"),
        ]);
        let Computer {
            folder, library, ..
        } = one;
        drop(library);
        let (reader, turn) = TestReader::with_turns();
        let mut one = Computer::open_with(folder, reader);
        one.library.library.scan();
        turn.send(()).unwrap();
        let moon = one.song("Moon");
        let is_read =
            |library: &Library| library.song(&moon).is_some_and(|song| song.title == "New");
        one.library.wait_until(is_read);
        // What is new elsewhere comes in all the same.
        two.like("Sun");
        two.look(&shared.path());
        one.look(&shared.path());
        assert!(one.library.library.has_favourites());
        two.look(&shared.path());
        assert_eq!(two.key("Moon"), 4);
        drop(turn);
        if closes {
            one = one.reopen();
            // Nobody knows yet what the last scan did not get to.
            one.look(&shared.path());
            one.library.scan();
        } else {
            one.library.wait_for_scan();
        }
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        let keys = one.keys(["Moon", "Rain", "Sun", "Tree"]);
        assert_eq!(keys, [0, 4, 0, 0], "{closes}");
        assert_eq!(two.keys(["Moon", "Rain", "Sun"]), [4, 0, 0]);
        assert_eq!(one.list(SongList::Lately), ["Moon"]);
        assert_eq!(two.list(SongList::Lately), ["Moon"]);
        assert_eq!(one.list(SongList::Favourites), ["Moon", "Sun"]);
        assert_eq!(two.list(SongList::Favourites), ["Moon", "Sun"]);
    }
}

/// An edit that is found by a scan which did not end counts as soon as one did.
#[test]
fn an_edit_that_waits_for_the_scan_does_not_get_lost() {
    let shared = Shared::new();
    let [mut one, _] = with_keys(&shared.path(), &[("Moon", 4)]);
    one.like("Moon");
    one.look(&shared.path());
    one.edit("Moon", "better");
    let mut one = one.reopen();
    one.look(&shared.path());
    let mut one = one.reopen();
    one.library.scan();
    one.look(&shared.path());
    let mut late = Computer::without_songs();
    late.get_moon("better");
    late.begin(&shared.path());
    assert_eq!((one.key("Moon"), late.key("Moon")), (4, 4));
    let favourites = [&one, &late].map(|computer| computer.list(SongList::Favourites));
    assert_eq!(favourites, [["Moon"], ["Moon"]]);
}

/// Two that share these favourites.
fn with_favourites(shared: &Path, titles: &[&str]) -> [Computer; 2] {
    let mut one = Computer::new();
    titles.iter().for_each(|title| one.like(title));
    one.begin(shared);
    [one, Computer::sharing(shared)]
}

/// The names of three songs in a circle, as with new numbers.
const CIRCLE: [(&str, &str); 3] = [("Moon", "Sun"), ("Sun", "Rain"), ("Rain", "Moon")];

#[test]
fn songs_that_swap_their_names_stay_the_same_favourites() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &["Moon"]);
    for _ in 0..3 {
        one.rename(&CIRCLE);
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        assert_eq!(one.list(SongList::Favourites), ["Moon"]);
        assert_eq!(two.list(SongList::Favourites), ["Moon"]);
    }
    // It can still be taken away, and that goes along.
    one.like("Moon");
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), [""; 0]);
    assert_eq!(two.list(SongList::Favourites), [""; 0]);
}

#[test]
fn songs_with_new_numbers_stay_the_same_favourites() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &["Moon", "Sun"]);
    one.folder.write_song("New", "New");
    one.rename(&[
        ("New", "Moon"),
        ("Moon", "Rain"),
        ("Rain", "Sun"),
        ("Sun", "Tree"),
    ]);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon", "Sun"]);
    assert_eq!(two.list(SongList::Favourites), ["Moon", "Sun"]);
    // The first one goes, and the others move up.
    one.delete("Moon");
    one.rename(&[("Rain", "Moon"), ("Sun", "Rain"), ("Tree", "Sun")]);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon", "Sun"]);
    assert_eq!(two.list(SongList::Favourites), ["Moon", "Sun"]);
}

#[test]
fn a_favourite_that_was_edited_stays_one() {
    let shared = Shared::new();
    let mut one = Computer::new();
    one.folder.write_song("Copy", "Moon");
    one.library.scan();
    one.like("Moon");
    one.begin(&shared.path());
    one.edit("Moon", "better");
    one.look(&shared.path());
    let moon = one.song("Moon");
    assert!(one.library.library.is_favourite(&moon));
    let mut late = Computer::without_songs();
    late.get_moon("better");
    late.begin(&shared.path());
    assert_eq!(late.list(SongList::Favourites), ["Moon"]);
}

/// Nobody has a last look to compare with then. It is as it was before there was a folder.
#[test]
fn without_a_folder_a_favourite_stays_at_the_name_of_its_file() {
    let mut one = Computer::new();
    one.like("Moon");
    one.rename(&CIRCLE);
    let moon = one.song("Moon");
    assert!(one.library.library.is_favourite(&moon));
    assert_eq!(one.list(SongList::Favourites), ["Rain"]);
    one.edit("Moon", "better");
    assert!(one.library.library.is_favourite(&moon));
}

/// Somebody sees the wrong song among the favourites before the next look, and marks it on purpose.
#[test]
fn what_somebody_marks_after_the_files_changed_their_names_stays() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &["Moon"]);
    one.rename(&CIRCLE);
    // Rain has the name of Moon now, and is marked only by that.
    one.like("Moon");
    one.like("Moon");
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon", "Rain"]);
    assert_eq!(two.list(SongList::Favourites), ["Moon", "Rain"]);
}

/// The app did not look at the folder since that.
#[test]
fn a_new_mark_goes_with_its_song_too() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &[]);
    one.like("Moon");
    one.rename(&CIRCLE);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
}

/// The app looks only at its start and at its end, so the last look knows nothing of these.
#[test]
fn songs_that_came_since_the_last_look_stay_the_same_favourites() {
    let shared = Shared::new();
    let mut one = Computer::without_songs();
    one.begin(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    one.get_songs();
    one.like("Moon");
    one.rename(&CIRCLE);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
}

#[test]
fn a_new_song_in_front_of_another_new_one_is_no_favourite() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &[]);
    one.folder.write_song("Tree", "Tree");
    one.library.scan();
    one.like("Tree");
    one.folder.write_song("New", "New");
    one.rename(&[("New", "Tree"), ("Tree", "Wood")]);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Tree"]);
    let mut late = Computer::without_songs();
    late.folder.write_song("New", "New");
    late.get_songs();
    late.begin(&shared.path());
    assert_eq!(late.list(SongList::Favourites), [""; 0]);
}

/// The favourite was there before its song.
#[test]
fn a_favourite_that_waited_for_its_song_goes_with_it() {
    let shared = Shared::new();
    let [mut one, _] = with_favourites(&shared.path(), &["Moon"]);
    let mut late = Computer::without_songs();
    late.begin(&shared.path());
    late.get_songs();
    late.rename(&CIRCLE);
    look_at_each_other(&shared.path(), [&mut late, &mut one]);
    assert_eq!(late.list(SongList::Favourites), ["Moon"]);
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
}

/// The mark from before is still at the old name, where no file is any more.
#[test]
fn a_favourite_with_a_new_name_can_be_taken_away_before_the_next_look() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &["Moon"]);
    one.rename(&[("Moon", "Tree")]);
    one.like("Tree");
    one.like("Tree");
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), [""; 0]);
    assert_eq!(two.list(SongList::Favourites), [""; 0]);
}

#[test]
fn a_favourite_that_was_edited_and_has_a_new_name_can_be_taken_away() {
    let shared = Shared::new();
    let [mut one, _] = with_favourites(&shared.path(), &["Moon"]);
    one.edit("Moon", "better");
    one.rename(&[("Moon", "Tree")]);
    one.like("Tree");
    one.like("Tree");
    one.look(&shared.path());
    let tree = one.song("Tree");
    assert!(!one.library.library.is_favourite(&tree));
}

/// Tree waits for its file, and that comes under the name that another favourite had.
#[test]
fn a_favourite_from_a_backup_comes_to_the_name_of_another_one() {
    let shared = Shared::new();
    let [one, mut two] = with_favourites(&shared.path(), &["Moon"]);
    let mut old = Computer::new();
    old.folder.write_song("Tree", "Tree");
    old.library.scan();
    old.like("Tree");
    let mut one = one.bring_back(old.back_up());
    one.library.scan();
    one.folder.write_song("Tree", "Tree");
    one.rename(&[("Moon", "Wood"), ("Tree", "Moon")]);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon", "Tree"]);
}

/// Without a folder, a favourite is only the name of its file, also after that was edited.
#[test]
fn a_backup_without_a_folder_leaves_nothing_that_comes_back() {
    let mut old = Computer::new();
    old.edit("Moon", "better");
    old.like("Moon");
    let mut one = Computer::new();
    one.like("Moon");
    one.edit("Moon", "better");
    let mut one = one.bring_back(old.back_up());
    one.library.scan();
    one.like("Moon");
    let shared = Shared::new();
    one.begin(&shared.path());
    assert_eq!(one.list(SongList::Favourites), [""; 0]);
}

/// As with a library from before the songs were known by what is in their files.
#[test]
fn a_favourite_that_nobody_had_read_goes_with_its_song_after_that() {
    let shared = Shared::new();
    let [one, _] = with_favourites(&shared.path(), &["Moon"]);
    let mut one = one.reopen_with(
        "UPDATE favourites SET song = NULL;
         DELETE FROM digests;
         DELETE FROM last_look;
         UPDATE scanned SET fingerprint = '';",
    );
    one.library.scan();
    one.rename(&CIRCLE);
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
}

/// It waits at its song and is at the old name of Moon as well.
#[test]
fn a_favourite_from_a_backup_can_be_taken_away_before_the_next_look() {
    let shared = Shared::new();
    let [mut one, _] = with_favourites(&shared.path(), &["Moon"]);
    let mut old = Computer::new();
    old.like("Rain");
    one.rename(&CIRCLE);
    let mut one = one.bring_back(old.back_up());
    one.library.scan();
    one.like("Moon");
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
}

#[test]
fn an_edited_favourite_goes_with_its_song_after_the_next_look() {
    let shared = Shared::new();
    let [mut one, _] = with_favourites(&shared.path(), &["Moon"]);
    one.edit("Moon", "better");
    one.look(&shared.path());
    one.put_in_front_of_moon();
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
}

/// Somebody marked the song, edited it and began to share later, when the drive was away or before the first scan.
#[test]
fn a_favourite_that_was_edited_before_the_sharing_goes_with_its_song() {
    for is_away in [false, true] {
        let shared = Shared::new();
        let mut one = Computer::new();
        one.like("Moon");
        one.edit("Moon", "better");
        if is_away {
            one.without_drive(|one| one.begin(&shared.path()));
        } else {
            one = one.reopen();
            one.begin(&shared.path());
        }
        one.put_in_front_of_moon();
        one.look(&shared.path());
        assert_eq!(one.list(SongList::Favourites), ["Moon"], "{is_away}");
    }
}

#[test]
fn a_look_without_the_drive_gives_no_mark_to_another_song() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &["Moon"]);
    one.rename(&CIRCLE);
    one.without_drive(|one| _ = one.look(&shared.path()));
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
}

/// Before this, a favourite was only the name of its file. One is from before the last look, one is new, and one waits.
#[test]
fn favourites_from_an_older_version_go_with_their_songs_too() {
    const OLDER: &str = "ALTER TABLE last_look DROP COLUMN fingerprint; DROP TABLE last_unread;
        ALTER TABLE favourites DROP COLUMN song; PRAGMA user_version = 14;";
    let shared = Shared::new();
    let [mut one, _] = with_favourites(&shared.path(), &["Moon"]);
    one.folder.write_song("Tree", "Tree");
    one.folder.write_song("Wood", "Wood");
    one.library.scan();
    one.like("Tree");
    let mut one = one.reopen_with(OLDER);
    one.rename(&CIRCLE);
    one.rename(&[("Tree", "Wood"), ("Wood", "Tree")]);
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Moon", "Tree"]);
    let mut late = Computer::without_songs();
    late.begin(&shared.path());
    let mut late = late.reopen_with(OLDER);
    late.get_songs();
    late.rename(&CIRCLE);
    late.look(&shared.path());
    assert_eq!(late.list(SongList::Favourites), ["Moon"]);
}

/// The database has nothing of what was shared that can be read, so the next look is like the first one. Nobody knows then
/// that the song at the name of a favourite is another one, and it stays one rather than being lost.
#[test]
fn favourites_stay_when_what_was_shared_cannot_be_read() {
    for is_swapped in [false, true] {
        let shared = Shared::new();
        let [one, _] = with_favourites(&shared.path(), &["Moon"]);
        let mut one = one.reopen_with("UPDATE sharing SET shared = x'00'");
        if is_swapped {
            one.rename(&CIRCLE);
        } else {
            one.edit("Moon", "better");
        }
        one.look(&shared.path());
        let moon = one.song("Moon");
        assert!(one.library.library.is_favourite(&moon));
    }
}

#[test]
fn a_backup_after_the_files_changed_their_names_brings_only_its_own_favourites() {
    for is_rain_in_it in [false, true] {
        let shared = Shared::new();
        let [mut one, mut two] = with_favourites(&shared.path(), &["Moon"]);
        let mut old = Computer::new();
        old.like(if is_rain_in_it { "Rain" } else { "Moon" });
        let backup = old.back_up();
        one.rename(&CIRCLE);
        let mut one = one.bring_back(backup);
        one.library.scan();
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        let expected: &[_] = if is_rain_in_it {
            &["Moon", "Rain"]
        } else {
            &["Moon"]
        };
        assert_eq!(one.list(SongList::Favourites), expected);
        assert_eq!(two.list(SongList::Favourites), expected);
    }
}

/// Somebody who can write in the folder puts more files there than are read.
#[test]
fn made_up_files_never_crowd_out_one_that_was_good() {
    let shared = Shared::new();
    let mut one = Computer::sharing(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    one.look(&shared.path());
    for id in 0xa00..0xb00 {
        let name = format!("Qaraoke {id:08x}.sync");
        fs::write(shared.path().join(name), "made-up").unwrap();
    }
    two.like("Sun");
    two.look(&shared.path());
    // What is taken away here, and a look at nothing at the end of the app, forget none of them.
    one.like("Moon");
    one.like("Moon");
    let together = one.library.library.share(SyncFound::default()).wait();
    one.write(together);
    let mut one = one.reopen();
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Sun"]);
}

/// Made-up files can be good too. Then they wait for a look at which one of ours is not there.
#[test]
fn a_file_that_is_away_for_one_look_keeps_its_place_in_front_of_newer_ones() {
    let elsewhere = Shared::new();
    let _ = Computer::sharing(&elsewhere.path());
    let good = fs::read(elsewhere.path().join(&elsewhere.files()[0])).unwrap();
    // One that the service has only in the cloud, and one that is not there at all.
    for away in [".{}.icloud", "{} is somewhere else"] {
        let shared = Shared::new();
        let mut one = Computer::sharing(&shared.path());
        let own = shared.files();
        let mut two = Computer::sharing(&shared.path());
        one.look(&shared.path());
        let name = shared.files().into_iter().find(|name| !own.contains(name));
        let name = name.unwrap();
        for id in 0xa00..0xa31 {
            let name = format!("Qaraoke {id:08x}.sync");
            fs::write(shared.path().join(name), &good).unwrap();
        }
        let file = shared.path().join(&name);
        let hidden = shared.path().join(away.replace("{}", &name));
        fs::rename(&file, &hidden).unwrap();
        let mut one = one.reopen();
        one.look(&shared.path());
        fs::rename(&hidden, &file).unwrap();

        two.like("Sun");
        two.look(&shared.path());
        let mut one = one.reopen();
        one.look(&shared.path());
        assert_eq!(one.list(SongList::Favourites), ["Sun"], "{away}");
    }
}

#[test]
fn a_library_from_before_the_good_files_were_remembered_still_shares() {
    let shared = Shared::new();
    let one = Computer::sharing(&shared.path());
    let mut two = Computer::sharing(&shared.path());
    two.like("Sun");
    two.look(&shared.path());
    let sql = "
        ALTER TABLE last_look DROP COLUMN fingerprint; DROP TABLE last_unread;
        ALTER TABLE favourites DROP COLUMN song;
        ALTER TABLE sharing DROP COLUMN good;
        PRAGMA user_version = 13;";
    let mut one = one.reopen_with(sql);
    assert!(one.library.library.good_files().is_empty());
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Sun"]);
    assert_eq!(one.reopen().library.library.good_files().len(), 2);
}

impl Computer {
    /// From now on, only these songs cannot be read.
    fn put_in_the_cloud(&mut self, titles: &[&str]) {
        let songs = titles.iter().map(|title| self.song(title)).collect();
        *self.reader.in_the_cloud.lock().unwrap() = songs;
    }

    /// A new one with the songs Moon, Sun and Rain that brings back the backup of this one.
    fn backup_elsewhere(&self) -> Self {
        Self::new().bring_back(self.back_up())
    }

    /// What belongs to Moon and Sun when Moon is a favourite, was sung and has key 2, and Sun has key 7.
    fn assert_moon_has_its_own(&self, [moon, sun]: [&str; 2]) {
        assert_eq!(self.keys([moon, sun]), [2, 7]);
        assert_eq!(self.list(SongList::Favourites), ["Moon"]);
        assert_eq!(self.sung_at(), [self.song(moon)]);
    }
}

/// Two that share what [`Computer::assert_moon_has_its_own`] says.
fn with_moon(shared: &Path) -> [Computer; 2] {
    let mut one = Computer::sharing(shared);
    one.set_key("Moon", 2);
    one.set_key("Sun", 7);
    one.like("Moon");
    one.sing("Moon", "Ann", 100);
    one.look(shared);
    [one, Computer::sharing(shared)]
}

impl Computer {
    /// Gives the files of each song a time of their own, as somebody has who did not write them in one moment.
    fn date_files(&mut self) {
        for (day, title) in (1..).zip(["Moon", "Sun", "Rain"]) {
            let file = fs::File::options().write(true).open(self.song(title));
            let time = UNIX_EPOCH + Duration::from_secs(day * 86_400);
            file.unwrap().set_modified(time).unwrap();
        }
        self.library.scan();
    }

    /// Gives the files of a song another name that is free, and they keep their time.
    fn move_files(&self, before: &str, now: &str) {
        for part in ["song", "words"] {
            let [before, now] = [before, now].map(|name| self.song(name).with_extension(part));
            fs::rename(before, now).unwrap();
        }
    }
}

/// A new song goes in front, and the file that has Moon now is only in the cloud. It has the name of Rain, or one that is new.
#[test]
fn a_song_that_moved_to_a_file_which_cannot_be_read_keeps_what_it_has() {
    for moon_is_at in ["Rain", "Tree"] {
        let shared = Shared::new();
        let [mut one, mut two] = with_moon(&shared.path());
        one.date_files();
        one.look(&shared.path());
        if moon_is_at == "Rain" {
            one.move_files("Rain", "Wood");
        }
        one.move_files("Moon", moon_is_at);
        one.folder.write_song("Moon", "New");
        one.put_in_the_cloud(&[moon_is_at]);
        one.library.scan();
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        assert_eq!(one.key("Moon"), 0, "{moon_is_at}");
        two.assert_moon_has_its_own(["Moon", "Sun"]);
        // Also when the app starts in the meantime.
        let Computer {
            folder,
            library,
            reader,
        } = one;
        drop(library);
        let mut one = Computer::open_with(folder, reader);
        one.library.scan();
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        let mut late = Computer::without_songs();
        late.folder.write_song("New", "New");
        late.get_songs();
        late.begin(&shared.path());
        assert_eq!(late.key("New"), 0, "{moon_is_at}");
        late.assert_moon_has_its_own(["Moon", "Sun"]);

        one.put_in_the_cloud(&[]);
        one.library.scan();
        one.assert_moon_has_its_own([moon_is_at, "Sun"]);
        look_at_each_other(&shared.path(), [&mut one, &mut two]);
        one.assert_moon_has_its_own([moon_is_at, "Sun"]);
        two.assert_moon_has_its_own(["Moon", "Sun"]);
    }
}

/// Otherwise one broken file would hold up every edit for good.
#[test]
fn another_file_that_cannot_be_read_holds_up_no_edit() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.folder.write_song("Tree", "A song with another size");
    one.put_in_the_cloud(&["Tree"]);
    one.edit("Moon", "better");
    one.look(&shared.path());
    let mut late = Computer::without_songs();
    late.get_moon("better");
    late.begin(&shared.path());
    assert_eq!(late.key("Moon"), 2);
    assert_eq!(late.list(SongList::Favourites), ["Moon"]);
    assert_eq!(late.list(SongList::Lately), ["Moon"]);
}

impl Computer {
    /// Gives these files the same time, as with songs that were unpacked together.
    fn date_alike(&self, titles: &[&str]) {
        for title in titles {
            for part in ["song", "words"] {
                let file = self.song(title).with_extension(part);
                let file = fs::File::options().write(true).open(file).unwrap();
                file.set_modified(UNIX_EPOCH).unwrap();
            }
        }
    }

    /// Edits Moon, and everything of it goes along to all computers. Here, its entry is at this song after that.
    fn assert_an_edit_takes_all_along(&mut self, shared: &Path, entry_is_at: &str, case: &str) {
        self.edit("Moon", "better");
        self.look(shared);
        assert_eq!(self.key("Moon"), 2, "{case}");
        let moon = self.song("Moon");
        assert!(self.library.library.is_favourite(&moon), "{case}");
        assert_eq!(self.sung_at(), [self.song(entry_is_at)], "{case}");
        let mut late = Computer::without_songs();
        late.get_moon("better");
        late.begin(shared);
        assert_eq!(late.key("Moon"), 2, "{case}");
        assert_eq!(late.list(SongList::Favourites), ["Moon"], "{case}");
        assert_eq!(late.sung_at(), [late.song("Moon")], "{case}");
    }
}

/// Tree has the size and the time of Moon: it is a copy, or another song from the same set. An entry goes to a copy of the song
/// that is known, as it does when that can be read.
#[test]
fn a_file_like_the_song_that_was_there_already_holds_up_no_edit() {
    for tree in ["Moon", "Noon"] {
        for (was_read, is_in_the_cloud) in [(false, true), (true, true), (true, false)] {
            let case = format!("{tree} {was_read} {is_in_the_cloud}");
            let shared = Shared::new();
            let [mut one, _] = with_moon(&shared.path());
            one.folder.write_song("Tree", tree);
            one.date_alike(&["Moon", "Tree"]);
            if !was_read {
                one.put_in_the_cloud(&["Tree"]);
            }
            one.library.scan();
            one.look(&shared.path());
            if is_in_the_cloud {
                one.put_in_the_cloud(&["Tree"]);
            }
            let is_known_copy = was_read && tree == "Moon";
            let entry_is_at = if is_known_copy { "Tree" } else { "Moon" };
            one.assert_an_edit_takes_all_along(&shared.path(), entry_is_at, &case);
        }
    }
}

/// Moon went to a file that could not be read for a while. After that, a copy of it in the cloud is only a copy.
#[test]
fn a_song_that_was_found_again_waits_for_no_other_file() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.folder.write_song("Tree", "Moon");
    one.date_alike(&["Moon", "Tree"]);
    one.put_in_the_cloud(&["Tree"]);
    one.library.scan();
    one.look(&shared.path());
    one.move_files("Moon", "Wood");
    one.folder.write_song("Moon", "New");
    one.put_in_the_cloud(&["Tree", "Wood"]);
    one.library.scan();
    // The second one goes by what the first one wrote down.
    one.look(&shared.path());
    one.look(&shared.path());
    assert_eq!(one.key("Moon"), 0);
    one.move_files("Moon", "New");
    one.move_files("Wood", "Moon");
    one.put_in_the_cloud(&["Tree"]);
    one.library.scan();
    one.look(&shared.path());
    one.assert_moon_has_its_own(["Moon", "Sun"]);
    one.assert_an_edit_takes_all_along(&shared.path(), "Moon", "found again");
}

/// Moon waited for a file in the cloud that somebody deleted. An old copy of it is not that file.
#[test]
fn a_song_does_not_wait_for_an_old_copy_when_its_file_is_gone() {
    let shared = Shared::new();
    let [mut one, mut two] = with_moon(&shared.path());
    one.folder.write_song("Tree", "Moon");
    one.date_alike(&["Moon", "Tree"]);
    one.put_in_the_cloud(&["Tree"]);
    one.library.scan();
    one.look(&shared.path());
    one.move_files("Moon", "Wood");
    one.put_in_the_cloud(&["Tree", "Wood"]);
    one.library.scan();
    one.look(&shared.path());
    for part in ["song", "words"] {
        fs::remove_file(one.song("Wood").with_extension(part)).unwrap();
    }
    one.library.scan();
    one.look(&shared.path());
    // Somebody edits it elsewhere. Its entry goes there as soon as that file is here.
    two.edit("Moon", "better");
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    one.get_moon("better");
    one.look(&shared.path());
    assert_eq!(one.key("Moon"), 2);
    assert_eq!(one.sung_at(), [one.song("Moon")]);
}

/// Noon is from the same set as Moon, which waits for a file in the cloud. Noon was never in that file.
#[test]
fn a_file_for_which_one_song_waits_holds_up_no_edit_of_another_one() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.folder.write_song("Noon", "Noon");
    one.date_alike(&["Moon", "Noon"]);
    one.library.scan();
    one.set_key("Noon", 4);
    one.look(&shared.path());
    one.move_files("Moon", "Wood");
    one.folder.write_song("Moon", "New");
    one.put_in_the_cloud(&["Wood"]);
    one.library.scan();
    one.look(&shared.path());
    one.edit("Noon", "better");
    one.look(&shared.path());
    assert_eq!(one.keys(["Moon", "Noon"]), [0, 4]);
    let mut late = Computer::without_songs();
    late.folder.write_song("Noon", "Noon");
    late.folder.write_words("Noon", "better");
    late.get_songs();
    late.begin(&shared.path());
    assert_eq!(late.key("Noon"), 4);
    one.put_in_the_cloud(&[]);
    one.library.scan();
    one.assert_moon_has_its_own(["Wood", "Sun"]);
}

/// Whoever begins again has no last look, so nothing that was there by then is new.
#[test]
fn a_file_that_could_not_be_read_is_old_after_the_sharing_began_again() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.folder.write_song("Tree", "Moon");
    one.date_alike(&["Moon", "Tree"]);
    one.put_in_the_cloud(&["Tree"]);
    one.library.scan();
    one.look(&shared.path());
    one.stop().remove().unwrap();
    one.begin(&shared.path());
    one.assert_an_edit_takes_all_along(&shared.path(), "Moon", "began again");
}

/// Nobody looks again after that, so what seems to be an edit is one.
#[test]
fn an_edited_song_out_of_reach_keeps_everything_when_the_sharing_ends() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.edit("Moon", "better");
    one.without_drive(|one| {
        let mut two = Computer::without_songs().bring_back(one.back_up());
        two.get_moon("better");
        assert_eq!(two.key("Moon"), 2);
        assert_eq!(two.list(SongList::Favourites), ["Moon"]);
        assert_eq!(two.sung_at(), [two.song("Moon")]);
        one.stop().remove().unwrap();
    });
    let moon = one.song("Moon");
    assert!(one.library.library.is_favourite(&moon));
    one.assert_moon_has_its_own(["Moon", "Sun"]);
}

#[test]
fn a_backup_before_the_next_look_has_everything_at_its_song() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.rename(&[("Moon", "Sun"), ("Sun", "Moon")]);
    one.backup_elsewhere()
        .assert_moon_has_its_own(["Moon", "Sun"]);
    // It changes nothing here.
    one.look(&shared.path());
    one.assert_moon_has_its_own(["Sun", "Moon"]);

    one.edit("Sun", "better");
    let mut two = Computer::without_songs().bring_back(one.back_up());
    two.get_moon("better");
    assert_eq!(two.key("Moon"), 2);
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
    assert_eq!(two.list(SongList::Lately), ["Moon"]);
}

/// The names changed just before the drive went away.
#[test]
fn a_backup_and_the_end_of_the_sharing_do_not_wait_for_a_drive() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.rename(&[("Moon", "Sun"), ("Sun", "Moon")]);
    one.without_drive(|one| {
        one.backup_elsewhere()
            .assert_moon_has_its_own(["Moon", "Sun"]);
        one.stop().remove().unwrap();
    });
    one.assert_moon_has_its_own(["Sun", "Moon"]);
}

#[test]
fn whoever_stops_to_share_before_the_next_look_keeps_everything_at_its_song() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.rename(&[("Moon", "Sun"), ("Sun", "Moon")]);
    one.stop().remove().unwrap();
    one.assert_moon_has_its_own(["Sun", "Moon"]);
    let mut one = one.reopen();
    one.assert_moon_has_its_own(["Sun", "Moon"]);
    let again = Shared::new();
    one.begin(&again.path());
    Computer::sharing(&again.path()).assert_moon_has_its_own(["Moon", "Sun"]);
}

/// The app begins to scan at its start. The scan has read nothing yet, or the first name, which has the favourite now.
#[test]
fn a_favourite_stays_with_its_song_when_the_sharing_begins_in_the_middle_of_a_scan() {
    for (title, other, is_read) in [("Moon", "Rain", false), ("Sun", "Moon", true)] {
        let shared = Shared::new();
        let mut one = Computer::new();
        one.like(title);
        one.rename_files(&[(title, other), (other, title)]);
        let Computer {
            folder, library, ..
        } = one;
        drop(library);
        let (reader, turn) = TestReader::with_turns();
        let mut one = Computer::open_with(folder, reader);
        one.library.library.scan();
        if is_read {
            turn.send(()).unwrap();
            let moon = one.song("Moon");
            let is_read =
                |library: &Library| library.song(&moon).is_some_and(|song| song.title == title);
            one.library.wait_until(is_read);
        }
        one.begin(&shared.path());
        drop(turn);
        one.library.wait_for_scan();
        one.look(&shared.path());
        assert_eq!(one.list(SongList::Favourites), [title]);
        let two = Computer::sharing(&shared.path());
        assert_eq!(two.list(SongList::Favourites), [title]);
    }
}

#[test]
fn an_edited_favourite_that_was_taken_away_stays_away() {
    for looks_first in [true, false] {
        let shared = Shared::new();
        let [mut one, mut two] = with_favourites(&shared.path(), &["Moon"]);
        one.edit("Moon", "better");
        if looks_first {
            one.look(&shared.path());
        }
        one.like("Moon");
        one.look(&shared.path());
        two.edit("Moon", "better");
        look_at_each_other(&shared.path(), [&mut two, &mut one]);
        for computer in [&one, &two] {
            let moon = computer.song("Moon");
            let is_favourite = computer.library.library.is_favourite(&moon);
            assert!(!is_favourite, "{looks_first}");
        }
        // Somebody can still mark it again.
        two.like("Moon");
        look_at_each_other(&shared.path(), [&mut two, &mut one]);
        assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    }
}

/// The end of the sharing asks nobody, so this computer has to know it by itself.
#[test]
fn an_edited_favourite_that_was_taken_away_stays_away_without_the_others() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &["Moon"]);
    one.edit("Moon", "better");
    one.look(&shared.path());
    one.like("Moon");
    one.look(&shared.path());
    two.look(&shared.path());
    two.edit("Moon", "better");
    two.stop().remove().unwrap();
    assert!(!two.library.library.is_favourite(&two.song("Moon")));
}

/// Moon was there at the last look and nobody marked it. Only a name that is new since then brings a mark along.
#[test]
fn a_mark_of_a_copy_goes_to_no_other_file_when_both_are_edited() {
    let shared = Shared::new();
    let [mut one, _] = with_favourites(&shared.path(), &[]);
    one.folder.write_song("Tree", "Moon");
    one.library.scan();
    one.like("Tree");
    one.edit("Tree", "other");
    one.edit("Moon", "better");
    one.look(&shared.path());
    let marked = ["Moon", "Tree"].map(|title| one.library.library.is_favourite(&one.song(title)));
    assert_eq!(marked, [false, true]);
}

#[test]
fn a_favourite_from_a_backup_goes_with_its_song_before_the_next_look() {
    let shared = Shared::new();
    let [one, mut two] = with_favourites(&shared.path(), &[]);
    let mut old = Computer::new();
    old.like("Moon");
    let mut one = one.bring_back(old.back_up());
    one.library.scan();
    one.rename(&CIRCLE);
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
}

#[test]
fn a_favourite_with_a_new_name_that_is_edited_before_the_next_look_stays_one() {
    let shared = Shared::new();
    let [mut one, _] = with_favourites(&shared.path(), &["Moon"]);
    one.rename(&[("Moon", "Tree")]);
    one.edit("Tree", "better");
    one.look(&shared.path());
    let tree = one.song("Tree");
    assert!(one.library.library.is_favourite(&tree));
    let mut late = Computer::without_songs();
    late.get_moon("better");
    late.begin(&shared.path());
    assert_eq!(late.list(SongList::Favourites), ["Moon"]);
}

#[test]
fn a_mark_that_somebody_makes_again_goes_to_the_edited_song() {
    let shared = Shared::new();
    let [mut one, mut two] = with_favourites(&shared.path(), &["Moon"]);
    one.edit("Moon", "better");
    one.look(&shared.path());
    one.like("Moon");
    one.look(&shared.path());
    // The file from before comes back, and somebody takes the mark away and makes it again.
    one.edit("Moon", "la la la");
    one.look(&shared.path());
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    one.like("Moon");
    one.like("Moon");
    one.edit("Moon", "better");
    two.edit("Moon", "better");
    look_at_each_other(&shared.path(), [&mut one, &mut two]);
    assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    assert_eq!(two.list(SongList::Favourites), ["Moon"]);
}

#[test]
fn a_copy_that_was_no_favourite_is_none_after_an_edit_either() {
    for was_there in [true, false] {
        let shared = Shared::new();
        let mut one = Computer::new();
        if was_there {
            one.folder.write_song("Copy", "Moon");
            one.library.scan();
        }
        one.like("Moon");
        one.begin(&shared.path());
        one.folder.write_song("Copy", "Moon");
        one.library.scan();
        one.edit("Copy", "better");
        one.look(&shared.path());
        let copy = one.song("Copy");
        assert!(!one.library.library.is_favourite(&copy), "{was_there}");
        assert_eq!(one.list(SongList::Favourites), ["Moon"]);
    }
}

/// It was taken away under its new name, and only then somebody edited it.
#[test]
fn a_favourite_with_a_new_name_that_was_taken_away_does_not_come_back_with_an_edit() {
    let shared = Shared::new();
    let [mut one, _] = with_favourites(&shared.path(), &["Moon"]);
    // Rain has the old name of Moon now, where the mark still is.
    one.rename(&CIRCLE);
    one.like("Sun");
    one.like("Sun");
    one.edit("Sun", "better");
    one.look(&shared.path());
    let edited = one.song("Sun");
    assert!(!one.library.library.is_favourite(&edited));
}

/// As after the update to this version: the last look was made by the one before.
#[test]
fn a_song_in_a_file_that_cannot_be_read_is_found_after_the_update_too() {
    let shared = Shared::new();
    let [mut one, _] = with_moon(&shared.path());
    one.date_files();
    one.look(&shared.path());
    let mut one =
        one.reopen_with("ALTER TABLE last_look DROP COLUMN fingerprint; DROP TABLE last_unread; PRAGMA user_version = 15;");
    one.move_files("Moon", "Tree");
    one.folder.write_song("Moon", "New");
    one.put_in_the_cloud(&["Tree"]);
    one.library.scan();
    one.look(&shared.path());
    assert_eq!(one.key("Moon"), 0);
    one.put_in_the_cloud(&[]);
    one.library.scan();
    one.assert_moon_has_its_own(["Tree", "Sun"]);
}
