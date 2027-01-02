//! One file for another computer: what is in it, and how it comes together with what is there.

use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use qaraoke_library::{
    Backup, BackupContents, BackupError, Library, News, Now, OpenError, ReadError, SongDetails,
    SongList, SongReader, SongSettings,
};
use qaraoke_song::SongFiles;

use crate::common::{NOW, TestFolder, TestLibrary, TestReader};

fn goes_along(name: &str) -> bool {
    matches!(name, "theme" | "language")
}

fn back_up(library: &TestLibrary) -> Backup {
    library.library.back_up().wait(goes_along).unwrap()
}

/// Through a file, as on the way to another computer.
fn carry(backup: &Backup, folder: &TestFolder) -> Backup {
    let file = folder.path().join("backup.json");
    fs::write(&file, backup.to_bytes(vec!["about".to_owned()]).unwrap()).unwrap();
    Backup::open(&file, goes_along).unwrap()
}

fn made_songs(folder: &TestFolder) -> PathBuf {
    folder.data().join("Songs")
}

/// Brings it back while the library is closed.
fn bring_back(backup: Backup, folder: &TestFolder) {
    backup
        .bring_back(&folder.data(), &made_songs(folder), goes_along)
        .unwrap();
}

/// The path as a scan gives it, which on Windows has no `/` in it.
fn song(folder: &TestFolder, name: &str) -> PathBuf {
    let path = folder.songs().join(name).with_extension("song");
    path.components().collect()
}

fn key(key: i8) -> SongSettings {
    SongSettings {
        key,
        ..SongSettings::default()
    }
}

fn listed(library: &TestLibrary, list: SongList) -> Vec<String> {
    let songs = library.library.search_in(list, "", NOW);
    songs.iter().map(|song| song.title.clone()).collect()
}

fn names(library: &TestLibrary) -> Vec<&str> {
    library.library.singers("", NOW.seconds)
}

/// The first computer: likes B, sang A twice and C once, and A is lower.
fn first() -> (TestFolder, TestLibrary) {
    let folder = TestFolder::new();
    for name in ["a", "b", "c", "d"] {
        folder.write_song(name, &name.to_uppercase());
    }
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    let it = &mut library.library;
    it.toggle_favourite(&song(&folder, "b"));
    let id = it.add_sung(&song(&folder, "a"), Some("Aek"), 100);
    it.set_heard(id, 60);
    it.add_sung(&song(&folder, "c"), Some("Malee"), 200);
    it.add_sung(&song(&folder, "a"), None, 300);
    it.set_song_settings(&song(&folder, "a"), key(-3));
    it.set_setting("theme", "sea");
    it.set_setting("speaker", "the one at home");
    (folder, library)
}

/// The songs of the first one, under other names in another folder.
fn second() -> TestFolder {
    let folder = TestFolder::new();
    for name in ["a", "b", "c", "d"] {
        folder.write_song(&format!("other/{name}{name}"), &name.to_uppercase());
    }
    folder
}

fn check_first(library: &TestLibrary, folder: &TestFolder) {
    assert_eq!(listed(library, SongList::Favourites), ["B"]);
    assert_eq!(listed(library, SongList::Lately), ["A", "C"]);
    assert_eq!(listed(library, SongList::Most), ["A", "C"]);
    assert_eq!(names(library), ["Malee", "Aek"]);
    let a = song(folder, "other/aa");
    assert_eq!(library.library.song_settings(&a), key(-3));
    assert_eq!(library.library.setting("theme"), Some("sea"));
    assert_eq!(library.library.setting("speaker"), None);
    let night = library.library.night();
    assert_eq!((night.songs(), night.seconds()), (3, 60));
    assert_eq!(night.top_song(), Some((a.as_path(), 2)));
}

#[test]
fn songs_are_found_by_what_is_in_them_when_they_are_there_already() {
    let (from, library) = first();
    let backup = carry(&back_up(&library), &from);
    let folder = second();
    drop(TestLibrary::with_songs(&folder, &TestReader::default()));
    for _ in 0..2 {
        bring_back(backup.clone(), &folder);
        check_first(&TestLibrary::open(&folder, &TestReader::default()), &folder);
    }
}

#[test]
fn songs_that_come_later_find_what_was_kept_for_them() {
    let (from, library) = first();
    let folder = second();
    bring_back(carry(&back_up(&library), &from), &folder);
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert!(library.library.has_favourites() && library.library.has_history());
    assert_eq!(listed(&library, SongList::Lately), Vec::<String>::new());
    // They wait in a backup of this computer too.
    let waiting = carry(&back_up(&library), &from);
    drop(library);

    let library = TestLibrary::with_songs(&folder, &TestReader::default());
    check_first(&library, &folder);
    drop(library);
    check_first(&TestLibrary::open(&folder, &TestReader::default()), &folder);

    let third = second();
    bring_back(waiting, &third);
    check_first(
        &TestLibrary::with_songs(&third, &TestReader::default()),
        &third,
    );
}

