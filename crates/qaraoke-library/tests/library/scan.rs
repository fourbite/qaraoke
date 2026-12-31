//! Folders with songs, scanned in the background.

use std::{fs, path::Path, time::SystemTime};

use crate::common::{TestFolder, TestLibrary, TestReader};
use qaraoke_library::{ScanProgress, SongSettings};

fn progress(songs: usize, added: usize, skipped: usize) -> ScanProgress {
    ScanProgress {
        songs,
        added,
        skipped,
    }
}

#[test]
fn songs_found_so_far_can_be_searched_during_the_scan() {
    let folder = TestFolder::new();
    folder.write_song("1", "Moon River");
    folder.write_song("2", "Moonlight");
    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.library.scan_progress(), None);

    library.library.add_folder(&folder.songs());
    library.wait_until(|library| library.scan_progress() == Some(progress(0, 0, 0)));
    assert_eq!(library.library.folders(), [folder.songs()]);
    turn.send(()).unwrap();
    library.wait_until(|library| library.scan_progress() == Some(progress(1, 1, 0)));
    assert_eq!(library.titles("moon"), ["Moon River"]);

    // A copy stays as it was.
    let copy = library.library.songs();
    turn.send(()).unwrap();
    assert_eq!(library.wait_for_scan(), progress(2, 2, 0));
    assert_eq!(library.library.scan_progress(), None);
    assert_eq!(library.titles("moon"), ["Moon River", "Moonlight"]);
    assert_eq!(copy.search("moon", 9).len(), 1);
    assert_eq!(library.library.songs().search("moon", 9).len(), 2);
}

#[test]
fn a_scan_does_not_hold_up_what_the_user_does() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "Moon River");
    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    library.wait_until(|library| library.scan_progress().is_some());

    // The scan waits for its turn all this time.
    library.library.edit_queue(|queue| queue.add(&song));
    library.library.flush();
    drop(library);
    drop(turn);

    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(library.library.queue().entries()[0].path, song);
}

#[test]
fn a_single_song_goes_before_the_rest_of_a_folder() {
    let folder = TestFolder::new();
    for (name, title) in [("1", "One"), ("2", "Two"), ("3", "Three"), ("4", "Four")] {
        folder.write_song(name, title);
    }
    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    reader.wait_for_read();
    // Somebody waits for the last one while the first one is read.
    library.library.read_song(&folder.songs().join("4.song"));
    library.library.flush();
    turn.send(()).unwrap();
    turn.send(()).unwrap();
    library.wait_until(|library| library.search("").len() == 2);
    assert_eq!(reader.take_reads(), ["1", "4"]);
    assert_eq!(library.titles(""), ["Four", "One"]);
    // It is no part of what the scan counts.
    assert_eq!(library.library.scan_progress(), Some(progress(1, 1, 0)));
    drop(turn);
    library.wait_for_scan();
    assert_eq!(library.titles(""), ["Four", "One", "Three", "Two"]);
}

#[test]
fn an_encoding_that_is_chosen_during_a_scan_stays() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let two = folder.write_song("2", "Two");
    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    reader.wait_for_read();
    let settings = SongSettings {
        encoding: Some("thai".to_owned()),
        ..SongSettings::default()
    };
    // The song is read by itself, and once more when the scan gets there.
    library.library.set_song_settings(&two, settings);
    library.library.flush();
    drop(turn);
    library.wait_for_scan();
    assert_eq!(library.titles("two"), ["Two (thai)"]);
    assert_eq!(reader.take_reads()[..2], ["1", "2"]);
}

#[test]
fn the_reader_hears_when_a_scan_starts() {
    let folder = TestFolder::new();
    folder.write_song("a/1", "One");
    folder.write_song("b/2", "Two");
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    assert_eq!(reader.scans(), 1);
    library.scan();
    assert_eq!(reader.scans(), 2);
}

#[test]
fn finds_songs_in_inner_folders_and_ignores_other_files() {
    let folder = TestFolder::new();
    folder.write_song("a/b/1", "Deep");
    fs::write(folder.songs().join("notes.txt"), "not a song").unwrap();
    // macOS puts one beside each file on a USB drive.
    folder.write_song("a/b/._1", "Not a song");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    assert_eq!(library.titles(""), ["Deep"]);
    assert_eq!(library.skipped(), []);
    assert_eq!(library.scan(), progress(1, 0, 0));
}

