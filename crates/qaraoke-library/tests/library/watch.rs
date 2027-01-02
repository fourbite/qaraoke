//! Songs that come and go while the app is open. The test says what time it is.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

use qaraoke_library::{Folder, ScanProgress, SongSettings};

use crate::common::{TestFolder, TestLibrary, TestReader, wait_for_signal};

/// How often the app looks.
const PAUSE: Duration = Duration::from_secs(3);

struct Party {
    library: TestLibrary,
    reader: TestReader,
    now: Instant,
}

impl Party {
    /// A library with the songs of the folder, after its first look at them.
    fn new(folder: &TestFolder) -> Self {
        let reader = TestReader::default();
        let library = TestLibrary::with_songs(folder, &reader);
        let mut party = Self {
            library,
            reader,
            now: Instant::now(),
        };
        party.look();
        party.reader.take_reads();
        party
    }

    /// The next look, and the scan it asks for if there is one.
    fn look(&mut self) {
        self.look_at(false);
    }

    /// The next one is by somebody who comes back to the window.
    fn look_everywhere(&mut self) {
        self.look_at(true);
    }

    fn look_at(&mut self, everywhere: bool) {
        self.now += PAUSE;
        self.library.library.look(self.now, everywhere);
        self.library.library.wait_for_looks();
    }

    fn titles(&mut self) -> Vec<String> {
        self.library.library.update();
        self.library.titles("")
    }
}

#[test]
fn a_new_song_is_found_within_ten_seconds_and_a_removed_one_is_gone() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    let new = folder.write_song("inner/2", "Two");
    let start = party.now;
    while party.titles() != ["One", "Two"] {
        party.look();
        assert!(party.now - start <= Duration::from_secs(10));
    }
    assert_eq!(party.reader.take_reads(), ["2"]);

    fs::remove_file(new).unwrap();
    party.look();
    assert_eq!(party.titles(), ["One"]);
}

#[test]
fn a_song_that_changes_is_read_again_after_a_minute() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    fs::write(song, "Another").unwrap();
    // It is looked at once a minute, and then until it is settled.
    let start = party.now;
    while party.titles() != ["Another"] {
        party.look();
        assert!(party.now - start <= Duration::from_secs(66));
    }
    assert!(party.now - start >= Duration::from_secs(50));
    assert_eq!(party.reader.take_reads(), ["1"]);
}

#[test]
fn looking_says_nothing_and_scans_only_after_a_change() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    let scans = party.reader.scans();
    party.look();
    party.look();
    assert_eq!(party.reader.scans(), scans);
    // A file that is no song needs a scan, and still there is nothing to draw.
    party.library.take_signals();
    fs::write(folder.songs().join("notes.txt"), "").unwrap();
    party.look();
    party.look();
    assert_eq!(party.reader.scans(), scans + 1);
    assert!(!party.library.take_signals());
    let scans = scans + 1;
    folder.write_song("2", "Two");
    party.look();
    party.look();
    party.look();
    assert_eq!(party.reader.scans(), scans + 1);
    assert_eq!(party.library.library.update(), []);
    assert_eq!(party.library.library.scan_progress(), None);
}

#[test]
fn a_file_that_is_still_being_copied_is_not_read() {
    let folder = TestFolder::new();
    let known = folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    for text in ["", "T", "Tw"] {
        folder.write_song("2", text);
        fs::write(&known, format!("panic{text}")).unwrap();
        // Something else that is ready starts a scan, which has to leave the two alone.
        fs::write(folder.songs().join(format!("{text}.txt")), "").unwrap();
        party.look_everywhere();
        party.library.scan();
        assert_eq!(party.titles(), ["One"]);
        assert_eq!(party.library.skipped(), []);
        assert_eq!(party.library.unavailable(), Vec::<String>::new());
    }
    // Not as long as the text before, because the clock of a drive can be slower than this test.
    fs::write(&known, "Another one").unwrap();
    folder.write_song("2", "Two");
    party.look_everywhere();
    assert!(party.reader.take_reads().is_empty());
    party.look();
    assert_eq!(party.titles(), ["Another one", "Two"]);
    assert_eq!(party.reader.take_reads(), ["1", "2"]);
}

