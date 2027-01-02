//! Who sings: names that are kept, offered and deleted.

use std::{fs, path::Path};

use crate::common::{TestFolder, TestLibrary, TestReader};
use qaraoke_library::Library;

const DAY: i64 = 24 * 60 * 60;

fn open(folder: &TestFolder) -> TestLibrary {
    TestLibrary::open(folder, &TestReader::default())
}

fn add(library: &mut Library, song: &str) -> u64 {
    library.edit_queue(|queue| queue.add(Path::new(song)))
}

/// The songs of the queue, each with its singer.
fn queue(library: &Library) -> Vec<(&str, Option<&str>)> {
    let entries = library.queue().entries().iter();
    entries
        .map(|entry| (entry.path.to_str().unwrap(), entry.singer.as_deref()))
        .collect()
}

/// The rows of the history as they are on the disk, after the library was closed.
fn history(folder: &TestFolder) -> Vec<(String, Option<String>, i64)> {
    let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    let sql = "SELECT path, singer, sung_at FROM history ORDER BY id";
    let mut rows = database.prepare(sql).unwrap();
    let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)));
    rows.unwrap().map(Result::unwrap).collect()
}

#[test]
fn the_last_name_stays_for_the_next_songs_also_after_a_restart() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let first = add(&mut library.library, "a");
    let second = add(&mut library.library, "b");
    library.library.name_singer(first, "พี่เอ", 100);
    add(&mut library.library, "c");
    let expected = [("a", Some("พี่เอ")), ("b", None), ("c", Some("พี่เอ"))];
    assert_eq!(queue(&library.library), expected);
    drop(library);

    let mut library = open(&folder);
    assert_eq!(queue(&library.library), expected);
    add(&mut library.library, "d");
    assert_eq!(queue(&library.library)[3], ("d", Some("พี่เอ")));
    // Without a name, the next songs have none either.
    library.library.name_singer(second, " ", 200);
    add(&mut library.library, "e");
    assert_eq!(queue(&library.library)[4], ("e", None));
    drop(library);
    assert_eq!(open(&folder).library.queue().entries().len(), 5);
    let mut library = open(&folder);
    add(&mut library.library, "f");
    assert_eq!(queue(&library.library)[5], ("f", None));
}

#[test]
fn names_of_the_last_months_are_offered_the_last_one_first() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let song = add(&mut library.library, "a");
    for (name, day) in [("Old", 0), ("Malee", 8), ("Somchai", 50), ("Mali", 9)] {
        library.library.name_singer(song, name, day * DAY);
    }
    // Two at the same moment go by their names.
    library.library.name_singer(song, "Aek", 9 * DAY);
    let now = 100 * DAY;
    let check = |library: &Library| {
        assert_eq!(
            library.singers("", now),
            ["Somchai", "Aek", "Mali", "Malee"]
        );
        assert_eq!(library.singers("mAL", now), ["Mali", "Malee"]);
        assert_eq!(library.singers("nobody", now), Vec::<&str>::new());
        // 92 days, and not a second more.
        assert_eq!(library.singers("malee", now), ["Malee"]);
        assert_eq!(library.singers("mal", now + 1), ["Mali"]);
        // An old one has to be there for somebody who wants to delete it.
        assert_eq!(library.singers("ol", now), Vec::<&str>::new());
        assert_eq!(library.singers(" old", now), ["Old"]);
    };
    check(&library.library);
    drop(library);
    check(&open(&folder).library);
}

#[test]
fn a_name_is_the_same_however_it_is_typed() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let song = add(&mut library.library, "a");
    library.library.name_singer(song, "  P'Aek \t Jr ", 100);
    assert_eq!(queue(&library.library), [("a", Some("P'Aek Jr"))]);
    library.library.name_singer(song, "p'aek jr", 200);
    assert_eq!(queue(&library.library), [("a", Some("P'Aek Jr"))]);
    assert_eq!(library.library.singers("", 200), ["P'Aek Jr"]);
}