#[test]
fn a_file_that_cannot_be_read_is_skipped_with_its_reason() {
    let folder = TestFolder::new();
    let empty = folder.write_song("1", "");
    let lonely = folder.write_song("2", "Lonely");
    folder.write_song("3", "Fine");
    let words = lonely.with_extension("words");
    fs::remove_file(&words).unwrap();
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    let skipped = |name: &str, reason: &str| (name.to_owned(), reason.to_owned());
    assert_eq!(
        library.skipped(),
        [skipped("1", "empty"), skipped("2", "no words")]
    );
    assert_eq!(library.titles(""), ["Fine"]);
    reader.take_reads();

    // A file that did not change is not read again to find out that it is still broken.
    assert_eq!(library.scan(), progress(1, 0, 2));
    assert!(reader.take_reads().is_empty());

    fs::write(&empty, "Not empty").unwrap();
    fs::write(&words, "la").unwrap();
    assert_eq!(library.scan(), progress(3, 2, 0));
    assert_eq!(library.skipped(), []);
    assert_eq!(library.titles(""), ["Fine", "Lonely", "Not empty"]);

    fs::write(&empty, "").unwrap();
    assert_eq!(library.scan(), progress(2, 0, 1));
    assert_eq!(library.titles(""), ["Fine", "Lonely"]);
}

#[test]
fn scanning_again_reads_only_what_changed() {
    let folder = TestFolder::new();
    let first = folder.write_song("1", "One");
    let second = folder.write_song("2", "Two");
    folder.write_song("3", "Three");
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    assert_eq!(reader.take_reads(), ["1", "2", "3"]);

    // Also after the app was closed.
    drop(library);
    library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.library.folders(), [folder.songs()]);
    assert_eq!(library.scan(), progress(3, 0, 0));
    assert!(reader.take_reads().is_empty());

    folder.write_song("4", "Four");
    fs::write(&first, "Another").unwrap();
    fs::write(second.with_extension("words"), "other words").unwrap();
    assert_eq!(library.scan(), progress(4, 1, 0));
    assert_eq!(reader.take_reads(), ["1", "2", "4"]);
    assert_eq!(library.titles(""), ["Another", "Four", "Three", "Two"]);

    // The same size, at another time.
    fs::write(&first, "Changed").unwrap();
    let file = fs::File::options().write(true).open(&first).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    library.scan();
    assert_eq!(reader.take_reads(), ["1"]);
    assert_eq!(library.titles("changed"), ["Changed"]);
}

#[test]
fn songs_that_are_gone_are_removed_and_their_settings_stay() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "One");
    folder.write_song("2", "Two");
    folder.write_song("inner/3", "Three");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    let settings = SongSettings {
        key: -3,
        ..SongSettings::default()
    };
    library.library.set_song_settings(&song, settings.clone());

    fs::remove_file(&song).unwrap();
    fs::remove_dir_all(folder.songs().join("inner")).unwrap();
    assert_eq!(library.scan(), progress(1, 0, 0));
    assert_eq!(library.titles(""), ["Two"]);
    assert_eq!(library.library.song(&song), None);
    drop(library);

    let mut library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(library.titles(""), ["Two"]);
    folder.write_song("1", "One");
    library.scan();
    assert_eq!(library.titles(""), ["One", "Two"]);
    assert_eq!(library.library.song_settings(&song), settings);
}

#[test]
fn a_folder_that_is_not_connected_keeps_its_songs() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("2", "");
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    assert_eq!(library.unavailable(), Vec::<String>::new());
    let away = folder.path().join("away");
    fs::rename(folder.songs(), &away).unwrap();

    assert_eq!(library.scan(), progress(0, 0, 0));
    assert_eq!(library.unavailable(), ["One"]);
    assert_eq!(library.skipped().len(), 1);
    drop(library);
    let mut library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.unavailable(), ["One"]);

    fs::rename(&away, folder.songs()).unwrap();
    reader.take_reads();
    assert_eq!(library.scan(), progress(1, 0, 1));
    assert_eq!(library.unavailable(), Vec::<String>::new());
    assert!(reader.take_reads().is_empty());
    drop(library);
    let library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.unavailable(), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn an_inner_folder_that_cannot_be_listed_keeps_its_songs() {
    use std::os::unix::fs::PermissionsExt;

    let folder = TestFolder::new();
    folder.write_song("closed/1", "Closed");
    let open = folder.write_song("open/2", "Open");
    folder.write_song("open/3", "Also open");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());

    let closed = folder.songs().join("closed");
    let allow = |mode| fs::set_permissions(&closed, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    fs::remove_file(open).unwrap();
    library.scan();
    allow(0o755);
    assert_eq!(library.titles(""), ["Also open", "Closed"]);
    assert_eq!(library.unavailable(), ["Closed"]);
}

