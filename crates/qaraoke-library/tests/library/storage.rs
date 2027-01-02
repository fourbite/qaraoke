//! What the user chose, kept through a kill and a damaged database.

use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    time::Instant,
};

use crate::common::{TestFolder, TestLibrary, TestReader};
use qaraoke_library::{Library, News, OpenError, SongSettings};

const DATABASE: &str = "library.db";

fn settings() -> SongSettings {
    SongSettings {
        key: -12,
        speed: 150,
        has_guide_melody: false,
        guide_channel: Some(16),
        lyric_offset_ms: -1000,
        encoding: Some("windows-874".to_owned()),
    }
}

fn choose_things(library: &mut Library) {
    library.set_song_settings(Path::new("/a.kar"), settings());
    library.set_setting("volume", "1");
    library.set_setting("volume", "80");
    library.edit_queue(|queue| {
        for name in ["/a.kar", "/b.kar", "/c.kar", "/a.kar"] {
            queue.add(Path::new(name));
        }
    });
    library.edit_queue(|queue| queue.remove(queue.entries()[1].id));
}

fn check_things(library: &Library) {
    assert_eq!(library.song_settings(Path::new("/a.kar")), settings());
    assert_eq!(
        library.song_settings(Path::new("/b.kar")),
        SongSettings::default()
    );
    assert_eq!(library.setting("volume"), Some("80"));
    assert_eq!(library.setting("other"), None);
    let queue = library.queue().entries().iter();
    let paths: Vec<_> = queue.map(|entry| entry.path.to_str().unwrap()).collect();
    assert_eq!(paths, ["/a.kar", "/c.kar", "/a.kar"]);
}

/// Not a test by itself: the one below starts it as a second process and kills it.
#[test]
#[ignore = "started by another test"]
fn choose_things_and_wait_to_be_killed() {
    let folder = std::env::var_os("QARAOKE_TEST_FOLDER").unwrap();
    let folder = Path::new(&folder);
    let mut library = TestLibrary::try_open(&folder.join("data"), &TestReader::default()).unwrap();
    library.library.add_folder(&folder.join("songs"));
    library.wait_for_scan();
    choose_things(&mut library.library);
    library.library.flush();
    println!("\nsaved");
    loop {
        std::thread::park();
    }
}

#[test]
fn everything_survives_a_kill() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "--nocapture"])
        .arg("storage::choose_things_and_wait_to_be_killed")
        .env("QARAOKE_TEST_FOLDER", folder.path())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let is_saved = lines.any(|line| line.unwrap() == "saved");
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(is_saved);

    let library = TestLibrary::open(&folder, &TestReader::default());
    check_things(&library.library);
    assert_eq!(library.library.folders(), [folder.songs()]);
    assert_eq!(library.titles(""), ["One"]);
}

#[test]
fn a_song_without_settings_is_sung_as_it_is() {
    let folder = TestFolder::new();
    let library = TestLibrary::open(&folder, &TestReader::default());
    let as_it_is = SongSettings {
        key: 0,
        speed: 100,
        has_guide_melody: true,
        guide_channel: None,
        lyric_offset_ms: 0,
        encoding: None,
    };
    assert_eq!(library.library.song_settings(Path::new("/a.kar")), as_it_is);
}

#[test]
fn closing_saves_everything() {
    let folder = TestFolder::new();
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    choose_things(&mut library.library);
    check_things(&library.library);
    drop(library);
    check_things(&TestLibrary::open(&folder, &TestReader::default()).library);
}

/// A change that was refused is not lost, and goes to the disk with the next one that can.
#[test]
fn changes_that_were_not_saved_are_saved_later() {
    let folder = TestFolder::new();
    drop(TestLibrary::open(&folder, &TestReader::default()));
    let database = rusqlite::Connection::open(folder.data().join(DATABASE)).unwrap();
    // Nothing with a new setting is saved until this one is there too, which is looked at when all of it is written.
    database
        .execute_batch(
            "CREATE TABLE needs (room TEXT REFERENCES settings (name) DEFERRABLE INITIALLY DEFERRED);
             CREATE TRIGGER full AFTER INSERT ON settings BEGIN INSERT INTO needs VALUES ('room'); END",
        )
        .unwrap();
    drop(database);

    let mut library = TestLibrary::open(&folder, &TestReader::default());
    let look = |library: &TestLibrary| {
        library.library.look(Instant::now(), false);
        library.library.flush();
    };
    assert!(library.library.is_saved());
    // There is nothing to do yet, so nobody hears of it.
    look(&library);
    assert!(!library.take_signals());
    library.library.set_setting("volume", "80");
    assert!(matches!(library.wait_for_news(), News::NotSaved(_)));
    assert!(!library.library.is_saved());
    look(&library);
    library.library.update();
    assert!(!library.library.is_saved(), "there is still no room");
    library.library.set_setting("room", "yes");
    library.wait_until(Library::is_saved);
    drop(library);
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(library.library.setting("volume"), Some("80"));
    assert_eq!(library.library.settings().len(), 2);
}

