//! The readers and the library together. What a reader says about a file decides whether its song
//! stays in the library.

use std::{fs, io, sync::mpsc, time::Duration};

use qaraoke_library::{Library, News};
use qaraoke_song::{MidiError, Part};

use super::*;
use crate::{language::Language, words};

/// The words and times of a made-up NCN song, and a MIDI file with one note.
const LYR: &[u8] = b"Title\r\nArtist\r\nC\r\n\r\nla";
const CUR: &[u8] = &[0, 0, 24, 0, 48, 0, 0xFF];
const MID: &[u8] =
    b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0C\0\x90\x3C\x64\x60\x80\x3C\0\0\xFF\x2F\0";

struct Songs {
    folder: PathBuf,
    library: Library,
    changed: mpsc::Receiver<()>,
}

impl Songs {
    fn new(name: &str) -> Self {
        let name = format!("qaraoke-reader-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        for (part, bytes) in [
            ("Song/1.mid", MID),
            ("Lyrics/1.lyr", LYR),
            ("Cursor/1.cur", CUR),
        ] {
            let path = folder.join("songs").join(part);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        let (signal, changed) = mpsc::channel();
        let notify = move || {
            let _ = signal.send(());
        };
        let data = folder.join("data");
        let library = Library::open_with_pause(&data, Reader::default(), notify, |_| {});
        let mut songs = Self {
            library: library.unwrap(),
            folder,
            changed,
        };
        songs.library.add_folder(&songs.folder.join("songs"));
        songs.wait_for_scan();
        songs
    }

    fn wait_for_scan(&mut self) {
        let is_over = |news: &News| matches!(news, News::ScanFinished(_));
        while !self.library.update().iter().any(is_over) {
            self.changed.recv_timeout(Duration::from_secs(60)).unwrap();
        }
    }

    fn scan(&mut self) {
        self.library.scan();
        self.wait_for_scan();
    }

    /// The titles with whether they can be sung now.
    fn titles(&self) -> Vec<(String, bool)> {
        let songs = self.library.search("");
        let title =
            |song: &std::sync::Arc<qaraoke_library::Song>| (song.title.clone(), song.is_available);
        songs.iter().map(title).collect()
    }

    fn reasons(&self) -> Vec<&str> {
        self.library.skipped().map(|(_, reason)| reason).collect()
    }
}

impl Drop for Songs {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn title(is_available: bool) -> Vec<(String, bool)> {
    vec![("Title".to_owned(), is_available)]
}

#[test]
fn a_song_without_one_of_its_parts_is_skipped_until_it_is_back() {
    let mut songs = Songs::new("parts");
    assert_eq!(songs.titles(), title(true));
    for (part, bytes, reason) in [
        ("songs/Lyrics/1.lyr", LYR, "words-missing"),
        ("songs/Cursor/1.cur", CUR, "times-missing"),
    ] {
        let part = songs.folder.join(part);
        fs::remove_file(&part).unwrap();
        songs.scan();
        assert_eq!((songs.titles(), songs.reasons()), (vec![], vec![reason]));
        fs::write(&part, bytes).unwrap();
        songs.scan();
        assert_eq!((songs.titles(), songs.reasons()), (title(true), vec![]));
    }
}

/// A drive that goes away for a moment must not turn a good song into a skipped one.
#[cfg(unix)]
#[test]
fn a_song_that_cannot_be_read_for_a_moment_stays() {
    use std::os::unix::fs::PermissionsExt;

    let mut songs = Songs::new("moment");
    for (part, mode) in [("songs/Lyrics", 0o755), ("songs/Lyrics/1.lyr", 0o644)] {
        let part = songs.folder.join(part);
        let set_mode = |mode| fs::set_permissions(&part, fs::Permissions::from_mode(mode)).unwrap();
        // Another time makes the library read the song again.
        fs::write(songs.folder.join("songs/Song/1.mid"), MID).unwrap();
        set_mode(0o000);
        songs.scan();
        set_mode(mode);
        assert_eq!((songs.titles(), songs.reasons()), (title(false), vec![]));
        songs.scan();
        assert_eq!(songs.titles(), title(true));
    }
}

#[test]
fn takes_the_encoding_that_the_user_chose() {
    let folder = std::env::temp_dir().join(format!("qaraoke-encoding-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("1.mid");
    // "é" in UTF-8, which are two Thai letters in Windows-874.
    let lyr = [b"\xC3\xA9\r\n".as_slice(), &LYR[7..]].concat();
    for (part, bytes) in [("1.mid", MID), ("1.lyr", &lyr), ("1.cur", CUR)] {
        fs::write(folder.join(part), bytes).unwrap();
    }
    let titles = [None, Some("utf-8"), Some("windows-874"), Some("unknown")].map(|encoding| {
        let song = read_song(&path, encoding, &Plugins::default(), &Arc::default());
        let title = song.unwrap().0.title;
        assert_eq!(
            Reader::default().read(&path, None, encoding).unwrap().title,
            title
        );
        title
    });
    fs::remove_dir_all(folder).unwrap();
    assert_eq!(titles, ["é", "é", "รฉ", "é"]);
}

#[test]
fn every_problem_has_words_of_its_own() {
    let midi = [
        MidiError::TooLarge,
        MidiError::CutOff,
        MidiError::NotMidi(""),
        MidiError::FrameTiming,
        MidiError::NoNotes,
    ];
    let others = [
        Problem::NotASong,
        Problem::NoLyrics,
        Problem::Missing(Part::Words),
        Problem::Missing(Part::Times),
        Problem::CutOff(Part::Words),
        Problem::CutOff(Part::Times),
        Problem::WordsAfterMusic,
        Problem::Unreadable(io::ErrorKind::NotFound),
    ];
    let problems = midi.into_iter().map(Problem::Midi).chain(others);
    let mut texts: Vec<_> = problems
        .map(|problem| words::reason(reason(problem.into())))
        .collect();
    // The library has two reasons of its own.
    texts.extend(["name", "panic"].map(words::reason));
    for language in Language::ALL {
        let mut texts: Vec<_> = texts.iter().map(|text| text.of(language)).collect();
        let count = texts.len();
        texts.sort_unstable();
        texts.dedup();
        assert_eq!(texts.len(), count);
    }
}

/// The try-out of the kit has only the failure, and says the same as the app.
#[test]
fn a_failure_has_the_same_code_in_the_try_out() {
    for failure in [
        Failure::Cancelled,
        Failure::TooManySteps,
        Failure::TooMuchMemory,
        Failure::Stopped,
        Failure::OutsideMemory,
        Failure::TooLong,
        Failure::WrongParts,
        Failure::Refused("why".into()),
    ] {
        assert_eq!(
            reason(Unread::Plugin(Fault::from(&failure))),
            failure.code()
        );
    }
}

#[test]
fn the_search_gets_the_lines_of_a_song_up_to_a_limit() {
    let folder = std::env::temp_dir().join(format!("qaraoke-lyrics-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("1.mid");
    let read = |lines: &[&str]| {
        let words = lines.join("\r\n");
        let letters = lines.iter().map(|line| line.chars().count()).sum::<usize>();
        // A time for each letter, and more than enough of them for the ends of the lines.
        let times = (0..letters + 2 * lines.len()).map(|_| [24, 0]);
        let cur = [times.flatten().collect(), vec![0xFF, 0xFF]].concat();
        let lyr = format!("Title\r\nArtist\r\nC\r\n\r\n{words}");
        fs::write(folder.join("1.lyr"), lyr).unwrap();
        fs::write(folder.join("1.cur"), cur).unwrap();
        fs::write(&path, MID).unwrap();
        Reader::default().read(&path, None, None).unwrap().lyrics
    };
    assert_eq!(read(&["รักเธอ", "la la"]), "รักเธอ\nla la");
    let line = "ที่บ้าน".repeat(10);
    let long = read(&vec![line.as_str(); 200]);
    fs::remove_dir_all(&folder).unwrap();
    assert!((MAX_LYRICS - 2 * line.len()..=MAX_LYRICS).contains(&long.len()));
    assert!(long.split('\n').all(|one| one == line));
}

#[test]
fn a_song_without_its_words_says_so_when_somebody_sings_it() {
    let folder = std::env::temp_dir().join(format!("qaraoke-no-words-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("1.mid");
    fs::write(&path, MID).unwrap();
    let why = read_song(&path, None, &Plugins::default(), &Arc::default()).unwrap_err();
    fs::remove_dir_all(folder).unwrap();
    assert_eq!(why, Unread::File(Problem::Missing(Part::Words)));
    assert!(!why.is_away());
}