#[test]
fn a_drive_that_goes_away_during_the_scan_keeps_its_songs() {
    let folder = TestFolder::new();
    let changed = folder.write_song("1", "One");
    folder.write_song("2", "Two");
    drop(TestLibrary::with_songs(&folder, &TestReader::default()));
    fs::write(&changed, "Changed").unwrap();

    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.scan();
    reader.wait_for_read();
    let away = folder.path().join("away");
    fs::rename(folder.songs(), &away).unwrap();
    drop(turn);
    library.wait_for_scan();
    assert_eq!(library.unavailable(), ["One", "Two"]);
    assert_eq!(library.skipped(), []);

    fs::rename(&away, folder.songs()).unwrap();
    assert_eq!(library.scan(), progress(2, 0, 0));
    assert_eq!(library.titles(""), ["Changed", "Two"]);
    assert_eq!(library.unavailable(), Vec::<String>::new());
}

/// Two songs that did not change and one that did. The folder goes away while that one is read, by a
/// reader that takes this for a mistake in the songs.
fn lose_the_folder_during_a_read(folder: &TestFolder) -> TestLibrary {
    let changed = folder.write_song("1", "One");
    folder.write_song("2", "Two");
    folder.write_song("3", "Three");
    drop(TestLibrary::with_songs(folder, &TestReader::default()));
    fs::write(&changed, "Changed").unwrap();

    let (mut reader, turn) = TestReader::with_turns();
    reader.is_careless = true;
    let mut library = TestLibrary::open(folder, &reader);
    library.library.scan();
    reader.wait_for_read();
    fs::rename(folder.songs(), folder.path().join("away")).unwrap();
    drop(turn);
    library.wait_for_scan();
    library
}

#[test]
fn songs_without_their_second_file_stay_when_the_drive_went_away() {
    let folder = TestFolder::new();
    let library = lose_the_folder_during_a_read(&folder);
    for name in ["2.song", "3.song"] {
        let song = library.library.song(&folder.songs().join(name));
        assert!(song.is_some_and(|song| !song.is_available), "{name}");
    }
}

#[test]
fn a_song_that_really_lost_its_second_file_is_removed() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "One");
    folder.write_song("2", "Two");
    let mut reader = TestReader::default();
    reader.is_careless = true;
    let mut library = TestLibrary::with_songs(&folder, &reader);
    fs::remove_file(song.with_extension("words")).unwrap();
    assert_eq!(library.scan(), progress(1, 0, 0));
    assert_eq!(library.titles(""), ["Two"]);
}

#[test]
fn a_song_that_breaks_because_the_drive_went_away_is_not_skipped() {
    let folder = TestFolder::new();
    let mut library = lose_the_folder_during_a_read(&folder);
    assert_eq!(library.skipped(), []);
    let song = library.library.song(&folder.songs().join("1.song"));
    assert!(song.is_some_and(|song| !song.is_available));

    fs::rename(folder.path().join("away"), folder.songs()).unwrap();
    assert_eq!(library.scan(), progress(3, 0, 0));
    assert_eq!(library.titles(""), ["Changed", "Three", "Two"]);
    assert_eq!(library.unavailable(), Vec::<String>::new());
}