#[test]
fn what_is_here_stays_and_the_rest_is_added() {
    let (from, library) = first();
    let backup = carry(&back_up(&library), &from);
    let folder = second();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    let it = &mut library.library;
    let [a, d] = ["other/aa", "other/dd"].map(|name| song(&folder, name));
    it.toggle_favourite(&d);
    it.add_sung(&d, Some("aek"), 250);
    // The clock was put back here.
    it.add_sung(&d, None, 150);
    it.set_song_settings(&a, key(5));
    it.set_setting("theme", "night");
    drop(library);

    for _ in 0..2 {
        bring_back(backup.clone(), &folder);
        let library = TestLibrary::open(&folder, &TestReader::default());
        assert_eq!(listed(&library, SongList::Favourites), ["B", "D"]);
        assert_eq!(listed(&library, SongList::Lately), ["A", "D", "C"]);
        assert_eq!(library.library.night().songs(), 5);
        // A name is one name, however it is written, and has two songs now.
        assert_eq!(names(&library), ["aek", "Malee"]);
        assert_eq!(library.library.night().top_singer(), Some(("aek", 2)));
        assert_eq!(library.library.song_settings(&a), key(5));
        assert_eq!(library.library.setting("theme"), Some("night"));
    }
}

#[test]
fn the_same_song_in_the_same_second_is_one_entry_with_all_that_is_known() {
    let folder = second();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    let a = song(&folder, "other/aa");
    let id = library.library.add_sung(&a, Some("Aek"), 100);
    // The file is made in the middle of the song.
    let early = back_up(&library);
    library.library.set_heard(id, 90);
    let late = back_up(&library);
    library.library.forget_singer("Aek");
    drop(library);
    for (backup, singer) in [(early, Some(("Aek", 1))), (late, Some(("Aek", 1)))] {
        bring_back(backup, &folder);
        let library = TestLibrary::open(&folder, &TestReader::default());
        let night = library.library.night();
        assert_eq!((night.songs(), night.seconds()), (1, 90));
        assert_eq!(night.top_singer(), singer);
    }
}

#[test]
fn a_folder_with_another_name_gets_what_was_kept_under_the_old_one() {
    let (folder, library) = first();
    let backup = back_up(&library);
    drop(library);
    fs::rename(folder.songs(), folder.path().join("away")).unwrap();
    fs::create_dir_all(folder.songs()).unwrap();
    fs::rename(folder.path().join("away"), folder.songs().join("new")).unwrap();
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    library.scan();
    assert_eq!(listed(&library, SongList::Lately), Vec::<String>::new());
    drop(library);

    bring_back(backup, &folder);
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(listed(&library, SongList::Favourites), ["B"]);
    assert_eq!(listed(&library, SongList::Lately), ["A", "C"]);
    assert_eq!(library.library.night().songs(), 3);
    let a = song(&folder, "new/a");
    assert_eq!(library.library.song_settings(&a), key(-3));
}

#[test]
fn of_two_copies_the_one_that_has_something_keeps_it() {
    let folder = TestFolder::new();
    let [one, other] = ["1", "2"].map(|name| folder.write_song(name, "Same"));
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    library.library.toggle_favourite(&other);
    library.library.set_song_settings(&other, key(2));
    library.library.add_sung(&other, None, 100);
    let backup = back_up(&library);
    drop(library);
    bring_back(backup, &folder);

    let library = TestLibrary::open(&folder, &TestReader::default());
    let it = &library.library;
    assert_eq!(
        [&one, &other].map(|path| it.is_favourite(path)),
        [false, true]
    );
    assert_eq!(it.song_settings(&one), SongSettings::default());
    assert_eq!(it.song_settings(&other), key(2));
    assert_eq!(it.night().songs(), 1);
}

#[test]
fn a_song_is_read_again_with_the_encoding_that_came_along() {
    let from = TestFolder::new();
    let path = from.write_song("1", "One");
    let mut library = TestLibrary::with_songs(&from, &TestReader::default());
    let thai = SongSettings {
        encoding: Some("thai".to_owned()),
        ..key(1)
    };
    library.library.set_song_settings(&path, thai);
    let backup = back_up(&library);

    let folder = TestFolder::new();
    folder.write_song("2", "One");
    bring_back(backup, &folder);
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    library.wait_until(|library| library.search("")[0].title == "One (thai)");
}

#[test]
fn a_song_that_was_sung_before_it_was_known_has_each_entry_once() {
    let (from, library) = first();
    let backup = back_up(&library);
    let folder = second();
    // As after an update, before the first scan.
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    let a = song(&folder, "other/aa");
    library.library.add_sung(&a, None, 100);
    library.library.add_sung(&a, None, 400);
    drop((library, from));
    bring_back(backup, &folder);

    let library = TestLibrary::with_songs(&folder, &TestReader::default());
    let check = |library: &TestLibrary| {
        assert_eq!(library.library.night().songs(), 4);
        assert_eq!(library.library.night().top_song(), Some((a.as_path(), 3)));
        assert_eq!(listed(library, SongList::Lately), ["A", "C"]);
    };
    check(&library);
    let contents = back_up(&library).contents();
    assert_eq!((contents.sung, contents.unknown), (4, 0));
    drop(library);
    check(&TestLibrary::open(&folder, &TestReader::default()));
}