/// Damages the database of a library with a song, and checks that it is moved and replaced.
fn check_replaced(damage: impl Fn(&Path)) {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    drop(TestLibrary::with_songs(&folder, &TestReader::default()));
    let database = folder.data().join(DATABASE);

    for number in 1..=2 {
        damage(&database);
        let bytes = fs::read(&database).unwrap();
        let mut library = TestLibrary::open(&folder, &TestReader::default());
        let moved = folder.data().join(format!("library-damaged-{number}.db"));
        assert_eq!(
            library.wait_for_news(),
            News::DatabaseReplaced(moved.clone())
        );
        assert_eq!(fs::read(&moved).unwrap(), bytes);

        assert_eq!(library.titles(""), Vec::<String>::new());
        library.library.add_folder(&folder.songs());
        library.wait_for_scan();
        choose_things(&mut library.library);
        drop(library);
        let library = TestLibrary::open(&folder, &TestReader::default());
        check_things(&library.library);
        assert_eq!(library.titles(""), ["One"]);
    }
}

#[test]
fn a_file_that_is_no_database_is_replaced() {
    check_replaced(|database| fs::write(database, [0xA5; 5000]).unwrap());
}

#[test]
fn an_empty_file_is_replaced() {
    check_replaced(|database| fs::write(database, "").unwrap());
}

#[test]
fn a_damaged_database_keeps_its_log() {
    let folder = TestFolder::new();
    drop(TestLibrary::open(&folder, &TestReader::default()));
    let database = folder.data().join(DATABASE);
    fs::write(&database, [0xA5; 5000]).unwrap();
    fs::write(folder.data().join("library.db-wal"), "the last changes").unwrap();
    drop(TestLibrary::open(&folder, &TestReader::default()));
    let log = folder.data().join("library-damaged-1.db-wal");
    assert_eq!(fs::read(log).unwrap(), b"the last changes");
}

#[test]
fn a_cut_off_database_is_replaced() {
    check_replaced(|database| {
        let bytes = fs::read(database).unwrap();
        fs::write(database, &bytes[..bytes.len() / 2]).unwrap();
    });
}

#[test]
fn a_database_with_a_broken_page_is_replaced() {
    check_replaced(|database| {
        let mut bytes = fs::read(database).unwrap();
        // The last page of 4096 bytes. The first one, with the list of tables, is fine.
        let last = bytes.len() - 4096;
        bytes[last..].fill(0xA5);
        fs::write(database, bytes).unwrap();
    });
}

#[test]
fn a_database_without_one_of_its_tables_is_replaced() {
    check_replaced(|database| {
        let connection = rusqlite::Connection::open(database).unwrap();
        connection.execute_batch("DROP TABLE queue").unwrap();
    });
}

#[test]
fn a_database_without_one_of_its_columns_is_replaced() {
    check_replaced(|database| {
        let connection = rusqlite::Connection::open(database).unwrap();
        let sql = "ALTER TABLE scanned DROP COLUMN artist";
        connection.execute_batch(sql).unwrap();
    });
    check_replaced(|database| {
        let connection = rusqlite::Connection::open(database).unwrap();
        let sql = "ALTER TABLE settings RENAME COLUMN value TO other";
        connection.execute_batch(sql).unwrap();
    });
}

#[test]
fn a_database_with_an_error_that_is_no_damage_stays() {
    let folder = TestFolder::new();
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    choose_things(&mut library.library);
    drop(library);
    let database = folder.data().join(DATABASE);
    let set_version = |version| {
        let connection = rusqlite::Connection::open(&database).unwrap();
        let result = connection.pragma_update(None, "user_version", version);
        result.unwrap();
    };

    let connection = rusqlite::Connection::open(&database).unwrap();
    let version = connection.pragma_query_value(None, "user_version", |row| row.get(0));
    let version: i32 = version.unwrap();
    drop(connection);

    // Making the tables again fails, with the code that SQLite has for everything without its own.
    set_version(0);
    let error = TestLibrary::try_open(&folder.data(), &TestReader::default()).err();
    assert!(matches!(error, Some(OpenError::Database(_))), "{error:?}");
    assert!(!folder.data().join("library-damaged-1.db").exists());
    set_version(version);
    check_things(&TestLibrary::open(&folder, &TestReader::default()).library);
}