#[test]
fn a_name_is_what_people_see_of_it() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let song = add(&mut library.library, "a");
    let hidden = "\u{200b}".repeat(100);
    library
        .library
        .name_singer(song, &format!("{hidden}A\u{202e}ek\u{2028}Jr"), 100);
    assert_eq!(queue(&library.library), [("a", Some("Aek Jr"))]);
    library.library.name_singer(song, "ae\u{2066}k jr", 200);
    assert_eq!(library.library.singers("", 200), ["Aek Jr"]);
    assert_eq!(library.library.singers("k\u{202e} j", 200), ["Aek Jr"]);
    library.library.name_singer(song, "\u{2066}\u{3164}", 300);
    assert_eq!(queue(&library.library), [("a", None)]);
    // The colour of a picture takes no place either, and belongs to it.
    library
        .library
        .name_singer(song, "Bo \u{2764}\u{fe0f}", 400);
    assert_eq!(
        queue(&library.library),
        [("a", Some("Bo \u{2764}\u{fe0f}"))]
    );
    // Without a picture there is nothing to see.
    library.library.name_singer(song, "\u{fe0f}", 500);
    assert_eq!(queue(&library.library), [("a", None)]);
}

#[test]
fn a_song_for_somebody_else_leaves_the_name_for_the_next_songs() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let first = add(&mut library.library, "a");
    library.library.name_singer(first, "Aek", 100);
    let id = library.library.add_for(Path::new("b"), " malee ");
    assert_eq!(library.library.queue().entries()[1].id, id);
    // It is one singer, however the name is spelled.
    library.library.add_for(Path::new("c"), "MALEE");
    library.library.add_for(Path::new("d"), " ");
    add(&mut library.library, "e");
    let expected = [
        ("a", Some("Aek")),
        ("b", Some("malee")),
        ("c", Some("malee")),
        ("d", None),
        ("e", Some("Aek")),
    ];
    assert_eq!(queue(&library.library), expected);
    // A name is kept when it was sung with, and not for a song that is only asked for.
    assert_eq!(library.library.singers("", 400), ["Aek"]);
    drop(library);
    let mut library = open(&folder);
    assert_eq!(queue(&library.library), expected);
    assert_eq!(library.library.singers("", 400), ["Aek"]);
    let sung = Path::new("b");
    library.library.add_sung(sung, Some("malee"), 500);
    assert_eq!(library.library.singers("", 500), ["malee", "Aek"]);
}

#[test]
fn a_name_for_a_song_that_is_gone_changes_nothing() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let song = add(&mut library.library, "a");
    library.library.edit_queue(|queue| queue.remove(song));
    library.library.name_singer(song, "Aek", 100);
    add(&mut library.library, "b");
    assert_eq!(queue(&library.library), [("b", None)]);
    assert_eq!(library.library.singers("", 100), Vec::<&str>::new());
}

#[test]
fn the_history_keeps_the_name_and_a_song_that_was_sung_renews_it() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let song = add(&mut library.library, "a");
    library.library.name_singer(song, "Aek", 0);
    let path = Path::new("a");
    library.library.add_sung(path, Some("Aek"), 90 * DAY);
    library.library.add_sung(path, None, 91 * DAY);
    let now = 150 * DAY;
    assert_eq!(library.library.singers("", now), ["Aek"]);
    drop(library);
    assert_eq!(open(&folder).library.singers("", now), ["Aek"]);
    let name = |name: Option<&str>| name.map(str::to_owned);
    let expected = [
        ("a".to_owned(), name(Some("Aek")), 90 * DAY),
        ("a".to_owned(), None, 91 * DAY),
    ];
    assert_eq!(history(&folder), expected);
}

#[test]
fn clearing_the_history_leaves_the_names() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let song = add(&mut library.library, "a");
    library.library.name_singer(song, "Aek", 100);
    library.library.clear_history();
    assert_eq!(library.library.singers("", 100), ["Aek"]);
}

/// Whether a text is anywhere in the files of the library.
fn is_on_disk(folder: &TestFolder, text: &str) -> bool {
    let files = fs::read_dir(folder.data()).unwrap();
    let files = files.map(|file| fs::read(file.unwrap().path()).unwrap());
    let text = text.as_bytes();
    let mut has_text = files.map(|file| file.windows(text.len()).any(|part| part == text));
    has_text.any(|has_text| has_text)
}