#[test]
fn the_file_has_no_song_from_elsewhere_and_says_what_is_in_it() {
    let (folder, mut library) = first();
    // Not in a folder of the library, so nobody ever looked into it.
    library.library.toggle_favourite(Path::new("/gone.song"));
    let backup = back_up(&library);
    let contents = BackupContents {
        favourites: 2,
        sung: 3,
        names: 2,
        unknown: 1,
        ..BackupContents::default()
    };
    assert_eq!(backup.contents(), contents);
    assert_eq!(carry(&backup, &folder).contents(), contents);

    let bytes = backup.to_bytes(vec!["It has names of people".to_owned()]);
    let text = String::from_utf8(bytes.unwrap()).unwrap();
    let start: String = text.lines().take(3).collect();
    assert!(start.contains("It has names of people"), "{start}");
    assert!(text.contains("Malee") && text.contains("sea"));
    // Neither words, nor folders, nor what belongs to this computer.
    for none in [
        "la la la",
        "the one at home",
        folder.path().to_str().unwrap(),
    ] {
        assert!(!text.contains(none), "{none}");
    }
}

#[test]
fn a_song_that_goes_leaves_nothing_unless_something_is_kept() {
    let (folder, library) = first();
    library.library.remove_folder(&folder.songs());
    library.library.flush();
    drop(library);
    let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    let sql = "SELECT path FROM digests ORDER BY path";
    let mut paths = database.prepare(sql).unwrap();
    let paths = paths.query_map([], |row| row.get::<_, String>(0)).unwrap();
    let paths: Vec<_> = paths.map(|path| PathBuf::from(path.unwrap())).collect();
    assert_eq!(paths, ["a", "b", "c"].map(|name| song(&folder, name)));
}

/// A file with this in the place of the only entry of the history.
fn file_with(folder: &TestFolder, from: &str, to: &str) -> PathBuf {
    let text = format!(
        r#"{{"format": 1, "settings": {{"speaker": "x", "theme": "sea"}},
        "names": {{"{}": 9223372036854775807}},
        "songs": [{{"song": "/a.song", "favourite": true, "settings": null, "made_here": null}}],
        "history": [{{"song": 0, "at": -9223372036854775808, "singer": "  ", "seconds": 5}}]}}"#,
        "é".repeat(300)
    );
    assert!(text.contains(from));
    let file = folder.path().join("made up.json");
    fs::write(&file, text.replace(from, to)).unwrap();
    file
}

#[test]
fn strange_values_do_no_harm() {
    let folder = TestFolder::new();
    let file = file_with(&folder, "sea", "sea");
    bring_back(Backup::open(&file, goes_along).unwrap(), &folder);
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(library.library.setting("speaker"), None);
    assert_eq!(library.library.setting("theme"), Some("sea"));
    assert_eq!(names(&library), ["é".repeat(100)]);
    let last = Now {
        seconds: i64::MAX,
        day: 0,
    };
    assert_eq!(
        library.library.singers("é", last.seconds),
        Vec::<&str>::new()
    );
    assert_eq!(library.library.night().began(), Some(0));
    assert_eq!(library.library.night().top_singer(), None);
}

#[test]
fn a_name_from_a_backup_is_tidied_like_one_that_is_typed() {
    let folder = TestFolder::new();
    let hidden = r"\u200b".repeat(100);
    let text = format!(
        r#"{{"format": 1, "settings": {{}}, "names": {{"{hidden}Ann\nLee": 7, "\u202eann lee": 9}},
        "songs": [{{"song": "/a.song", "favourite": false, "settings": null, "made_here": null}}],
        "history": [{{"song": 0, "at": 5, "singer": "Ann\u2028L\u2066ee", "seconds": 5}}]}}"#
    );
    bring_back(open_text(&folder, &text).unwrap(), &folder);
    let library = TestLibrary::open(&folder, &TestReader::default());
    let name = library.library.singers("", 9)[0].to_lowercase();
    assert_eq!((name.as_str(), names(&library).len()), ("ann lee", 1));
    let top = library.library.night().top_singer();
    assert_eq!(top.map(|(name, _)| name.to_lowercase()), Some(name));
}

