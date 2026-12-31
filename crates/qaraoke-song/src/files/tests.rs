use std::time::Duration;

use super::*;
use crate::{
    MidiError,
    test_files::{Folder, QUARTER, TEXT, cur, song},
};

const LYR: &[u8] = b"Title\r\nArtist\r\nC\r\n\r\nla";

/// Adds an NCN song with these names and gives the path of its first file.
fn add_ncn(folder: &Folder, [mid, lyr, cursor]: [&str; 3]) -> PathBuf {
    folder.add(lyr, LYR);
    folder.add(cursor, &cur(&[0, 24, 48]));
    folder.add(mid, &song(QUARTER, &[]))
}

fn read(path: &Path) -> Result<Song, SongError> {
    SongFiles::find(path)?.read(None)
}

fn problem(path: &Path) -> (PathBuf, Problem) {
    let error = read(path).unwrap_err();
    (error.path, error.problem)
}

#[test]
fn reads_a_kar_file() {
    let folder = Folder::new();
    let bytes = song(QUARTER, &[&[(1, TEXT, b"la")]]);
    let song = read(&folder.add("My song.KAR", &bytes)).unwrap();
    assert_eq!(song.title, "My song");
    assert_eq!(song.lyrics[0].text(), "la");
}

#[test]
fn opens_the_music_of_a_file_without_words() {
    let folder = Folder::new();
    let path = folder.add("1001.mid", &song(QUARTER, &[]));
    assert_eq!(
        Music::open(&path).unwrap().duration(),
        Duration::from_secs(10)
    );
    let broken = folder.add("1002.mid", b"no music");
    let error = Music::open(&broken).unwrap_err();
    assert_eq!(error.path, broken);
    assert!(matches!(
        error.problem,
        Problem::Midi(MidiError::NotMidi(_))
    ));
}

#[test]
fn finds_ncn_songs_in_both_layouts() {
    for names in [
        ["1001.mid", "1001.lyr", "1001.cur"],
        ["1001.MID", "1001.Lyr", "1001.CUR"],
        ["Song/1001.mid", "Lyrics/1001.lyr", "Cursor/1001.cur"],
        ["Song/1/1001.mid", "Lyrics/1/1001.lyr", "Cursor/1/1001.cur"],
        ["SONG/a/1001.MID", "lyrics/A/1001.LYR", "CURSOR/a/1001.Cur"],
        // The nearest folder counts.
        [
            "song/Song/1001.mid",
            "song/Lyrics/1001.lyr",
            "song/Cursor/1001.cur",
        ],
        ["Song/1/1001.mid", "Lyrics/1/1001.lyr", "Song/1/1001.cur"],
    ] {
        let folder = Folder::new();
        let song = read(&add_ncn(&folder, names)).unwrap();
        assert_eq!(song.code.as_deref(), Some("1001"), "{names:?}");
        assert_eq!(song.title, "Title");
    }
}

/// The test above cannot show this on macOS and Windows, where the system ignores case.
#[test]
fn matches_names_in_any_case() {
    let find = |names: &[&str], wanted: &str| {
        let names: Names = names.iter().map(OsString::from).collect();
        let name = names.get(OsStr::new(wanted));
        name.map(|name| name.to_str().unwrap().to_owned())
    };
    let find_lyr = |names: &[&str]| find(names, "1001.lyr");
    assert_eq!(find_lyr(&["1002.LYR", "1001.LYR"]).unwrap(), "1001.LYR");
    assert_eq!(find_lyr(&["1001.Lyr", "1001.LYR"]).unwrap(), "1001.LYR");
    assert_eq!(find_lyr(&["1001.lyr2", "11001.lyr"]), None);
    assert_eq!(find(&["LYRICS"], "Lyrics").unwrap(), "LYRICS");
}

/// Linux allows such names. They would look the same after a lossy conversion. One that is exactly
/// right is found before any folder is listed.
#[cfg(unix)]
#[test]
fn a_name_that_is_not_text_never_stands_for_another() {
    use std::os::unix::ffi::OsStringExt;

    let name = |bytes: &[u8]| OsString::from_vec(bytes.to_vec());
    let names: Names = [b"\xFE.lyr", b"\xFF.lyr"]
        .map(|n| name(n))
        .into_iter()
        .collect();
    let find = |wanted: &[u8]| names.get(&name(wanted)).cloned();
    assert_eq!(find(b"\xFD.lyr"), None);
    assert_eq!(find("\u{FFFD}.lyr".as_bytes()), None);
}

#[test]
fn lists_folders_to_find_a_name_in_any_case() {
    let folder = Folder::new();
    folder.add("LYRICS/1/1001.LYR", LYR);
    let names = ["lyrics", "1", "1001.lyr"].map(OsString::from);
    let find = |names| SongFinder::default().find_in_any_case(&folder.0, names);
    assert_eq!(fs::read(find(&names).unwrap().unwrap()).unwrap(), LYR);
    assert_eq!(find(&names[..2]).unwrap(), None);
    assert_eq!(find(&names[1..]).unwrap(), None);
}

