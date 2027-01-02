//! What a person has in Qaraoke, for `packaging/try-update.sh`: it has to be there after an update.
//!
//! `kept fill DATA SONGS` makes a song and a library that has its folder, settings and a queue.
//! `kept check DATA SONGS` fails when one of them is missing. The app has to read the song in between.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use qaraoke_library::{Library, ReadError, SongDetails, SongReader, SongSettings};

const TITLE: &str = "Kept Song";
const SETTING: (&str, &str) = ("try_update", "kept");

/// Leaves every song to the app.
struct NoReader;

impl SongReader for NoReader {
    fn files(&self, _: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
        None
    }

    fn read(&self, _: &Path, _: Option<&str>, _: Option<&str>) -> Result<SongDetails, ReadError> {
        unreachable!("no file is a song to this reader")
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [action, data, songs] = args.as_slice() else {
        eprintln!("usage: kept fill|check DATA SONGS");
        return ExitCode::FAILURE;
    };
    let songs = std::path::absolute(songs).expect("a folder for the songs");
    let library = Library::open(Path::new(data), NoReader, || {}, std::thread::sleep)
        .expect("the library opens");
    if action == "fill" {
        fill(library, &songs);
        return ExitCode::SUCCESS;
    }
    let missing = missing(&library, &songs);
    for what in &missing {
        eprintln!("missing: {what}");
    }
    for (path, reason) in library.skipped() {
        eprintln!("skipped: {} ({reason})", path.display());
    }
    ExitCode::from(u8::from(!missing.is_empty()))
}

fn song(songs: &Path) -> PathBuf {
    songs.join("kept.kar")
}

fn song_settings() -> SongSettings {
    SongSettings {
        key: -3,
        speed: 90,
        ..SongSettings::default()
    }
}

fn fill(mut library: Library, songs: &Path) {
    fs::create_dir_all(songs).expect("the folder of the songs");
    fs::write(song(songs), kar()).expect("the song");
    library.add_folder(songs);
    library.set_setting(SETTING.0, SETTING.1);
    library.set_song_settings(&song(songs), song_settings());
    library.edit_queue(|queue| queue.add(&song(songs)));
}

fn missing(library: &Library, songs: &Path) -> Vec<&'static str> {
    let path = song(songs);
    let in_queue = library.queue().entries().iter().any(|one| one.path == path);
    [
        (
            "the folder",
            library.folders().iter().any(|one| one == songs),
        ),
        (
            "the song",
            library.song(&path).is_some_and(|song| song.title == TITLE),
        ),
        ("a setting", library.setting(SETTING.0) == Some(SETTING.1)),
        (
            "the settings of the song",
            library.song_settings(&path) == song_settings(),
        ),
        ("the queue", in_queue),
    ]
    .into_iter()
    .filter_map(|(what, is_there)| (!is_there).then_some(what))
    .collect()
}

/// One note with its word, so that the app takes it for a song.
fn kar() -> Vec<u8> {
    let mut track = Vec::new();
    // A text at the very start counts as a comment, so the word comes a quarter note later.
    for (pause, text) in [(0, format!("@T{TITLE}").as_str()), (0x60, "\\la")] {
        track.extend([pause, 0xFF, 1, text.len() as u8]);
        track.extend(text.as_bytes());
    }
    track.extend([0, 0x90, 60, 100, 0x60, 0x80, 60, 0]);
    track.extend([0, 0xFF, 0x2F, 0]);

    let mut file = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
    file.extend((track.len() as u32).to_be_bytes());
    file.extend(track);
    file
}