#[test]
fn a_broken_or_newer_file_says_so() {
    let (folder, library) = first();
    let open = |bytes: &[u8]| {
        let file = folder.path().join("file");
        fs::write(&file, bytes).unwrap();
        Backup::open(&file, goes_along).unwrap_err()
    };
    let bytes = back_up(&library).to_bytes(Vec::new()).unwrap();
    for length in 0..bytes.len() {
        assert!(matches!(open(&bytes[..length]), BackupError::Broken));
    }
    assert!(matches!(open(b"\xFF\0"), BackupError::Broken));
    let error = open(br#"{"format": 2, "songs": "in another shape"}"#);
    assert!(matches!(error, BackupError::Newer));
    let wrong = [
        (r#""song": 0"#, r#""song": 1"#),
        (r#""seconds": 5"#, r#""seconds": -5"#),
        (r#""format": 1"#, r#""format": -1"#),
        (
            r#""made_here": null"#,
            r#""made_here": {"name": "x", "base64": "?"}"#,
        ),
        // Not what the song says it is.
        (
            r#""made_here": null"#,
            r#""made_here": {"name": "x", "base64": "AAAA"}"#,
        ),
    ];
    for (from, to) in wrong {
        let error = Backup::open(&file_with(&folder, from, to), goes_along);
        let error = error.unwrap_err();
        assert!(matches!(error, BackupError::Broken), "{to}");
    }

    for none in [folder.path().join("none"), folder.songs()] {
        let error = Backup::open(&none, goes_along).unwrap_err();
        assert!(matches!(error, BackupError::Io(_)));
    }
    let huge = folder.path().join("huge");
    fs::File::create(&huge)
        .unwrap()
        .set_len(100_000_001)
        .unwrap();
    let error = Backup::open(&huge, goes_along).unwrap_err();
    assert!(matches!(error, BackupError::TooLarge));
}

/// Writes this to a file and opens it.
fn open_text(folder: &TestFolder, text: &str) -> Result<Backup, BackupError> {
    let file = folder.path().join("text.json");
    fs::write(&file, text).unwrap();
    Backup::open(&file, goes_along)
}

#[test]
fn a_small_file_cannot_ask_for_all_memory() {
    let folder = TestFolder::new();
    let sung_often = |path: &str, times: usize| {
        let sung = vec![r#"{"song":0,"at":0,"singer":null,"seconds":0}"#; times].join(",");
        let text = format!(
            r#"{{"format": 1, "settings": {{}}, "names": {{}}, "history": [{sung}],
            "songs": [{{"song": "{path}", "favourite": true, "settings": null, "made_here": null}}]}}"#
        );
        assert!(text.len() < 2_000_000);
        open_text(&folder, &text)
    };
    let longest = "a".repeat(4096);
    assert_eq!(sung_often(&longest, 1).unwrap().contents().sung, 1);
    // Each entry has the path of its song, so all of them together have a limit too.
    let path = "a".repeat(4000);
    assert_eq!(sung_often(&path, 2000).unwrap().contents().sung, 2000);
    let too_many = sung_often(&path, 2001);
    assert!(matches!(too_many, Err(BackupError::TooLarge)));
    let too_long = sung_often(&format!("{longest}a"), 1);
    assert!(matches!(too_long, Err(BackupError::Broken)));
}

#[test]
fn a_setting_or_an_encoding_has_a_sensible_length() {
    let folder = TestFolder::new();
    let with = |theme: usize, encoding: usize, speaker: usize| {
        let [theme, encoding, speaker] = [theme, encoding, speaker].map(|long| "a".repeat(long));
        let text = format!(
            r#"{{"format": 1, "settings": {{"theme": "{theme}", "speaker": "{speaker}"}}, "names": {{}},
            "songs": [{{"song": "/a.song", "favourite": false, "made_here": null, "settings": {{"key": 0,
            "speed": 100, "has_guide_melody": true, "guide_channel": null, "lyric_offset_ms": 0,
            "encoding": "{encoding}"}}}}], "history": []}}"#
        );
        open_text(&folder, &text)
    };
    // A setting that stays outside may be as long as it likes.
    assert!(with(4096, 4096, 5000).is_ok());
    for (theme, encoding) in [(4097, 1), (1, 4097)] {
        let is_broken = matches!(with(theme, encoding, 1), Err(BackupError::Broken));
        assert!(is_broken, "{theme} {encoding}");
    }
}

#[test]
fn many_names_take_no_time_that_anybody_notices() {
    const MANY: usize = 100_000;
    let folder = TestFolder::new();
    let (mut names, mut sung) = (String::new(), String::new());
    for number in 0..MANY {
        let comma = if number == 0 { "" } else { "," };
        write!(names, r#"{comma}"Name {number}":{number}"#).unwrap();
        write!(
            sung,
            r#"{comma}{{"song":0,"at":{number},"singer":"name {number}","seconds":1}}"#
        )
        .unwrap();
    }
    let text = format!(
        r#"{{"format": 1, "settings": {{}}, "names": {{{names}}}, "history": [{sung}],
        "songs": [{{"song": "/a.song", "favourite": false, "settings": null, "made_here": null}}]}}"#
    );
    let begin = Instant::now();
    let backup = open_text(&folder, &text).unwrap();
    bring_back(backup, &folder);
    // Looking through all names for each of them would take many minutes, also on a fast computer.
    assert!(begin.elapsed() < Duration::from_secs(60));
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(names_of(&library, "name 99999"), ["Name 99999"]);
    assert_eq!(library.library.night().top_singer(), Some(("Name 0", 1)));
}

fn names_of<'a>(library: &'a TestLibrary, text: &str) -> Vec<&'a str> {
    library.library.singers(text, NOW.seconds)
}

#[test]
fn a_library_in_use_or_of_a_newer_version_stays_as_it_is() {
    let (folder, library) = first();
    let backup = back_up(&library);
    let error = backup
        .clone()
        .bring_back(&folder.data(), &made_songs(&folder), goes_along);
    let error = error.unwrap_err();
    assert!(matches!(error, BackupError::Library(OpenError::InUse)));
    let on_its_way = library.library.back_up();
    drop(library);
    assert_eq!(on_its_way.wait(goes_along).unwrap(), backup);
}