#[test]
fn an_empty_path_is_the_current_folder() {
    let names = list(Path::new("")).unwrap();
    assert!(names.get(OsStr::new("cargo.TOML")).is_some());
}

/// Listing a folder of thousands of files again for each of them takes minutes.
#[test]
fn a_finder_lists_a_folder_once() {
    let folder = Folder::new();
    let name = OsStr::new("1.lyr");
    let mut finder = SongFinder::default();
    // A drive that is away for a moment is asked again.
    assert!(finder.names_in(&folder.0.join("songs")).is_err());
    let path = folder.add("songs/1.LYR", LYR);
    let songs = path.parent().unwrap();
    assert!(finder.names_in(songs).unwrap().get(name).is_some());

    fs::remove_file(&path).unwrap();
    assert!(finder.names_in(songs).unwrap().get(name).is_some());
    let mut new = SongFinder::default();
    assert!(new.names_in(songs).unwrap().get(name).is_none());
}

#[test]
fn a_missing_part_is_named() {
    let folder = Folder::new();
    let mid = folder.add("Song/1001.mid", &song(QUARTER, &[]));
    assert_eq!(problem(&mid), (mid.clone(), Problem::Missing(Part::Words)));
    folder.add("Lyrics/1001.lyr", LYR);
    assert_eq!(problem(&mid), (mid.clone(), Problem::Missing(Part::Times)));
    // A folder with the right name is not a part.
    fs::create_dir_all(folder.0.join("Cursor/1001.cur")).unwrap();
    assert_eq!(problem(&mid), (mid, Problem::Missing(Part::Times)));
}

/// A drive can fail for a moment. The words may well be there.
#[cfg(unix)]
#[test]
fn a_part_in_a_folder_that_cannot_be_listed_is_not_missing() {
    use std::os::unix::fs::PermissionsExt;

    let folder = Folder::new();
    let mid = add_ncn(
        &folder,
        ["Song/1001.mid", "Lyrics/1001.lyr", "Cursor/1001.cur"],
    );
    let lyrics = folder.0.join("Lyrics");
    let set_mode = |mode| fs::set_permissions(&lyrics, fs::Permissions::from_mode(mode)).unwrap();
    set_mode(0o000);
    let found = SongFiles::find(&mid);
    set_mode(0o755);
    let denied = Problem::Unreadable(io::ErrorKind::PermissionDenied);
    assert_eq!(found.unwrap_err().problem, denied);
    assert!(SongFiles::find(&mid).is_ok());
}

#[test]
fn an_error_names_the_file_with_the_problem() {
    let folder = Folder::new();
    let names = ["1.mid", "1.lyr", "1.cur"];
    let mid = add_ncn(&folder, names);
    let [_, lyr, cursor] = names.map(|name| folder.0.join(name));

    folder.add("1.cur", b"");
    assert_eq!(
        problem(&mid),
        (cursor.clone(), Problem::CutOff(Part::Times))
    );
    folder.add("1.cur", &cur(&[30_000; 40]));
    assert_eq!(problem(&mid), (cursor, Problem::WordsAfterMusic));
    folder.add("1.lyr", b"Title");
    assert_eq!(problem(&mid), (lyr, Problem::NoLyrics));
    let [kar, mid] = ["1.kar", "1.mid"].map(|name| folder.add(name, b""));
    for path in [kar, mid] {
        let (at, problem) = problem(&path);
        assert_eq!(at, path);
        assert!(matches!(problem, Problem::Midi(MidiError::NotMidi(_))));
    }
}

#[test]
fn refuses_what_is_not_a_song() {
    let folder = Folder::new();
    for name in ["a.mp3", "kar", "a.karaoke"] {
        let path = folder.add(name, b"");
        assert_eq!(problem(&path), (path, Problem::NotASong));
    }
    let gone = folder.0.join("gone.kar");
    let not_found = Problem::Unreadable(io::ErrorKind::NotFound);
    assert_eq!(problem(&gone), (gone, not_found));
    let inside = folder.0.join("folder.kar");
    fs::create_dir(&inside).unwrap();
    let not_a_file = Problem::Unreadable(io::ErrorKind::InvalidInput);
    assert_eq!(problem(&inside), (inside, not_a_file));
}

#[test]
fn refuses_files_that_are_too_large() {
    let folder = Folder::new();
    let path = folder.add("a", &[1; 100]);
    assert_eq!(read_file(&path, 100).unwrap().len(), 100);
    let error = read_file(&path, 99).unwrap_err();
    assert_eq!((error.path, error.problem), (path, Problem::TooLarge));

    let mid = add_ncn(&folder, ["1.mid", "1.lyr", "1.cur"]);
    // From the last file that is read to the first.
    for (name, limit) in [
        ("1.cur", MAX_TIME_BYTES),
        ("1.lyr", MAX_LYRIC_BYTES),
        ("1.mid", music::MAX_BYTES),
    ] {
        let path = folder.add(name, &vec![0; limit + 1]);
        assert_eq!(problem(&mid), (path, Problem::TooLarge));
    }
}