#[test]
fn a_song_waits_for_its_second_file() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    fs::write(song.with_extension("words"), "la la").unwrap();
    party.look_everywhere();
    party.library.scan();
    assert!(party.reader.take_reads().is_empty());
    party.look();
    assert_eq!(party.reader.take_reads(), ["1"]);
}

#[test]
fn a_file_that_the_first_scan_caught_half_copied_is_read_again() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "");
    let mut party = Party::new(&folder);
    assert_eq!(party.library.skipped().len(), 1);
    fs::write(song, "One").unwrap();
    party.look_everywhere();
    party.look();
    assert_eq!(party.titles(), ["One"]);
    assert_eq!(party.library.skipped(), []);
}

/// Opens the library again, as the next start of the app does, before its first look.
fn start_again(folder: &TestFolder) -> Party {
    drop(Party::new(folder));
    let reader = TestReader::default();
    Party {
        library: TestLibrary::open(folder, &reader),
        reader,
        now: Instant::now(),
    }
}

/// A scan reads the file while it is empty, and the rest is written before the scan ends.
fn scan_while_it_is_written(party: &mut Party, song: PathBuf, text: &'static str) -> ScanProgress {
    fs::write(&song, "").unwrap();
    let write = move || fs::write(song, text).unwrap();
    party.reader.in_next_pause(write);
    party.library.scan()
}

const ONE_SONG: ScanProgress = ScanProgress {
    songs: 1,
    added: 0,
    skipped: 0,
};

#[test]
fn a_file_that_is_half_written_at_the_start_is_not_skipped() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut party = start_again(&folder);
    let new = folder.write_song("2", "");
    assert_eq!(scan_while_it_is_written(&mut party, new, "Two"), ONE_SONG);
    assert_eq!(party.library.skipped(), []);
    assert_eq!(party.titles(), ["One"]);
    // The first look finds it whole.
    party.look();
    assert_eq!(party.titles(), ["One", "Two"]);
    assert_eq!(party.library.skipped(), []);
}

#[test]
fn a_file_that_is_half_written_when_somebody_looks_again_is_not_skipped() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    let new = folder.write_song("2", "");
    assert_eq!(scan_while_it_is_written(&mut party, new, "Two"), ONE_SONG);
    assert_eq!(party.library.skipped(), []);
    party.look();
    party.look();
    assert_eq!(party.titles(), ["One", "Two"]);
}

#[test]
fn a_song_that_is_written_again_stays_and_is_read_soon() {
    let folder = TestFolder::new();
    let known = folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    let scanned = scan_while_it_is_written(&mut party, known, "Another");
    assert_eq!(scanned, ScanProgress::default());
    assert_eq!(party.library.skipped(), []);
    assert_eq!(party.titles(), ["One"]);
    // Without a word from the scan, a look would see the change only after a minute.
    party.look();
    party.look();
    assert_eq!(party.titles(), ["Another"]);
}

/// On Windows, the one that copies can lock the file meanwhile, so that it cannot even be opened.
#[test]
fn a_song_that_is_copied_over_again_keeps_its_key() {
    for is_locked in [false, true] {
        let folder = TestFolder::new();
        let song = folder.write_song("1", "One");
        let mut party = Party::new(&folder);
        let settings = SongSettings {
            key: 3,
            ..SongSettings::default()
        };
        party
            .library
            .library
            .set_song_settings(&song, settings.clone());

        fs::write(&song, "").unwrap();
        let locked = party.reader.in_the_cloud.clone();
        locked
            .lock()
            .unwrap()
            .extend(is_locked.then(|| song.clone()));
        let copied = song.clone();
        party.reader.in_next_pause(move || {
            fs::write(copied, "Another").unwrap();
            locked.lock().unwrap().clear();
        });
        party.library.scan();
        assert_eq!(party.titles(), ["One"], "{is_locked}");
        assert_eq!(party.library.skipped(), [], "{is_locked}");
        assert_eq!(party.library.unavailable(), [""; 0], "{is_locked}");

        party.look();
        party.look();
        assert_eq!(party.titles(), ["Another"], "{is_locked}");
        assert_eq!(party.library.library.song_settings(&song), settings);
    }
}