/// Reads `.kar` files, as the app does.
struct KarReader;

impl SongReader for KarReader {
    fn files(&self, path: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
        SongFiles::find(path).ok()?;
        Some(Ok(vec![path.to_owned()]))
    }

    fn read(
        &self,
        path: &Path,
        _: Option<&str>,
        _: Option<&str>,
    ) -> Result<SongDetails, ReadError> {
        let song = SongFiles::find(path).and_then(|files| files.read(None));
        let song = song.map_err(|error| ReadError::Broken(error.to_string()))?;
        Ok(SongDetails {
            title: song.title,
            artist: None,
            code: None,
            lyrics: String::new(),
        })
    }
}

/// One note with its word.
fn kar(title: &str) -> Vec<u8> {
    let mut track = Vec::new();
    for (pause, text) in [(0, format!("@T{title}").as_str()), (0x60, "\\la")] {
        track.extend([pause, 0xFF, 1, text.len() as u8]);
        track.extend(text.as_bytes());
    }
    track.extend([0, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0, 0xFF, 0x2F, 0]);
    let mut file = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
    file.extend((track.len() as u32).to_be_bytes());
    file.extend(track);
    file
}

fn open_with_kar(folder: &TestFolder) -> Library {
    Library::open(&folder.data(), KarReader, || {}, |_| {}).unwrap()
}

/// A library with a song that was made in it, one from elsewhere, and one that was made and is gone.
fn with_made_song(name: &str) -> (TestFolder, Backup) {
    let folder = TestFolder::new();
    let made = folder.songs().join(name).with_extension("kar");
    fs::write(&made, kar("Mine")).unwrap();
    fs::write(folder.songs().join("theirs.kar"), kar("Theirs")).unwrap();
    let mut library = open_with_kar(&folder);
    library.add_folder(&folder.songs());
    library.wait_for_looks();
    library.mark_made_here(&made);
    library.mark_made_here(&folder.songs().join("gone.kar"));
    library.toggle_favourite(&made);
    let backup = library.back_up().wait(goes_along).unwrap();
    (folder, backup)
}

fn files_in(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

fn titles(library: &mut Library, list: SongList) -> Vec<String> {
    library.wait_for_looks();
    library.update();
    let songs = library.search_in(list, "", NOW).into_iter();
    songs.map(|song| song.title.clone()).collect()
}

#[test]
fn a_song_that_was_made_here_goes_along_with_its_file() {
    let (from, backup) = with_made_song("mine");
    let contents = BackupContents {
        favourites: 1,
        made: 1,
        unread: 1,
        ..BackupContents::default()
    };
    assert_eq!(backup.contents(), contents);
    let backup = carry(&backup, &from);

    let folder = TestFolder::new();
    let songs = made_songs(&folder);
    fs::create_dir_all(&songs).unwrap();
    fs::write(songs.join("mine.kar"), "another one").unwrap();
    // Twice before the first scan, and once after it.
    bring_back(backup.clone(), &folder);
    bring_back(backup.clone(), &folder);
    assert_eq!(fs::read(songs.join("mine.kar")).unwrap(), b"another one");
    assert_eq!(fs::read(songs.join("mine 2.kar")).unwrap(), kar("Mine"));
    let mut library = open_with_kar(&folder);
    assert_eq!(library.folders(), std::slice::from_ref(&songs));
    library.scan();
    assert_eq!(titles(&mut library, SongList::Favourites), ["Mine"]);
    // It was made by the same person, so it is in the next backup too.
    let again = library.back_up().wait(goes_along).unwrap().contents();
    assert_eq!((again.made, again.unread), (1, 0));
    library.remove_folder(&songs);
    library.add_folder(&folder.songs());
    fs::copy(songs.join("mine 2.kar"), folder.songs().join("here.kar")).unwrap();
    library.scan();
    library.wait_for_looks();
    drop(library);
    bring_back(backup, &folder);
    assert_eq!(files_in(&songs), ["mine 2.kar", "mine.kar"]);
    assert_eq!(open_with_kar(&folder).folders(), [folder.songs()]);
}

#[test]
fn a_song_that_cannot_be_written_or_read_changes_nothing() {
    let (from, backup) = with_made_song("mine");
    let folder = TestFolder::new();
    drop(open_with_kar(&folder));
    let songs = made_songs(&folder);
    fs::write(&songs, "a file").unwrap();
    let error = backup
        .clone()
        .bring_back(&folder.data(), &songs, goes_along);
    assert!(matches!(error, Err(BackupError::Io(_))));
    fs::remove_file(&songs).unwrap();
    assert!(!open_with_kar(&folder).has_favourites());

    // It opened once, and does not now. Then the rest is still good.
    let mine = from.songs().join("mine.kar");
    fs::write(&mine, "no song").unwrap();
    let library = open_with_kar(&from);
    let without = library.back_up().wait(goes_along).unwrap().contents();
    assert_eq!((without.made, without.unread), (0, 2));

    // The bytes are the ones it says, but they are no song.
    let sum = "4f8b42c22dd3729b519ba6f68d2da7cc5b2d606d05daed5ad5128cc03e6c6358";
    let text = format!(
        r#"{{"format": 1, "settings": {{}}, "names": {{}}, "history": [], "songs": [{{"song": "digest:{sum}",
        "favourite": true, "settings": null, "made_here": {{"name": "x", "base64": "YWJj"}}}}]}}"#
    );
    let broken = open_text(&folder, &text).unwrap();
    let error = broken.bring_back(&folder.data(), &songs, goes_along);
    assert!(matches!(error, Err(BackupError::Broken)));
    assert_eq!(files_in(&songs), Vec::<String>::new());
    assert!(!open_with_kar(&folder).has_favourites());
}