#[test]
fn errors_say_what_is_wrong() {
    for (problem, text) in [
        (Problem::NotASong, "not a .kar or .mid file"),
        (
            Problem::Unreadable(io::ErrorKind::PermissionDenied),
            "the file cannot be opened: permission denied",
        ),
        (Problem::TooLarge, "the file is too large for a song"),
        (
            Problem::Midi(MidiError::CutOff),
            "the end of the file is missing",
        ),
        (
            Problem::Missing(Part::Words),
            "the file with the words is missing",
        ),
        (
            Problem::Missing(Part::Times),
            "the file with the times is missing",
        ),
        (Problem::NoLyrics, "the song has no timed words"),
        (
            Problem::CutOff(Part::Words),
            "the end of the words is missing",
        ),
        (
            Problem::CutOff(Part::Times),
            "the end of the times is missing",
        ),
        (
            Problem::WordsAfterMusic,
            "most of the words come after the music",
        ),
        (Problem::OtherMusic, "the file has other music now"),
    ] {
        let error = error(Path::new("a.kar"), problem);
        assert_eq!(error.to_string(), format!("a.kar: {text}"));
    }
}

#[test]
fn finds_a_file_with_another_ending_beside_one() {
    let folder = Folder::new();
    let song = folder.add("My.song.lrc", b"");
    let music = folder.add("my.SONG.Mid", b"");
    folder.add("inner/My.song.txt", b"");
    let beside = |ending| SongFinder::default().beside(&song, ending).unwrap();
    // Some systems find it under the other name.
    let found = beside("mid").unwrap();
    assert_eq!(
        fs::canonicalize(found).unwrap(),
        fs::canonicalize(music).unwrap()
    );
    assert_eq!(beside("txt"), None);
    assert_eq!(
        SongFinder::default().beside(Path::new("/"), "mid"),
        Ok(None)
    );
    let away = folder.add("gone/1.lrc", b"");
    fs::remove_dir_all(away.parent().unwrap()).unwrap();
    let error = SongFinder::default().beside(&away, "mid").unwrap_err();
    assert_eq!(error.path, away);
    assert!(matches!(error.problem, Problem::Unreadable(_)));
}

#[test]
fn bytes_from_elsewhere_go_through_the_same_checks() {
    let kar = |bytes: Vec<u8>| SongBytes::Kar(bytes).read(None, Path::new("a/name.lrc"));
    let words = song(QUARTER, &[&[(1, TEXT, b"la")]]);
    assert_eq!(kar(words).unwrap().title, "name");
    assert_eq!(kar(song(QUARTER, &[])), Err(Problem::NoLyrics));
    assert_eq!(kar(vec![0; music::MAX_BYTES + 1]), Err(Problem::TooLarge));
    assert!(matches!(
        kar(vec![0; music::MAX_BYTES]),
        Err(Problem::Midi(_))
    ));

    let ncn = |mid: &[u8], lyr: &[u8], cur: &[u8]| {
        let [mid, lyr, cur] = [mid, lyr, cur].map(<[u8]>::to_vec);
        SongBytes::Ncn { mid, lyr, cur }.read(None, Path::new("1001.lrc"))
    };
    let (mid, times) = (song(QUARTER, &[]), cur(&[0, 24, 48]));
    let read = ncn(&mid, LYR, &times).unwrap();
    assert_eq!(
        (read.title.as_str(), read.code.as_deref()),
        ("Title", Some("1001"))
    );
    assert!(matches!(ncn(b"", LYR, &times), Err(Problem::Midi(_))));
    let too_large = Err(Problem::TooLarge);
    assert_eq!(ncn(&vec![0; music::MAX_BYTES + 1], LYR, &times), too_large);
    let long = [LYR, &vec![b'a'; MAX_LYRIC_BYTES]].concat();
    assert_eq!(ncn(&mid, &long, &times), too_large);
    assert_eq!(ncn(&mid, LYR, &vec![0; MAX_TIME_BYTES + 1]), too_large);
    let most = ncn(&mid, LYR, &vec![0; MAX_TIME_BYTES]);
    assert_ne!(most, too_large);
}

#[test]
fn a_part_has_two_limits() {
    let folder = Folder::new();
    let file = folder.add("1.lrc", b"12345");
    assert_eq!(read_part(&file, 5).unwrap(), b"12345");
    assert_eq!(read_part(&file, 4).unwrap_err().problem, Problem::TooLarge);
    let large = folder.add("2.lrc", &vec![0; music::MAX_BYTES + 1]);
    let error = read_part(&large, usize::MAX).unwrap_err();
    assert_eq!(error.problem, Problem::TooLarge);
}
