//! Favourites and what was sung: kept through a restart, an update and a folder that is away.

use std::{fs, path::Path};

use crate::common::{TestFolder, TestLibrary, TestReader};
use qaraoke_library::{Library, SongList};

impl TestLibrary {
    fn listed(&self, list: SongList) -> Vec<String> {
        let songs = self.library.search_in(list, "");
        songs.iter().map(|song| song.title.clone()).collect()
    }
}

/// Likes B and C, and sings A twice and then C.
fn have_a_party(folder: &TestFolder, library: &mut Library) {
    let song = |name: &str| folder.songs().join(name).with_extension("song");
    for name in ["c", "b"] {
        assert!(library.toggle_favourite(&song(name)));
    }
    for (name, at) in [("a", 100), ("a", 200), ("c", 300)] {
        library.add_sung(&song(name), None, at);
    }
}

fn check_party(library: &TestLibrary) {
    assert_eq!(library.listed(SongList::Favourites), ["B", "C"]);
    assert_eq!(library.listed(SongList::Lately), ["C", "A"]);
    assert_eq!(library.listed(SongList::Most), ["A", "C"]);
}

fn three_songs() -> TestFolder {
    let folder = TestFolder::new();
    for name in ["a", "b", "c"] {
        folder.write_song(name, &name.to_uppercase());
    }
    folder
}

#[test]
fn favourites_and_history_are_there_after_a_restart() {
    let folder = three_songs();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    have_a_party(&folder, &mut library.library);
    check_party(&library);
    drop(library);

    let mut library = TestLibrary::open(&folder, &TestReader::default());
    check_party(&library);
    // What is sung now comes after what was sung before the restart, also when the clock was put back.
    let song = |name: &str| folder.songs().join(name).with_extension("song");
    library.library.add_sung(&song("a"), None, 50);
    assert_eq!(library.listed(SongList::Lately), ["A", "C"]);
    assert!(library.library.is_favourite(&song("b")));
    assert!(!library.library.toggle_favourite(&song("b")));
    assert!(!library.library.is_favourite(&song("b")));
    drop(library);

    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(library.listed(SongList::Lately), ["A", "C"]);
    assert_eq!(library.listed(SongList::Favourites), ["C"]);
}

#[test]
fn the_history_keeps_each_time_a_song_was_sung() {
    let folder = three_songs();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    have_a_party(&folder, &mut library.library);
    drop(library);
    let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    let sql = "SELECT path, sung_at FROM history ORDER BY id";
    let mut rows = database.prepare(sql).unwrap();
    let rows = rows.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)));
    let rows: Vec<(String, i64)> = rows.unwrap().map(Result::unwrap).collect();
    let name = |path: &str| Path::new(path).file_stem().unwrap().to_owned();
    let rows: Vec<_> = rows.iter().map(|(path, at)| (name(path), *at)).collect();
    let expected = [("a", 100), ("a", 200), ("c", 300)].map(|(name, at)| (name.into(), at));
    assert_eq!(rows, expected);
}

#[test]
fn clearing_the_history_leaves_the_favourites() {
    let folder = three_songs();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    assert!(!library.library.has_history() && !library.library.has_favourites());
    have_a_party(&folder, &mut library.library);
    assert!(library.library.has_history());
    library.library.clear_history();
    let check = |library: &TestLibrary| {
        assert!(!library.library.has_history());
        assert_eq!(library.listed(SongList::Lately), Vec::<String>::new());
        assert_eq!(library.listed(SongList::Most), Vec::<String>::new());
        assert_eq!(library.listed(SongList::Favourites), ["B", "C"]);
    };
    check(&library);
    drop(library);
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    check(&library);
    let song = folder.songs().join("b.song");
    library.library.add_sung(&song, None, 400);
    assert_eq!(library.listed(SongList::Most), ["B"]);
}

#[test]
fn a_song_that_is_away_keeps_its_places() {
    let folder = three_songs();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    have_a_party(&folder, &mut library.library);

    // A drive that is not connected.
    let away = folder.path().join("away");
    fs::rename(folder.songs(), &away).unwrap();
    library.scan();
    assert_eq!(library.unavailable(), ["A", "B", "C"]);
    check_party(&library);
    fs::rename(&away, folder.songs()).unwrap();
    library.scan();
    assert_eq!(library.unavailable(), Vec::<String>::new());
    check_party(&library);

    // A folder that is not in the library any more.
    library.library.remove_folder(&folder.songs());
    library.wait_until(|library| library.folders().is_empty());
    for list in [SongList::Favourites, SongList::Lately, SongList::Most] {
        assert_eq!(library.listed(list), Vec::<String>::new());
    }
    assert!(library.library.has_history() && library.library.has_favourites());
    drop(library);
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    library.library.add_folder(&folder.songs());
    library.wait_for_scan();
    check_party(&library);
}

#[test]
fn a_library_from_before_the_favourites_keeps_everything() {
    let folder = three_songs();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    library.library.set_setting("volume", "80");
    let queued = folder.songs().join("b.song");
    library.library.edit_queue(|queue| _ = queue.add(&queued));
    drop(library);
    // This is all that the versions after the first one added.
    let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    let sql = "
        DROP TABLE singers;
        ALTER TABLE queue DROP COLUMN singer;
        ALTER TABLE queue DROP COLUMN is_placed;
        DROP TABLE favourites;
        DROP TABLE history;
        PRAGMA user_version = 1;";
    database.execute_batch(sql).unwrap();
    drop(database);

    let mut library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(library.titles(""), ["A", "B", "C"]);
    assert_eq!(library.library.folders(), [folder.songs()]);
    assert_eq!(library.library.setting("volume"), Some("80"));
    assert_eq!(library.library.queue().entries()[0].path, queued);
    have_a_party(&folder, &mut library.library);
    drop(library);
    check_party(&TestLibrary::open(&folder, &TestReader::default()));
}