#[test]
fn a_database_that_fails_in_the_middle_is_as_before() {
    let (_from, backup) = with_made_song("mine");
    let folder = TestFolder::new();
    let mut library = open_with_kar(&folder);
    let theirs = Path::new("/theirs.kar");
    library.toggle_favourite(theirs);
    library.add_sung(theirs, Some("Aek"), 100);
    drop(library);
    let database = || rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
    // The song that was made is the last thing before the history.
    let refuse =
        "CREATE TRIGGER full BEFORE INSERT ON history BEGIN SELECT RAISE(FAIL, 'full'); END";
    database().execute_batch(refuse).unwrap();
    let error = backup.bring_back(&folder.data(), &made_songs(&folder), goes_along);
    let error = error.unwrap_err();
    assert!(
        matches!(error, BackupError::Library(OpenError::Database(_))),
        "{error:?}"
    );
    database().execute_batch("DROP TRIGGER full").unwrap();

    assert_eq!(files_in(&made_songs(&folder)), Vec::<String>::new());
    let library = open_with_kar(&folder);
    assert!(library.is_favourite(theirs) && library.folders().is_empty());
    assert_eq!(library.night().top_singer(), Some(("Aek", 1)));
    let contents = library.back_up().wait(goes_along).unwrap().contents();
    assert_eq!((contents.favourites, contents.sung), (1, 1));
}

#[cfg(unix)]
#[test]
fn a_folder_that_takes_no_file_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;

    let (_from, backup) = with_made_song("mine");
    let folder = TestFolder::new();
    let songs = made_songs(&folder);
    fs::create_dir_all(&songs).unwrap();
    fs::set_permissions(&songs, fs::Permissions::from_mode(0o555)).unwrap();
    let error = backup.bring_back(&folder.data(), &songs, goes_along);
    fs::set_permissions(&songs, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(error, Err(BackupError::Io(_))));
    assert!(!open_with_kar(&folder).has_favourites());
}

#[test]
fn a_file_that_says_something_twice_counts_it_once() {
    let folder = TestFolder::new();
    let file = folder.path().join("twice.json");
    let text = r#"{"format": 1, "settings": {}, "names": {" ": 700, "malee": 500, "Malee": 600},
        "songs": [{"song": "/a.song", "favourite": false, "settings": null, "made_here": null}],
        "history": [{"song": 0, "at": 200, "singer": "MALEE", "seconds": 5},
            {"song": 0, "at": 100, "singer": null, "seconds": 6},
            {"song": 0, "at": 200, "singer": "malee", "seconds": 7}]}"#;
    fs::write(&file, text).unwrap();
    bring_back(Backup::open(&file, goes_along).unwrap(), &folder);
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(names(&library), ["Malee"]);
    let night = library.library.night();
    assert_eq!((night.songs(), night.seconds()), (2, 11));
    assert_eq!(night.top_singer(), Some(("Malee", 1)));
    // In the order of the file, because the clock may have been put back there.
    assert_eq!(night.began(), Some(200));
}

#[test]
fn of_two_songs_in_one_second_the_one_from_here_was_first() {
    let (_from, first) = first();
    let backup = back_up(&first);
    let folder = second();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    library
        .library
        .add_sung(&song(&folder, "other/dd"), None, 300);
    drop(library);
    bring_back(backup, &folder);
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(listed(&library, SongList::Lately), ["A", "D", "C"]);
}

#[test]
fn a_queue_goes_on_with_its_ids_after_the_library_was_closed() {
    let folder = TestFolder::new();
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    let queue = library.library.edit_queue(|queue| {
        for name in ["/a.song", "/b.song"] {
            queue.add(Path::new(name));
        }
        queue.remove(queue.entries()[0].id);
        queue.clone()
    });
    drop(library);
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    let of = |library: &TestLibrary| {
        let entry = &library.library.queue().entries()[0];
        (entry.id, entry.path.clone())
    };
    let known = (queue.entries()[0].id, queue.entries()[0].path.clone());
    // It is the same song, but by itself it has another id now.
    assert!(of(&library).0 != known.0 && of(&library).1 == known.1);
    library.library.go_on_with_queue(queue);
    assert_eq!(of(&library), known);
}

