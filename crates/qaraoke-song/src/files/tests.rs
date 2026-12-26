use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::{
    MidiError,
    test_files::{QUARTER, TEXT, cur, song},
};

/// A folder that is gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-song-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn add(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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
        let names = names.iter().map(OsString::from);
        match_name(names, OsStr::new(wanted)).map(|name| name.into_string().unwrap())
    };
    let find_lyr = |names: &[&str]| find(names, "1001.lyr");
    assert_eq!(find_lyr(&["1002.LYR", "1001.LYR"]).unwrap(), "1001.LYR");
    assert_eq!(find_lyr(&["1001.Lyr", "1001.LYR"]).unwrap(), "1001.LYR");
    assert_eq!(find_lyr(&["1001.lyr2", "11001.lyr"]), None);
    assert_eq!(find(&["LYRICS"], "Lyrics").unwrap(), "LYRICS");
}

/// Linux allows such names. They would look the same after a lossy conversion.
#[cfg(unix)]
#[test]
fn names_that_are_not_text_must_be_the_same() {
    use std::os::unix::ffi::OsStringExt;

    let name = |bytes: &[u8]| OsString::from_vec(bytes.to_vec());
    let names = [name(b"\xFE.lyr"), name(b"\xFF.lyr")];
    let find = |wanted: &[u8]| match_name(names.iter().cloned(), &name(wanted));
    assert_eq!(find(b"\xFF.lyr"), Some(name(b"\xFF.lyr")));
    assert_eq!(find(b"\xFD.lyr"), None);
    assert_eq!(find("\u{FFFD}.lyr".as_bytes()), None);
}

#[test]
fn lists_folders_to_find_a_name_in_any_case() {
    let folder = Folder::new();
    folder.add("LYRICS/1/1001.LYR", LYR);
    let names = ["lyrics", "1", "1001.lyr"].map(OsString::from);
    let found = find_in_any_case(&folder.0, &names).unwrap();
    assert_eq!(fs::read(found).unwrap(), LYR);
    assert_eq!(find_in_any_case(&folder.0, &names[..2]), None);
    assert_eq!(find_in_any_case(&folder.0, &names[1..]), None);
}

#[test]
fn an_empty_path_is_the_current_folder() {
    let mut names = names_in(Path::new("")).unwrap();
    assert!(names.any(|name| name == "Cargo.toml"));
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

#[test]
fn an_error_names_the_file_with_the_problem() {
    let folder = Folder::new();
    let names = ["1.mid", "1.lyr", "1.cur"];
    let mid = add_ncn(&folder, names);
    let [_, lyr, cursor] = names.map(|name| folder.0.join(name));

    folder.add("1.cur", b"");
    assert_eq!(problem(&mid), (cursor, Problem::CutOff(Part::Times)));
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
    ] {
        let error = error(Path::new("a.kar"), problem);
        assert_eq!(error.to_string(), format!("a.kar: {text}"));
    }
}