#[test]
fn a_database_from_a_newer_version_stays() {
    let folder = TestFolder::new();
    drop(TestLibrary::open(&folder, &TestReader::default()));
    let database = folder.data().join(DATABASE);
    let connection = rusqlite::Connection::open(&database).unwrap();
    connection.pragma_update(None, "user_version", 999).unwrap();
    drop(connection);

    let error = TestLibrary::try_open(&folder.data(), &TestReader::default()).err();
    assert!(matches!(error, Some(OpenError::Newer)), "{error:?}");
    let text = "the library was made by a newer version of the app";
    assert_eq!(error.unwrap().to_string(), text);
    assert!(database.exists());
    assert!(!folder.data().join("library-damaged-1.db").exists());
}

#[test]
fn a_database_in_use_stays() {
    let folder = TestFolder::new();
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    let error = TestLibrary::try_open(&folder.data(), &TestReader::default()).err();
    assert!(matches!(error, Some(OpenError::InUse)), "{error:?}");
    let text = "the library is open in another window of the app";
    assert_eq!(error.unwrap().to_string(), text);
    choose_things(&mut library.library);
    drop(library);
    check_things(&TestLibrary::open(&folder, &TestReader::default()).library);
}

#[test]
fn a_database_that_cannot_be_opened_stays() {
    let folder = TestFolder::new();
    let database = folder.data().join(DATABASE);
    fs::create_dir_all(database.join("a folder")).unwrap();
    let error = TestLibrary::try_open(&folder.data(), &TestReader::default()).err();
    assert!(matches!(error, Some(OpenError::Database(_))), "{error:?}");
    let text = error.unwrap().to_string();
    assert!(text.starts_with("the library cannot be opened: "));
    assert!(database.join("a folder").exists());
}

#[test]
fn a_data_folder_that_cannot_be_made_is_an_error() {
    let folder = TestFolder::new();
    let file = folder.path().join("file");
    fs::write(&file, "").unwrap();
    let error = TestLibrary::try_open(&file.join("data"), &TestReader::default()).err();
    assert!(matches!(error, Some(OpenError::Io(_))), "{error:?}");
    let text = error.unwrap().to_string();
    assert!(text.starts_with("the folder of the library cannot be used: "));
}

/// Makes the database one of version 3, which has no lyrics, and no times and scores in the history.
fn forget_lyrics(folder: &TestFolder) {
    let connection = rusqlite::Connection::open(folder.data().join(DATABASE)).unwrap();
    let sql = "
        ALTER TABLE scanned DROP COLUMN lyrics;
        ALTER TABLE history DROP COLUMN seconds;
        DROP TABLE digests;
        DROP TABLE made_here;
        DROP TABLE sharing;
        DROP TABLE left_behind;
        DROP TABLE last_look;
        DROP TABLE last_unread;
        ALTER TABLE favourites DROP COLUMN song;
        ALTER TABLE song_settings DROP COLUMN is_from_before;
        ALTER TABLE song_settings DROP COLUMN song;
        ALTER TABLE history DROP COLUMN song;
        DROP INDEX history_by_path;
        ALTER TABLE history DROP COLUMN score;
        PRAGMA user_version = 3;";
    connection.execute_batch(sql).unwrap();
}

#[test]
fn a_library_from_before_the_lyrics_gets_them_with_one_scan() {
    let folder = TestFolder::new();
    for name in ["1", "2"] {
        folder.write_song(name, &format!("Song {name}"));
        folder.write_words(name, &format!("Hello\nfrom number {name}"));
    }
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    choose_things(&mut library.library);
    assert_eq!(library.titles("number 2"), ["Song 2"]);
    drop(library);
    forget_lyrics(&folder);

    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    // The songs can be sung before the scan.
    assert_eq!(library.titles(""), ["Song 1", "Song 2"]);
    assert_eq!(library.titles("number"), Vec::<String>::new());
    let progress = library.scan();
    assert_eq!((progress.songs, progress.added), (2, 0));
    assert_eq!(library.titles("number 2"), ["Song 2"]);
    let song = folder.songs().join("2.song");
    let line = library.library.lyric_line(&song, "number 2");
    assert_eq!(line, Some("from number 2"));
    check_things(&library.library);
    drop(library);

    let mut library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.titles("number 2"), ["Song 2"]);
    let mut reads = reader.take_reads();
    reads.sort();
    assert_eq!(reads, ["1", "2"]);
    library.scan();
    assert_eq!(reader.take_reads(), Vec::<String>::new());
}