/// A look sees the size of the link, which stays the same.
#[cfg(unix)]
#[test]
fn a_song_behind_a_link_is_read_when_it_is_whole() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    let link = folder.write_song("2", "");
    let song = folder.path().join("behind.song");
    fs::rename(&link, &song).unwrap();
    std::os::unix::fs::symlink(&song, link).unwrap();
    party
        .reader
        .in_next_pause(move || fs::write(song, "Two").unwrap());
    party.look();
    party.look();
    assert_eq!(party.titles(), ["One"]);
    assert_eq!(party.library.skipped(), []);
    party.look();
    assert_eq!(party.titles(), ["One", "Two"]);
}

#[test]
fn a_song_whose_second_file_is_still_to_come_is_not_skipped() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut party = start_again(&folder);
    let new = folder.write_song("2", "Two").with_extension("words");
    fs::remove_file(&new).unwrap();
    party
        .reader
        .in_next_pause(move || fs::write(new, "la la").unwrap());
    assert_eq!(party.library.scan(), ONE_SONG);
    assert_eq!(party.library.skipped(), []);
    party.look();
    assert_eq!(party.titles(), ["One", "Two"]);
}

#[test]
fn only_a_file_that_cannot_be_read_makes_a_scan_wait() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    assert_eq!(reader.take_paused(), Duration::ZERO);

    for name in ["2", "3"] {
        folder.write_song(name, "");
    }
    let scanned = library.scan();
    assert_eq!((scanned.songs, scanned.skipped), (1, 2));
    assert_eq!(reader.take_paused(), Duration::from_secs(2));
    let skipped = |name: &str| (name.to_owned(), "empty".to_owned());
    assert_eq!(library.skipped(), [skipped("2"), skipped("3")]);

    // They are known now.
    assert_eq!(library.scan(), scanned);
    assert_eq!(reader.take_paused(), Duration::ZERO);
}

#[test]
fn a_file_that_is_whole_and_cannot_be_read_is_skipped() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "One");
    let reader = TestReader::default();
    reader.in_the_cloud.lock().unwrap().insert(song);
    let library = TestLibrary::with_songs(&folder, &reader);
    let skipped = ("1".to_owned(), "in the cloud".to_owned());
    assert_eq!(library.skipped(), [skipped]);
}

#[test]
fn songs_can_be_sung_and_added_while_a_scan_waits() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("2", "");
    let reader = TestReader::default();
    let (go_on, turn) = mpsc::channel::<()>();
    reader.in_next_pause(move || _ = turn.recv());
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    library.wait_until(|library| library.search("").len() == 1);

    let made = folder.write_song("3", "Three");
    library.library.read_song(&made);
    library.library.flush();
    go_on.send(()).unwrap();
    library.wait_until(|library| library.song(&made).is_some());
    let scanned = library.wait_for_scan();
    assert_eq!((scanned.songs, scanned.skipped), (1, 1));
}

#[test]
fn a_folder_that_is_removed_while_its_scan_waits_leaves_nothing() {
    let folder = TestFolder::new();
    folder.write_song("1", "");
    let reader = TestReader::default();
    let (is_waiting, waits) = mpsc::channel();
    let (go_on, turn) = mpsc::channel::<()>();
    reader.in_next_pause(move || {
        is_waiting.send(()).unwrap();
        _ = turn.recv();
    });
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    wait_for_signal(&waits);
    library.library.remove_folder(&folder.songs());
    library.wait_until(|library| library.folders().is_empty());
    go_on.send(()).unwrap();
    assert_eq!(library.wait_for_scan(), ScanProgress::default());
    assert_eq!(library.skipped(), []);
    // It does not wait to the end for nothing.
    assert!(reader.take_paused() < Duration::from_secs(1));
}

#[test]
fn a_library_closes_while_a_scan_waits() {
    let folder = TestFolder::new();
    folder.write_song("1", "");
    let reader = TestReader::default();
    let (is_waiting, waits) = mpsc::channel();
    let (go_on, turn) = mpsc::channel::<()>();
    reader.in_next_pause(move || {
        is_waiting.send(()).unwrap();
        _ = turn.recv();
    });
    let library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    wait_for_signal(&waits);
    drop(library);
    go_on.send(()).unwrap();
    // The scan has the other readers, until it ends.
    let end = Instant::now() + Duration::from_secs(60);
    while Arc::strong_count(&reader.cancels) > 1 {
        assert!(Instant::now() < end, "the scan goes on");
        std::thread::yield_now();
    }
    assert!(reader.take_paused() < Duration::from_secs(1));
}

