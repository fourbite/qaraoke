//! The night that the summary is about: where it begins, and that it goes away with the history.

use std::path::Path;

use crate::common::{TestFolder, TestLibrary, TestReader};
use qaraoke_library::Library;

const HOUR: i64 = 60 * 60;

fn open(folder: &TestFolder) -> TestLibrary {
    TestLibrary::open(folder, &TestReader::default())
}

fn sing(library: &mut Library, song: &str, singer: Option<&str>, at: i64, seconds: u32) {
    let id = library.add_sung(Path::new(song), singer, at);
    library.set_heard(id, seconds);
}

/// The number of songs, the seconds, and when it began.
fn night(library: &TestLibrary) -> (usize, u64, Option<i64>) {
    let night = library.library.night();
    (night.songs(), night.seconds(), night.began())
}

/// Checks something now and after a restart.
fn check_twice(folder: &TestFolder, library: TestLibrary, check: impl Fn(&TestLibrary)) {
    check(&library);
    drop(library);
    check(&open(folder));
}

#[test]
fn a_night_begins_after_six_hours_without_a_song() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    assert_eq!(night(&library), (0, 0, None));
    sing(&mut library.library, "a", None, HOUR, 200);
    // One second less is the same night.
    sing(&mut library.library, "b", None, 7 * HOUR - 1, 100);
    assert_eq!(night(&library), (2, 300, Some(HOUR)));
    drop(library);
    let mut library = open(&folder);
    assert_eq!(night(&library), (2, 300, Some(HOUR)));

    sing(&mut library.library, "c", None, 13 * HOUR - 1, 50);
    sing(&mut library.library, "a", None, 13 * HOUR, 10);
    check_twice(&folder, library, |library| {
        assert_eq!(night(library), (2, 60, Some(13 * HOUR - 1)));
    });
}

#[test]
fn a_clock_that_is_put_right_begins_a_night_and_a_small_step_back_does_not() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    sing(&mut library.library, "a", None, 1000 * HOUR, 200);
    sing(&mut library.library, "b", None, 10 * HOUR, 100);
    sing(&mut library.library, "c", None, 10 * HOUR - 60, 30);
    check_twice(&folder, library, |library| {
        assert_eq!(night(library), (2, 130, Some(10 * HOUR)));
    });
}

#[test]
fn a_song_that_goes_on_after_it_counted_has_all_of_its_time() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let id = library.library.add_sung(Path::new("a"), None, HOUR);
    assert_eq!(night(&library), (1, 0, Some(HOUR)));
    library.library.set_heard(id, 100);
    library.library.set_heard(id, 180);
    check_twice(&folder, library, |library| {
        assert_eq!(night(library), (1, 180, Some(HOUR)));
    });
}

#[test]
fn the_night_goes_away_with_the_history() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let id = library.library.add_sung(Path::new("a"), Some("Aek"), HOUR);
    library.library.clear_history();
    // The song was still on when somebody cleared the history.
    library.library.set_heard(id, 180);
    check_twice(&folder, library, |library| {
        assert_eq!(night(library), (0, 0, None));
        assert!(!library.library.has_history());
    });
}

#[test]
fn a_name_that_is_deleted_is_not_in_the_night() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    sing(&mut library.library, "a", Some("Aek"), HOUR, 100);
    sing(&mut library.library, "b", Some("Aek"), HOUR, 100);
    sing(&mut library.library, "c", Some("Malee"), HOUR, 100);
    assert_eq!(library.library.night().top_singer(), Some(("Aek", 2)));
    library.library.forget_singer("Aek");
    check_twice(&folder, library, |library| {
        assert_eq!(library.library.night().top_singer(), Some(("Malee", 1)));
        assert_eq!(night(library), (3, 300, Some(HOUR)));
    });
}

#[test]
fn a_library_from_before_the_times_keeps_its_history() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    sing(&mut library.library, "a", Some("Aek"), HOUR, 100);
    drop(library);
    let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    let sql = "
        ALTER TABLE history DROP COLUMN seconds;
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
        PRAGMA user_version = 4;";
    database.execute_batch(sql).unwrap();
    drop(database);

    let mut library = open(&folder);
    assert_eq!(night(&library), (1, 0, Some(HOUR)));
    assert_eq!(library.library.night().top_singer(), Some(("Aek", 1)));
    sing(&mut library.library, "b", None, HOUR, 70);
    check_twice(&folder, library, |library| {
        assert_eq!(night(library), (2, 70, Some(HOUR)));
    });
}

/// Every score in the history, in its order.
fn scores(folder: &TestFolder) -> Vec<Option<u8>> {
    let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    let mut rows = database
        .prepare("SELECT score FROM history ORDER BY id")
        .unwrap();
    let rows = rows.query_map([], |row| row.get(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn only_a_singer_with_a_name_has_a_score_and_it_goes_with_the_name() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let mut sing = |singer, score| {
        let id = library.library.add_sung(Path::new("a"), singer, HOUR);
        library.library.set_score(id, score);
        id
    };
    let first = sing(Some("Aek"), 70);
    sing(None, 99);
    sing(Some("Malee"), 80);
    sing(Some("Aek"), 90);
    check_twice(&folder, library, |library| {
        let best = [("Aek", 90), ("Malee", 80)];
        assert_eq!(library.library.night().best_scores(), best);
    });
    assert_eq!(scores(&folder), [Some(70), None, Some(80), Some(90)]);

    let mut library = open(&folder);
    library.library.forget_singer("Aek");
    // The song of a name that was deleted can end after that.
    library.library.set_score(first, 100);
    check_twice(&folder, library, |library| {
        assert_eq!(library.library.night().best_scores(), [("Malee", 80)]);
    });
    assert_eq!(scores(&folder), [None, None, Some(80), None]);

    let mut library = open(&folder);
    library.library.clear_history();
    library.library.set_score(first, 100);
    assert_eq!(library.library.night().best_scores(), []);
    drop(library);
    assert_eq!(scores(&folder), []);
}

#[test]
fn a_library_from_before_the_scores_keeps_its_history() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    sing(&mut library.library, "a", Some("Aek"), HOUR, 100);
    drop(library);
    let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    let sql = "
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
    database.execute_batch(sql).unwrap();
    drop(database);

    let library = open(&folder);
    assert_eq!(night(&library), (1, 100, Some(HOUR)));
    assert_eq!(library.library.night().best_scores(), []);
}