#[test]
fn a_song_that_is_away_during_the_update_gets_its_lyrics_when_it_is_back() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_words("1", "little star");
    drop(TestLibrary::with_songs(&folder, &TestReader::default()));
    forget_lyrics(&folder);
    let away = folder.path().join("away");
    fs::rename(folder.songs(), &away).unwrap();

    let mut library = TestLibrary::open(&folder, &TestReader::default());
    library.scan();
    assert_eq!(library.unavailable(), ["One"]);
    assert_eq!(library.titles("star"), Vec::<String>::new());
    fs::rename(&away, folder.songs()).unwrap();
    library.scan();
    assert_eq!(library.unavailable(), Vec::<String>::new());
    assert_eq!(library.titles("star"), ["One"]);
}

#[test]
fn files_that_an_older_reader_refused_are_read_again_once() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("2", "Two");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    choose_things(&mut library.library);
    drop(library);
    // As the older reader left it: the files did not change, and it could not read one of them.
    let connection = rusqlite::Connection::open(folder.data().join(DATABASE)).unwrap();
    let sql = "
        UPDATE scanned SET title = NULL, lyrics = NULL, skip_reason = 'times-cut-off'
            WHERE title = 'Two';
        ALTER TABLE history DROP COLUMN score;
        DROP TABLE digests;
        DROP TABLE made_here;
        DROP TABLE sharing;
        DROP TABLE left_behind;
        DROP TABLE last_look;
        DROP TABLE last_unread;
        ALTER TABLE favourites DROP COLUMN song;
        ALTER TABLE song_settings DROP COLUMN is_from_before;
        ALTER TABLE song_settings DROP COLUMN song;
        ALTER TABLE history DROP COLUMN song;
        DROP INDEX history_by_path;
        PRAGMA user_version = 5;";
    connection.execute_batch(sql).unwrap();
    drop(connection);

    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.titles(""), ["One"]);
    let progress = library.scan();
    assert_eq!((progress.songs, progress.added), (2, 1));
    assert_eq!(library.titles(""), ["One", "Two"]);
    // A later step wants to know what is in each file.
    assert_eq!(reader.take_reads(), ["1", "2"]);
    check_things(&library.library);
    drop(library);

    TestLibrary::open(&folder, &reader).scan();
    assert_eq!(reader.take_reads(), Vec::<String>::new());
}

/// Makes the database one of version 8, whose reader took NCN songs with their words behind the music, or of version 9,
/// whose reader ended a track at a start time that it could not read.
fn go_back(folder: &TestFolder, version: u8, more: &str) {
    let connection = rusqlite::Connection::open(folder.data().join(DATABASE)).unwrap();
    let sql = format!(
        "{more}
        DROP TABLE sharing;
        DROP TABLE left_behind;
        DROP TABLE last_look;
        DROP TABLE last_unread;
        ALTER TABLE favourites DROP COLUMN song;
        ALTER TABLE song_settings DROP COLUMN is_from_before;
        ALTER TABLE song_settings DROP COLUMN song;
        ALTER TABLE history DROP COLUMN song;
        PRAGMA user_version = {version};"
    );
    connection.execute_batch(&sql).unwrap();
}

#[test]
fn songs_with_a_code_and_cut_off_words_are_read_again_once() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("2", "Two\n\n1002");
    folder.write_song("3", "Three");
    folder.write_song("4", "Four");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    choose_things(&mut library.library);
    drop(library);
    let skipped = "
        UPDATE scanned SET title = NULL, lyrics = NULL, skip_reason = 'words-cut-off'
            WHERE title = 'Three';
        UPDATE scanned SET title = NULL, lyrics = NULL, skip_reason = 'no-lyrics'
            WHERE title = 'Four';";
    go_back(&folder, 8, skipped);

    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    library.scan();
    // Nothing changes for a song without a code, such as a .kar. A later step wants what else was skipped.
    assert_eq!(reader.take_reads(), ["2", "3", "4"]);
    check_things(&library.library);
    drop(library);

    TestLibrary::open(&folder, &reader).scan();
    assert_eq!(reader.take_reads(), Vec::<String>::new());
}