#[test]
fn what_waits_for_a_song_comes_to_it_also_when_that_was_refused_once() {
    let (_from, first) = first();
    let backup = back_up(&first);
    let folder = second();
    bring_back(backup, &folder);
    let run = |sql: &str| {
        let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
        database.execute_batch(sql).unwrap();
    };
    run("CREATE TRIGGER full BEFORE UPDATE ON favourites BEGIN SELECT RAISE(FAIL, 'full'); END");
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    library.library.add_folder(&folder.songs());
    assert!(matches!(library.wait_for_news(), News::NotSaved(_)));
    library.wait_for_scan();
    drop(library);

    run("DROP TRIGGER full");
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    library.scan();
    check_first(&library, &folder);
    drop(library);
    check_first(&TestLibrary::open(&folder, &TestReader::default()), &folder);
}

#[test]
fn a_damaged_library_is_left_for_the_one_who_tells_about_it() {
    let (_from, first) = first();
    let backup = back_up(&first);
    let folder = second();
    drop(TestLibrary::with_songs(&folder, &TestReader::default()));
    fs::write(folder.data().join("library.db"), "no database").unwrap();
    let error = backup.bring_back(&folder.data(), &made_songs(&folder), goes_along);
    let is_told = matches!(error, Err(BackupError::Library(OpenError::Database(_))));
    assert!(is_told, "{error:?}");
    let mut library = TestLibrary::open(&folder, &TestReader::default());
    assert!(matches!(library.wait_for_news(), News::DatabaseReplaced(_)));
}

#[test]
fn a_score_goes_along_with_the_name_next_to_it() {
    let (from, mut library) = first();
    let id = library
        .library
        .add_sung(&song(&from, "b"), Some("Malee"), 400);
    library.library.set_score(id, 80);
    let backup = carry(&back_up(&library), &from);
    let scores = |folder: &TestFolder| {
        let library = TestLibrary::open(folder, &TestReader::default());
        let best = library.library.night().best_scores().into_iter();
        let best = best.map(|(name, score)| (name.to_owned(), score));
        best.collect::<Vec<_>>()
    };
    // Who sang it here in the same second, and with which score.
    let here = [
        (None, None, ("Malee", 80)),
        (Some("Malee"), None, ("Malee", 80)),
        (Some("Malee"), Some(70), ("Malee", 70)),
        (Some("Somchai"), Some(60), ("Somchai", 60)),
    ];
    for (singer, score, best) in here {
        let folder = second();
        let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
        let b = song(&folder, "other/bb");
        let id = library.library.add_sung(&b, singer, 400);
        if let Some(score) = score {
            library.library.set_score(id, score);
        }
        drop(library);
        bring_back(backup.clone(), &folder);
        assert_eq!(scores(&folder), [(best.0.to_owned(), best.1)]);
    }
    // The score of another one is no score of this name.
    let folder = second();
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    let b = song(&folder, "other/bb");
    library.library.add_sung(&b, Some("Somchai"), 400);
    drop(library);
    bring_back(backup, &folder);
    assert_eq!(scores(&folder), []);
}

#[test]
fn a_made_up_score_or_name_does_no_harm() {
    let sung = |singer: &str, score: &str| {
        let folder = TestFolder::new();
        let text = format!(
            r#"{{"format": 1, "settings": {{}}, "names": {{}}, "history": [
            {{"song": 0, "at": 5, "singer": "{singer}", "seconds": 5, "score": {score}}}],
            "songs": [{{"song": "/a.song", "favourite": false, "settings": null, "made_here": null}}]}}"#
        );
        bring_back(open_text(&folder, &text).unwrap(), &folder);
        let database = rusqlite::Connection::open(folder.data().join("library.db")).unwrap();
        let sql = "SELECT singer, score FROM history";
        let read = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?));
        database.query_row(sql, [], read).unwrap()
    };
    let is = |name: &str, score: Option<u8>| (Some(name.to_owned()), score);
    assert_eq!(sung("Aek", "1"), is("Aek", Some(1)));
    assert_eq!(sung("Aek", "100"), is("Aek", Some(100)));
    assert_eq!(sung("Aek", "0"), is("Aek", None));
    assert_eq!(sung("Aek", "101"), is("Aek", None));
    assert_eq!(sung(" ", "50"), (None, None));
    // Nobody sees what makes this name another one.
    assert_eq!(sung(r"A\u0007e\tk", "50"), is("Ae k", Some(50)));
}

#[test]
fn of_two_copies_the_one_that_can_be_sung_gets_what_comes() {
    let (_from, first) = first();
    let backup = back_up(&first);
    let folder = TestFolder::new();
    let away = folder.path().join("a drive");
    fs::create_dir_all(&away).unwrap();
    let here = folder.write_song("z", "B");
    for ending in ["song", "words"] {
        let copy = away.join("b").with_extension(ending);
        fs::copy(here.with_extension(ending), copy).unwrap();
    }
    let mut library = TestLibrary::with_songs(&folder, &TestReader::default());
    library.library.add_folder(&away);
    library.wait_for_scan();
    fs::rename(&away, folder.path().join("unplugged")).unwrap();
    library.scan();
    assert_eq!(library.unavailable(), ["B"]);
    drop(library);
    bring_back(backup, &folder);
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert!(library.library.is_favourite(&here));
}