#[test]
fn a_song_that_loses_its_second_file_during_the_read_is_tried_again() {
    let folder = TestFolder::new();
    let words = folder.write_song("1", "One").with_extension("words");
    let (mut reader, turn) = TestReader::with_turns();
    reader.is_careless = true;
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    reader.wait_for_read();
    let away = folder.path().join("away");
    fs::rename(&words, &away).unwrap();
    drop(turn);
    library.wait_for_scan();
    assert_eq!(library.skipped(), [("1".to_owned(), "broken".to_owned())]);

    // The same file as before, so nothing but the failed read tells the two scans apart.
    fs::rename(&away, &words).unwrap();
    assert_eq!(library.scan(), progress(1, 1, 0));
    assert_eq!(library.skipped(), []);
}

#[test]
fn a_song_that_is_not_listed_stays_when_its_folder_went_away() {
    let folder = TestFolder::new();
    let changed = folder.write_song("inner/1", "One");
    let removed = folder.write_song("inner/2", "Two");
    drop(TestLibrary::with_songs(&folder, &TestReader::default()));
    fs::write(&changed, "Changed").unwrap();
    fs::remove_file(removed).unwrap();

    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.scan();
    reader.wait_for_read();
    let (inner, away) = (folder.songs().join("inner"), folder.path().join("away"));
    fs::rename(&inner, &away).unwrap();
    drop(turn);
    library.wait_for_scan();
    assert_eq!(library.unavailable(), ["One", "Two"]);

    fs::rename(&away, &inner).unwrap();
    library.scan();
    assert_eq!(library.titles(""), ["Changed"]);
}

#[test]
fn a_reader_that_panics_skips_one_file_and_goes_on() {
    let folder = TestFolder::new();
    folder.write_song("a/1", "One");
    let bad = folder.write_song("a/2", "panic");
    folder.write_song("a/3", "Three");
    fs::write(folder.songs().join("a/4.panic"), "").unwrap();
    folder.write_song("b/5", "Five");
    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs().join("a"));
    assert_eq!(library.wait_for_scan(), progress(2, 2, 2));
    let skipped = |name: &str| (name.to_owned(), "panic".to_owned());
    assert_eq!(library.skipped(), [skipped("2"), skipped("4")]);

    library.library.add_folder(&folder.songs().join("b"));
    assert_eq!(library.wait_for_scan(), progress(1, 1, 0));
    assert_eq!(library.titles(""), ["Five", "One", "Three"]);
    assert_eq!(reader.take_reads(), ["1", "2", "3", "5"]);

    // It would panic again, so it is not read again before it changes.
    assert_eq!(library.scan(), progress(3, 0, 2));
    assert!(reader.take_reads().is_empty());
    fs::write(&bad, "Two").unwrap();
    assert_eq!(library.scan(), progress(4, 1, 1));
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_opened_for_a_while_is_tried_again() {
    use std::os::unix::fs::PermissionsExt;

    let folder = TestFolder::new();
    let known = folder.write_song("1", "One");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    let new = folder.write_song("2", "Two");
    fs::write(&known, "Changed").unwrap();
    let allow = |mode| {
        for path in [&known, &new] {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        }
    };

    allow(0o000);
    library.scan();
    assert_eq!(library.unavailable(), ["One"]);
    assert_eq!(
        library.skipped(),
        [("2".to_owned(), "unreadable".to_owned())]
    );
    allow(0o644);
    assert_eq!(library.scan(), progress(2, 1, 0));
    assert_eq!(library.titles(""), ["Changed", "Two"]);
    assert_eq!(library.unavailable(), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn a_link_back_to_the_folder_does_not_go_round() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    std::os::unix::fs::symlink(folder.songs(), folder.songs().join("again")).unwrap();
    let library = TestLibrary::with_songs(&folder, &TestReader::default());
    assert_eq!(library.titles(""), ["One"]);
}

#[test]
fn removing_a_folder_removes_its_songs() {
    let folder = TestFolder::new();
    folder.write_song("a/1", "One");
    folder.write_song("ab/2", "Two");
    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    for name in ["a", "ab"] {
        library.library.add_folder(&folder.songs().join(name));
        library.wait_for_scan();
    }
    assert_eq!(library.titles(""), ["One", "Two"]);

    let removed = folder.songs().join("a");
    library.library.remove_folder(&removed);
    library.wait_until(|library| library.folders().len() == 1);
    assert_eq!(library.titles(""), ["Two"]);
    library.scan();
    drop(library);
    let library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.titles(""), ["Two"]);
    assert_eq!(library.library.folders(), [folder.songs().join("ab")]);
}