#[test]
fn a_song_that_is_refused_after_the_update_is_skipped_and_loses_nothing() {
    let folder = TestFolder::new();
    let song = folder.write_song("1", "One\n\n1001");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    // With another encoding it would be read again anyway.
    let settings = SongSettings {
        encoding: None,
        ..settings()
    };
    library.library.toggle_favourite(&song);
    library.library.add_sung(&song, None, 1000);
    library.library.set_song_settings(&song, settings.clone());
    library.library.edit_queue(|queue| queue.add(&song));
    drop(library);
    go_back(&folder, 8, "");

    let mut reader = TestReader::default();
    reader.refuses_codes = true;
    TestLibrary::open(&folder, &reader).scan();
    let library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.titles(""), Vec::<String>::new());
    assert_eq!(library.skipped(), [("1".to_owned(), "refused".to_owned())]);
    let library = &library.library;
    assert!(library.is_favourite(&song));
    assert_eq!(library.song_settings(&song), settings);
    assert_eq!(library.queue().entries()[0].path, song);
    assert_eq!(library.night().songs(), 1);
}

#[test]
fn a_song_of_a_helper_that_is_off_is_out_of_reach_after_the_update() {
    let folder = TestFolder::new();
    folder.write_other_song("1", "One\n\n1001");
    let reader = TestReader::default();
    reader.use_helper(Some("a"));
    drop(TestLibrary::with_songs(&folder, &reader));
    go_back(&folder, 8, "");
    reader.take_reads();

    reader.use_helper(None);
    let mut library = TestLibrary::open(&folder, &reader);
    library.scan();
    assert_eq!(library.unavailable(), ["One"]);
    reader.use_helper(Some("a"));
    library.scan();
    assert_eq!(library.titles(""), ["One"]);
    assert_eq!(library.unavailable(), [""; 0]);
    assert_eq!(reader.take_reads(), ["1"]);
}

#[test]
fn skipped_files_are_read_again_once_for_what_is_behind_a_start_time() {
    let folder = TestFolder::new();
    folder.write_song("1", "One\n\n1001");
    folder.write_song("2", "Two");
    drop(TestLibrary::with_songs(&folder, &TestReader::default()));
    let skipped = "
        UPDATE scanned SET title = NULL, lyrics = NULL, skip_reason = 'no-notes'
            WHERE title = 'Two';";
    go_back(&folder, 9, skipped);

    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    library.scan();
    assert_eq!(library.titles(""), ["One", "Two"]);
    assert_eq!(reader.take_reads(), ["2"]);
    drop(library);

    TestLibrary::open(&folder, &reader).scan();
    assert_eq!(reader.take_reads(), Vec::<String>::new());
}

#[test]
fn a_library_of_0_2_gets_the_scores_and_keeps_everything() {
    let folder = TestFolder::new();
    folder.write_song("1", "One");
    folder.write_song("2", "Two");
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    choose_things(&mut library.library);
    library.library.toggle_favourite(Path::new("/a.kar"));
    let sung = library
        .library
        .add_sung(Path::new("/a.kar"), Some("Aek"), 1000);
    library.library.set_heard(sung, 200);
    drop(library);
    // Version 6 has no scores, and does not know what is in the files.
    let connection = rusqlite::Connection::open(folder.data().join(DATABASE)).unwrap();
    let sql = "
        UPDATE scanned SET title = NULL, lyrics = NULL, skip_reason = 'times-cut-off'
            WHERE title = 'Two';
        ALTER TABLE history DROP COLUMN score;
        DROP TABLE digests;
        DROP TABLE made_here;
        DROP TABLE sharing;
        DROP TABLE left_behind;
        DROP TABLE last_look;
        DROP TABLE last_unread;
        ALTER TABLE favourites DROP COLUMN song;
        ALTER TABLE song_settings DROP COLUMN is_from_before;
        ALTER TABLE song_settings DROP COLUMN song;
        ALTER TABLE history DROP COLUMN song;
        DROP INDEX history_by_path;
        PRAGMA user_version = 6;";
    connection.execute_batch(sql).unwrap();
    drop(connection);

    let reader = TestReader::default();
    let mut library = TestLibrary::open(&folder, &reader);
    library.scan();
    assert_eq!(reader.take_reads(), ["1", "2"]);
    check_things(&library.library);
    assert!(library.library.is_favourite(Path::new("/a.kar")));
    assert_eq!(library.titles(""), ["One", "Two"]);
    assert_eq!(library.library.skipped().count(), 0);
    let night = library.library.night();
    assert_eq!((night.songs(), night.seconds()), (1, 200));
    assert_eq!(night.top_singer(), Some(("Aek", 1)));
    assert_eq!(night.best_scores(), []);
    let sung = library
        .library
        .add_sung(Path::new("/c.kar"), Some("Aek"), 1100);
    library.library.set_score(sung, 90);
    drop(library);

    let library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.library.night().best_scores(), [("Aek", 90)]);
}