#[test]
fn a_name_that_is_deleted_is_nowhere_and_the_songs_stay() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let [first, second, third] = ["a", "b", "c"].map(|song| add(&mut library.library, song));
    library.library.name_singer(second, "Malee", 100);
    for song in [first, third] {
        library.library.name_singer(song, "Somchai", 200);
    }
    for (song, singer) in [("a", "Somchai"), ("b", "Malee")] {
        let path = Path::new(song);
        library.library.add_sung(path, Some(singer), 300);
    }
    drop(library);
    assert!(is_on_disk(&folder, "Somchai"));

    let mut library = open(&folder);
    library.library.forget_singer("Somchai");
    // The next songs do not bring it back.
    add(&mut library.library, "d");
    let expected = [("a", None), ("b", Some("Malee")), ("c", None), ("d", None)];
    assert_eq!(queue(&library.library), expected);
    assert_eq!(library.library.singers("", 300), ["Malee"]);
    drop(library);
    assert!(!is_on_disk(&folder, "Somchai"));
    let library = open(&folder);
    assert_eq!(queue(&library.library), expected);
    assert_eq!(library.library.singers("", 300), ["Malee"]);
    drop(library);
    let expected = [
        ("a".to_owned(), None, 300),
        ("b".to_owned(), Some("Malee".to_owned()), 300),
    ];
    assert_eq!(history(&folder), expected);
}

#[test]
fn deleting_another_name_leaves_the_one_for_the_next_songs() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let song = add(&mut library.library, "a");
    library.library.name_singer(song, "Malee", 100);
    library.library.name_singer(song, "Somchai", 200);
    library.library.forget_singer("Malee");
    add(&mut library.library, "b");
    let expected = [("a", Some("Somchai")), ("b", Some("Somchai"))];
    assert_eq!(queue(&library.library), expected);
}

#[test]
fn a_library_from_before_the_names_keeps_everything() {
    let folder = TestFolder::new();
    drop(open(&folder));
    // The tables that this version changed, as they were.
    let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    let sql = "
        ALTER TABLE scanned DROP COLUMN lyrics;
        DROP TABLE singers;
        DROP TABLE queue;
        DROP TABLE history;
        CREATE TABLE queue (place INTEGER PRIMARY KEY, path TEXT NOT NULL) STRICT;
        CREATE TABLE history (
            id INTEGER PRIMARY KEY,
            path TEXT NOT NULL,
            sung_at INTEGER NOT NULL
        ) STRICT;
        INSERT INTO queue (path) VALUES ('b'), ('a');
        INSERT INTO history (path, sung_at) VALUES ('a', 100);
        INSERT INTO favourites (path) VALUES ('a');
        DROP TABLE digests;
        DROP TABLE made_here;
        DROP TABLE sharing;
        DROP TABLE left_behind;
        DROP TABLE last_look;
        DROP TABLE last_unread;
        ALTER TABLE favourites DROP COLUMN song;
        ALTER TABLE song_settings DROP COLUMN is_from_before;
        ALTER TABLE song_settings DROP COLUMN song;
        PRAGMA user_version = 2;";
    database.execute_batch(sql).unwrap();
    drop(database);

    let mut library = open(&folder);
    assert_eq!(queue(&library.library), [("b", None), ("a", None)]);
    assert!(!library.library.queue().takes_turns());
    assert!(library.library.is_favourite(Path::new("a")));
    let song = Path::new("b");
    library.library.add_sung(song, Some("Aek"), 200);
    drop(library);
    let expected = [
        ("a".to_owned(), None, 100),
        ("b".to_owned(), Some("Aek".to_owned()), 200),
    ];
    assert_eq!(history(&folder), expected);
}

#[test]
fn turns_and_places_are_there_after_a_restart() {
    let folder = TestFolder::new();
    let mut library = open(&folder);
    let songs = ["a1", "a2", "a3", "b1"].map(|song| add(&mut library.library, song));
    library.library.name_singer(songs[3], "B", 100);
    library.library.edit_queue(|queue| {
        queue.move_to(songs[2], 0);
        queue.set_takes_turns(true);
    });
    let songs = |library: &Library| -> Vec<String> {
        let queue = queue(library).into_iter();
        queue.map(|(song, _)| song.to_owned()).collect()
    };
    assert_eq!(songs(&library.library), ["a3", "b1", "a1", "a2"]);
    drop(library);

    let mut library = open(&folder);
    assert!(library.library.queue().takes_turns());
    // The one that was moved stays, and the new one of B goes between the others.
    add(&mut library.library, "b2");
    assert_eq!(songs(&library.library), ["a3", "b1", "a1", "b2", "a2"]);
    let toggle = |library: &mut Library, is_on| {
        library.edit_queue(|queue| queue.set_takes_turns(is_on));
    };
    toggle(&mut library.library, false);
    add(&mut library.library, "b3");
    drop(library);
    let library = open(&folder);
    assert!(!library.library.queue().takes_turns());
    let expected = ["a3", "b1", "a1", "b2", "a2", "b3"];
    assert_eq!(songs(&library.library), expected);
}