#[test]
fn a_folder_that_is_removed_during_its_scan_leaves_nothing() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("2", "Two");
    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    turn.send(()).unwrap();
    library.wait_until(|library| library.song(&folder.songs().join("1.song")).is_some());
    library.library.remove_folder(&folder.songs());
    library.wait_until(|library| library.folders().is_empty());
    assert_eq!(library.titles(""), Vec::<String>::new());

    drop(turn);
    library.wait_for_scan();
    assert_eq!(library.titles(""), Vec::<String>::new());
}

#[test]
fn a_folder_that_is_added_again_during_its_scan_is_scanned_anew() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("2", "Two");
    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    library.library.add_folder(&folder.songs());
    reader.wait_for_read();
    library.library.remove_folder(&folder.songs());
    library.library.add_folder(&folder.songs());
    library.library.flush();
    drop(turn);
    library.wait_for_scan();
    assert_eq!(library.titles(""), ["One", "Two"]);
    // The first scan stopped after the song it was reading.
    assert_eq!(reader.take_reads(), ["1", "1", "2"]);
}

#[test]
fn removing_a_folder_that_waits_leaves_the_others_waiting() {
    let folder = TestFolder::new();
    let (reader, turn) = TestReader::with_turns();
    let mut library = TestLibrary::open(&folder, &reader);
    let inner = |name: &str| folder.songs().join(name);
    for name in ["a", "b", "c"] {
        folder.write_song(&format!("{name}/{name}"), name);
        library.library.add_folder(&inner(name));
    }
    reader.wait_for_read();
    library.library.remove_folder(&inner("b"));
    library.library.flush();
    drop(turn);
    assert_eq!(library.wait_for_scan(), progress(2, 2, 0));
    assert_eq!(library.titles(""), ["a", "c"]);
    assert_eq!(reader.take_reads(), ["a", "c"]);
}

#[test]
fn a_folder_inside_another_is_scanned_once() {
    let folder = TestFolder::new();
    folder.write_song("1", "Outer");
    folder.write_song("inner/2", "Inner");
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    let inner = folder.songs().join("inner");
    library.library.add_folder(&inner);
    assert_eq!(library.wait_for_scan(), progress(1, 0, 0));
    assert_eq!(library.scan(), progress(2, 0, 0));

    // The inner one is on a drive of its own, say.
    let away = folder.path().join("away");
    fs::rename(&inner, &away).unwrap();
    library.scan();
    assert_eq!(library.unavailable(), ["Inner"]);
    fs::rename(&away, &inner).unwrap();

    // The outer one still has these songs.
    library.library.remove_folder(&inner);
    library.wait_until(|library| library.folders().len() == 1);
    assert_eq!(library.titles(""), ["Inner", "Outer"]);
    assert_eq!(library.scan(), progress(2, 0, 0));
    assert_eq!(library.unavailable(), Vec::<String>::new());
    assert_eq!(reader.take_reads(), ["1", "2"]);
}

#[test]
fn a_song_leaves_with_its_folder_unless_another_one_has_it() {
    let folder = TestFolder::new();
    let outer = folder.write_song("1", "Outer");
    let inner_song = folder.write_song("inner/2", "Inner");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    let inner = folder.songs().join("inner");
    library.library.add_folder(&inner);
    library.wait_for_scan();
    let leaves = |folder: &Path, song: &Path| library.library.leaves_with(folder, song);
    assert!(leaves(&folder.songs(), &outer));
    assert!(!leaves(&folder.songs(), &inner_song));
    assert!(!leaves(&inner, &inner_song));
    assert!(!leaves(&inner, &outer));
    // Nobody took it from a folder of the library.
    assert!(!leaves(&inner, Path::new("/elsewhere/3.song")));
}

#[test]
fn adding_a_folder_twice_keeps_one() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    library.library.add_folder(&folder.songs().join(""));
    assert_eq!(library.wait_for_scan(), progress(1, 0, 0));
    assert_eq!(library.library.folders(), [folder.songs()]);
}

