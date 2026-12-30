//! Songs that the reader can only read with the help of something that comes and goes.

use std::fs;

use qaraoke_library::SongSettings;

use crate::common::{NOW, TestFolder, TestLibrary, TestReader};

/// One song that is always read and two that need help, which is there.
fn party(folder: &TestFolder, reader: &TestReader) -> TestLibrary {
    folder.write_song("1", "One");
    folder.write_other_song("2", "Two");
    folder.write_other_song("3", "Three");
    reader.use_helper(Some("a"));
    let library = TestLibrary::with_songs(folder, reader);
    assert_eq!(library.titles(""), ["One", "Three", "Two"]);
    reader.take_reads();
    library
}

/// Tells the library that something else helps now, and waits until it has looked.
fn change(library: &mut TestLibrary, reader: &TestReader, helper: Option<&str>) {
    reader.use_helper(helper);
    library.library.reader_changed();
    library.library.wait_for_looks();
    library.library.update();
}

#[test]
fn only_the_files_that_need_the_helper_are_read_again() {
    let folder = TestFolder::new();
    let reader = TestReader::default();
    let mut library = party(&folder, &reader);
    change(&mut library, &reader, Some("b"));
    assert_eq!(reader.take_reads(), ["2", "3"]);
    change(&mut library, &reader, None);
    assert_eq!(library.unavailable(), ["Three", "Two"]);
    change(&mut library, &reader, Some("b"));
    assert_eq!(library.unavailable(), [""; 0]);
    // The same helper has read them already.
    assert_eq!(reader.take_reads(), [""; 0]);
    assert_eq!(library.titles(""), ["One", "Three", "Two"]);
}

#[test]
fn what_is_kept_for_a_song_waits_for_its_helper() {
    let folder = TestFolder::new();
    let reader = TestReader::default();
    let mut library = party(&folder, &reader);
    let song = folder.songs().join("2.other");
    let settings = SongSettings {
        key: 3,
        ..SongSettings::default()
    };
    library.library.toggle_favourite(&song);
    library.library.add_sung(&song, None, NOW.seconds);
    library.library.set_song_settings(&song, settings.clone());
    library.library.edit_queue(|queue| queue.add(&song));

    change(&mut library, &reader, None);
    // Neither another scan nor another start makes them go.
    library.scan();
    library.scan();
    drop(library);
    let mut library = TestLibrary::open(&folder, &reader);
    library.scan();
    assert_eq!(library.unavailable(), ["Three", "Two"]);
    assert_eq!(library.skipped(), []);

    change(&mut library, &reader, Some("a"));
    assert_eq!(library.unavailable(), [""; 0]);
    assert!(library.library.is_favourite(&song));
    assert_eq!(library.library.song_settings(&song), settings);
    assert_eq!(library.library.queue().entries()[0].path, song);
    assert_eq!(library.library.night().songs(), 1);
}

#[test]
fn a_file_that_goes_while_nobody_reads_it_is_gone() {
    let folder = TestFolder::new();
    let reader = TestReader::default();
    let mut library = party(&folder, &reader);
    change(&mut library, &reader, None);
    fs::remove_file(folder.songs().join("2.other")).unwrap();
    library.scan();
    assert_eq!(library.titles(""), ["One", "Three"]);
}

#[test]
fn a_skipped_file_leaves_the_list_with_its_helper() {
    let folder = TestFolder::new();
    let reader = TestReader::default();
    let mut library = party(&folder, &reader);
    folder.write_other_song("4", "");
    library.scan();
    let skipped = [("4".to_owned(), "empty".to_owned())];
    assert_eq!(library.skipped(), skipped);
    reader.take_reads();
    change(&mut library, &reader, None);
    assert_eq!(library.skipped(), []);
    // It is not back after the next start either.
    drop(library);
    let mut library = TestLibrary::open(&folder, &reader);
    assert_eq!(library.skipped(), []);
    change(&mut library, &reader, Some("a"));
    assert_eq!(library.skipped(), skipped);
    // The same helper could not read it before, and that can have taken long.
    assert_eq!(reader.take_reads(), [""; 0]);
    change(&mut library, &reader, Some("b"));
    assert_eq!(reader.take_reads(), ["2", "3", "4"]);
}

#[test]
fn a_read_without_an_answer_says_nothing_about_the_file() {
    let folder = TestFolder::new();
    let reader = TestReader::default();
    let mut library = party(&folder, &reader);
    folder.write_other_song("2", "Changed");
    folder.write_other_song("4", "Four");
    reader
        .cancels
        .store(true, std::sync::atomic::Ordering::Release);
    library.scan();
    assert_eq!(library.titles(""), ["One", "Three", "Two"]);
    assert_eq!(library.unavailable(), [""; 0]);
    assert_eq!(library.skipped(), []);
    // The next scan tries again.
    reader
        .cancels
        .store(false, std::sync::atomic::Ordering::Release);
    library.scan();
    assert_eq!(library.titles(""), ["Changed", "Four", "One", "Three"]);
}

#[test]
fn songs_that_are_out_of_reach_are_told_once() {
    let folder = TestFolder::new();
    let reader = TestReader::default();
    let mut library = party(&folder, &reader);
    change(&mut library, &reader, None);
    library.take_signals();
    // A look that finds nothing new has nothing to say either.
    library.library.reader_changed();
    library.library.wait_for_looks();
    assert!(!library.take_signals());
}