#[test]
fn many_songs_that_were_made_with_one_name_all_come_back() {
    let from = TestFolder::new();
    let library = open_with_kar(&from);
    for number in 0..3 {
        let made = from.songs().join(number.to_string()).join("mine.kar");
        fs::create_dir_all(made.parent().unwrap()).unwrap();
        fs::write(&made, kar(&number.to_string())).unwrap();
        library.mark_made_here(&made);
    }
    let backup = library.back_up().wait(goes_along).unwrap();
    let folder = TestFolder::new();
    let songs = made_songs(&folder);
    fs::create_dir_all(&songs).unwrap();
    // One of them is there under another name.
    fs::write(songs.join("yours.kar"), kar("1")).unwrap();
    for _ in 0..2 {
        bring_back(backup.clone(), &folder);
        assert_eq!(files_in(&songs), ["mine 2.kar", "mine.kar", "yours.kar"]);
    }
}

/// What came in has to go out again, or no backup would work any more.
#[test]
fn two_files_that_are_too_much_together_change_nothing() {
    let folder = TestFolder::new();
    let sung_often = |letter: &str| {
        let sung = vec![r#"{"song":0,"at":AT,"singer":null,"seconds":0}"#; 1500].into_iter();
        let sung = sung.zip(0..);
        let sung: Vec<_> = sung
            .map(|(sung, at)| sung.replace("AT", &at.to_string()))
            .collect();
        let (sung, path) = (sung.join(","), letter.repeat(4000));
        let text = format!(
            r#"{{"format": 1, "settings": {{}}, "names": {{}}, "history": [{sung}],
            "songs": [{{"song": "{path}", "favourite": true, "settings": null, "made_here": null}}]}}"#
        );
        open_text(&folder, &text).unwrap()
    };
    bring_back(sung_often("a"), &folder);
    let error = sung_often("b").bring_back(&folder.data(), &made_songs(&folder), goes_along);
    assert!(matches!(error, Err(BackupError::TooLarge)));
    let library = TestLibrary::open(&folder, &TestReader::default());
    let contents = carry(&back_up(&library), &folder).contents();
    assert_eq!((contents.sung, contents.favourites), (1500, 1));
}

/// Songs have their bytes in a backup, so the ones from both sides count.
#[test]
fn songs_that_are_too_much_together_are_not_written() {
    let backup = |letter: &str| {
        let from = TestFolder::new();
        let library = open_with_kar(&from);
        for number in 0..10 {
            let made = from.songs().join(format!("{letter}{number}.kar"));
            let mut song = kar(&format!("{letter}{number}"));
            // A reader goes over a part that it does not know.
            song.extend(b"XTRA");
            song.extend(3_900_000u32.to_be_bytes());
            song.resize(song.len() + 3_900_000, 0);
            fs::write(&made, song).unwrap();
            library.mark_made_here(&made);
        }
        let backup = library.back_up().wait(goes_along).unwrap();
        assert_eq!(backup.contents().made, 10);
        backup
    };
    let folder = TestFolder::new();
    bring_back(backup("a"), &folder);
    let library = open_with_kar(&folder);
    library.scan();
    library.wait_for_looks();
    drop(library);
    let songs = made_songs(&folder);
    let error = backup("b").bring_back(&folder.data(), &songs, goes_along);
    assert!(matches!(error, Err(BackupError::TooLarge)));
    assert_eq!(files_in(&songs).len(), 10);
}

#[test]
fn an_entry_stays_one_when_its_song_is_edited_after_the_backup() {
    let (folder, mut library) = first();
    let backup = carry(&back_up(&library), &folder);
    // No folder is shared, and nobody looked at the history in between.
    folder.write_words("a", "better");
    library.scan();
    let edited = carry(&back_up(&library), &folder);
    folder.write_words("a", "right");
    library.scan();
    drop(library);
    for backup in [backup, edited] {
        bring_back(backup, &folder);
        let library = TestLibrary::open(&folder, &TestReader::default());
        assert_eq!(library.library.night().songs(), 3);
        assert_eq!(listed(&library, SongList::Most), ["A", "C"]);
    }
}

#[test]
fn a_backup_says_as_what_an_entry_is_known_and_older_ones_do_not() {
    let (folder, library) = first();
    let file = folder.path().join("backup.json");
    let bytes = back_up(&library).to_bytes(Vec::new()).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert_eq!(text.matches("\"known_as\": ").count(), 3);
    let wrong = text.replacen("\"known_as\": \"", "\"known_as\": \"no song ", 1);
    fs::write(&file, wrong).unwrap();
    let error = Backup::open(&file, goes_along).unwrap_err();
    assert!(matches!(error, BackupError::Broken));

    let mut older: serde_json::Value = serde_json::from_str(&text).unwrap();
    for entry in older["history"].as_array_mut().unwrap() {
        entry.as_object_mut().unwrap().remove("known_as").unwrap();
    }
    fs::write(&file, older.to_string()).unwrap();
    let backup = Backup::open(&file, goes_along).unwrap();
    drop(library);
    bring_back(backup.clone(), &folder);
    let library = TestLibrary::open(&folder, &TestReader::default());
    assert_eq!(library.library.night().songs(), 3);
    drop(library);
    let folder = second();
    bring_back(backup, &folder);
    let library = TestLibrary::with_songs(&folder, &TestReader::default());
    check_first(&library, &folder);
}