#[test]
fn another_encoding_reads_the_song_again_and_is_kept() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "One");
    folder.write_song("2", "Two");
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    reader.take_reads();

    let settings = SongSettings {
        encoding: Some("windows-874".to_owned()),
        ..SongSettings::default()
    };
    library.library.set_song_settings(&song, settings.clone());
    library.wait_until(|library| library.song(&song).unwrap().title == "One (windows-874)");
    library.scan();
    assert_eq!(reader.take_reads(), ["1"]);

    // The choice changes while the song is being read.
    let (slow, turn) = TestReader::with_turns();
    fs::write(&song, "Changed").unwrap();
    drop(library);
    let mut library = TestLibrary::open(&folder, &slow);
    library.library.scan();
    slow.wait_for_read();
    let settings = SongSettings {
        encoding: Some("utf-8".to_owned()),
        ..settings
    };
    library.library.set_song_settings(&song, settings.clone());
    library.library.flush();
    drop(turn);
    library.wait_until(|library| library.song(&song).unwrap().title == "Changed (utf-8)");
    drop(library);
    let mut library = TestLibrary::open(&folder, &reader);

    // Another setting has nothing to do with the file.
    let settings = SongSettings { key: 2, ..settings };
    library.library.set_song_settings(&song, settings);
    library.scan();
    assert!(reader.take_reads().is_empty());
}

#[cfg(unix)]
#[test]
fn a_song_that_cannot_be_opened_for_its_new_encoding_stays() {
    use std::os::unix::fs::PermissionsExt;

    let folder = TestFolder::new();
    let song = folder.write_song("1", "One");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    fs::set_permissions(&song, fs::Permissions::from_mode(0o000)).unwrap();
    let settings = SongSettings {
        encoding: Some("utf-8".to_owned()),
        ..SongSettings::default()
    };
    library.library.set_song_settings(&song, settings);
    library.wait_until(|library| library.song(&song).is_none_or(|song| !song.is_available));
    assert_eq!(library.unavailable(), ["One"]);
    assert_eq!(library.skipped(), []);
}

#[test]
fn a_song_outside_every_folder_is_not_added() {
    let folder = TestFolder::new();
    let outside = folder.write_song("outside/1", "Outside");
    folder.write_song("inside/2", "Inside");
    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    let settings = SongSettings {
        encoding: Some("utf-8".to_owned()),
        ..SongSettings::default()
    };
    library.library.set_song_settings(&outside, settings);
    library.library.add_folder(&folder.songs().join("inside"));
    assert_eq!(library.wait_for_scan(), progress(1, 1, 0));
    assert_eq!(reader.take_reads(), ["1", "2"]);
    assert_eq!(library.titles(""), ["Inside"]);
}

#[test]
fn a_file_from_before_1970_is_read_once() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "One");
    let file = fs::File::options().write(true).open(song).unwrap();
    let before = SystemTime::UNIX_EPOCH - std::time::Duration::from_secs(1000);
    file.set_modified(before).unwrap();
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    library.scan();
    assert_eq!(reader.take_reads(), ["1"]);
}

#[test]
fn song_files_are_never_changed() {
    let folder = TestFolder::new();
    let song = folder.write_song("a/1", "One");
    folder.write_song("2", "");
    let before = everything_in(&folder.songs());

    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    let settings = SongSettings {
        encoding: Some("utf-8".to_owned()),
        ..SongSettings::default()
    };
    library.library.set_song_settings(&song, settings);
    library.library.edit_queue(|queue| queue.add(&song));
    library.scan();
    library.library.remove_folder(&folder.songs());
    library.library.flush();
    drop(library);
    assert_eq!(everything_in(&folder.songs()), before);
}

/// Every file with its bytes and the time of its last change.
fn everything_in(folder: &Path) -> Vec<(std::path::PathBuf, Vec<u8>, SystemTime)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(everything_in(&path));
        } else {
            let changed = fs::metadata(&path).unwrap().modified().unwrap();
            files.push((path.clone(), fs::read(path).unwrap(), changed));
        }
    }
    files.sort();
    files
}

#[test]
fn a_song_can_be_read_without_a_scan() {
    let folder = TestFolder::new();
    let reader = TestReader::default();
    let mut library = TestLibrary::with_songs(&folder, &reader);
    let song = folder.write_song("new", "Moon River");
    library.library.read_song(&song);
    library.wait_until(|library| library.song(&song).is_some());
    assert_eq!(library.titles("moon"), ["Moon River"]);
}