#[test]
fn a_folder_that_goes_away_and_comes_back_keeps_its_songs() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("inner/2", "Two");
    let mut party = Party::new(&folder);
    let away = folder.path().join("away");
    fs::rename(folder.songs(), &away).unwrap();
    party.look();
    assert_eq!(party.titles(), ["One", "Two"]);
    assert_eq!(party.library.unavailable(), ["One", "Two"]);

    // The first look after it is back is enough.
    fs::rename(&away, folder.songs()).unwrap();
    party.look();
    party.library.library.update();
    assert_eq!(party.library.unavailable(), Vec::<String>::new());
    assert!(party.reader.take_reads().is_empty());
}

#[test]
fn a_folder_says_how_many_songs_it_has_and_whether_it_is_there() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("inner/2", "Two");
    folder.write_song("inner/3", "Three");
    // One that is no song does not count.
    folder.write_song("4", "");
    let mut party = Party::new(&folder);
    let state = |path: PathBuf, songs, is_available| Folder {
        path,
        songs,
        is_available,
    };
    let (songs, inner) = (folder.songs(), folder.songs().join("inner"));
    let library = &party.library.library;
    assert_eq!(library.folder_states(), [state(songs.clone(), 3, true)]);

    // Each song counts once, in the folder that looks after it.
    party.library.library.add_folder(&inner);
    party.library.wait_for_scan();
    party.look();
    let away = folder.path().join("away");
    fs::rename(&inner, &away).unwrap();
    party.look();
    party.library.library.update();
    let states = party.library.library.folder_states();
    let expected = [
        state(songs.clone(), 1, true),
        state(inner.clone(), 2, false),
    ];
    assert_eq!(states, expected);

    fs::rename(&away, &inner).unwrap();
    party.look();
    party.library.library.update();
    let states = party.library.library.folder_states();
    assert_eq!(states, [state(songs, 1, true), state(inner, 2, true)]);
}

#[test]
fn a_folder_that_was_taken_out_while_it_was_away_starts_anew() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    let away = folder.path().join("away");
    fs::rename(folder.songs(), &away).unwrap();
    party.look();
    party.library.library.update();
    assert!(!party.library.library.folder_states()[0].is_available);

    party.library.library.remove_folder(&folder.songs());
    party.library.wait_until(|it| it.folders().is_empty());
    fs::rename(&away, folder.songs()).unwrap();
    party.library.library.add_folder(&folder.songs());
    party.library.wait_for_scan();
    let states = party.library.library.folder_states();
    assert!(states[0].is_available && states[0].songs == 1);
}

#[test]
fn a_folder_that_was_away_at_the_start_is_found_again() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    drop(Party::new(&folder));
    let away = folder.path().join("away");
    fs::rename(folder.songs(), &away).unwrap();

    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    library.scan();
    let mut party = Party {
        library,
        reader,
        now: Instant::now(),
    };
    party.look();
    assert_eq!(party.library.unavailable(), ["One"]);
    fs::rename(&away, folder.songs()).unwrap();
    party.look();
    party.library.library.update();
    assert_eq!(party.library.unavailable(), Vec::<String>::new());
    assert!(party.reader.take_reads().is_empty());
}

#[test]
fn a_folder_inside_another_is_scanned_alone() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("inner/2", "Two");
    let mut party = Party::new(&folder);
    let inner = folder.songs().join("inner");
    party.library.library.add_folder(&inner);
    party.library.wait_for_scan();
    // The outer folder has less in it now, and the inner one is new.
    party.look();
    let scans = party.reader.scans();
    folder.write_song("inner/3", "Three");
    party.look();
    party.look();
    assert_eq!(party.titles(), ["One", "Three", "Two"]);
    assert_eq!(party.reader.scans(), scans + 1);
}

#[test]
fn a_folder_that_was_removed_is_not_looked_at() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut party = Party::new(&folder);
    party.library.library.remove_folder(&folder.songs());
    let scans = party.reader.scans();
    folder.write_song("2", "Two");
    party.look();
    party.look();
    assert_eq!(party.titles(), Vec::<String>::new());
    assert_eq!(party.reader.scans(), scans);
}
