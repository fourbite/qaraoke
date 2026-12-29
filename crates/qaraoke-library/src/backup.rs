//! Everything that somebody chose, sang and made here, in one file for another computer.

use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use qaraoke_song::SongFiles;
use serde::{Deserialize, Serialize};

use crate::{
    digest::Digest,
    kept::{Files, Kept},
    night::SungSong,
    song::SongSettings,
    store::{OpenError, Store},
};

/// Goes up when an older Qaraoke would read the file wrongly.
const FORMAT: u32 = 1;

/// The most bytes in a file. All of it is in memory at once.
const LONGEST: u64 = 100_000_000;

/// The end of the year 9999, in seconds since 1970. Later times, and ones before 1970, are no times of a song.
const LAST_TIME: i64 = 253_402_300_799;

/// The most letters in the name of a singer.
const LONGEST_NAME: usize = 100;

/// In bytes. Linux takes 255 with a number and the ending, and a Thai letter has three.
const LONGEST_FILE_NAME: usize = 200;

/// Why there is no backup, or why it changed nothing.
#[derive(Debug)]
pub enum BackupError {
    /// It is no backup, or a part of it is missing or wrong.
    Broken,
    /// A newer Qaraoke made it.
    Newer,
    TooLarge,
    /// The file cannot be read, or a song in it cannot be written.
    Io(io::Error),
    /// The library could not keep everything until now, so it does not know what to put together.
    NotSaved,
    Library(OpenError),
}

impl From<io::Error> for BackupError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<OpenError> for BackupError {
    fn from(error: OpenError) -> Self {
        Self::Library(error)
    }
}

impl From<rusqlite::Error> for BackupError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Library(OpenError::Database(error.into()))
    }
}

/// How much is in a backup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackupContents {
    pub favourites: usize,
    pub sung: usize,
    pub names: usize,
    /// Songs that were made here, with their files.
    pub made: usize,
    /// Songs that were made here and whose files could not be read.
    pub unread: usize,
    /// Songs that nobody could look into. Another computer cannot find them.
    pub unknown: usize,
}

/// What a library has for a backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    /// Every song under its identity, see [`Files::identity`].
    kept: Kept,
    made: Vec<MadeSong>,
    unread: usize,
}

/// The file of a song that was made here.
#[derive(Clone, Debug, PartialEq, Eq)]
struct MadeSong {
    /// Of its file, without the ending.
    name: String,
    bytes: Vec<u8>,
}

/// The file itself.
#[derive(Serialize, Deserialize)]
struct Written {
    /// For the person who opens it.
    #[serde(default)]
    about: Vec<String>,
    format: u32,
    settings: BTreeMap<String, String>,
    names: BTreeMap<String, i64>,
    songs: Vec<WrittenSong>,
    history: Vec<WrittenSung>,
}

#[derive(Serialize, Deserialize)]
struct WrittenSong {
    song: PathBuf,
    favourite: bool,
    settings: Option<SongSettings>,
    made_here: Option<WrittenFile>,
}

#[derive(Serialize, Deserialize)]
struct WrittenFile {
    name: String,
    base64: String,
}

#[derive(Serialize, Deserialize)]
struct WrittenSung {
    /// The place in the list of songs.
    song: usize,
    at: i64,
    singer: Option<String>,
    seconds: u32,
}

/// All that is read of a file from another version.
#[derive(Deserialize)]
struct Format {
    format: u32,
}

/// A backup that the library is getting ready.
pub struct BackupOnItsWay(pub(crate) Receiver<(Kept, Files)>);

impl BackupOnItsWay {
    /// Waits for the library and reads the songs that were made here, so call it outside the interface thread.
    /// `goes_along` says which settings of the app mean something on another computer.
    pub fn wait(self, goes_along: impl Fn(&str) -> bool) -> Result<Backup, BackupError> {
        let (kept, files) = self.0.recv().map_err(|_| BackupError::NotSaved)?;
        Ok(Backup::new(kept, files, goes_along))
    }
}

impl Backup {
    fn new(mut kept: Kept, mut files: Files, goes_along: impl Fn(&str) -> bool) -> Self {
        let mut made = Vec::new();
        let mut unread = 0;
        for path in std::mem::take(&mut kept.made_here) {
            let Ok(bytes) = read(&path) else {
                unread += 1;
                continue;
            };
            let name = path.file_stem().unwrap_or_default();
            let name = name.to_string_lossy().into_owned();
            // It may have changed since the last scan.
            files.digests.insert(path.clone(), Digest::of_bytes(&bytes));
            kept.made_here.insert(path);
            made.push(MadeSong { name, bytes });
        }
        kept.settings.retain(|name, _| goes_along(name));
        Self {
            kept: kept.with_paths(|path| files.identity(path)),
            made,
            unread,
        }
    }

    pub fn contents(&self) -> BackupContents {
        let songs = self.kept.songs().into_iter();
        BackupContents {
            favourites: self.kept.favourites.len(),
            sung: self.kept.history.len(),
            names: self.kept.singers.len(),
            made: self.made.len(),
            unread: self.unread,
            unknown: songs
                .filter(|path| Digest::waiting_at(path).is_none())
                .count(),
        }
    }

    /// The file, with these lines at its start for the person who opens it. It is read again as a check, so that
    /// nobody finds out on another computer that it does not work.
    pub fn to_bytes(&self, about: Vec<String>) -> Result<Vec<u8>, BackupError> {
        let songs = self.kept.songs();
        let places: HashMap<_, _> = songs.iter().copied().zip(0..).collect();
        let files = self.made.iter();
        let files: HashMap<_, _> = files
            .map(|made| (Digest::of_bytes(&made.bytes).waiting_path(), made))
            .collect();
        let write = |path: &&PathBuf| WrittenSong {
            song: (*path).clone(),
            favourite: self.kept.favourites.contains(*path),
            settings: self.kept.song_settings.get(*path).cloned(),
            made_here: files.get(*path).map(|made| WrittenFile {
                name: made.name.clone(),
                base64: BASE64_STANDARD.encode(&made.bytes),
            }),
        };
        let sung = |song: &SungSong| WrittenSung {
            song: places[&song.path],
            at: song.at,
            singer: song.singer.clone(),
            seconds: song.seconds,
        };
        let names = self.kept.singers.iter();
        let written = Written {
            about,
            format: FORMAT,
            settings: self.kept.settings.clone(),
            names: names.map(|(name, at)| (name.clone(), *at)).collect(),
            songs: songs.iter().map(write).collect(),
            history: self.kept.history.iter().map(sung).collect(),
        };
        // untested: only a path that is not text fails, and the database has none
        let bytes = serde_json::to_vec_pretty(&written).map_err(|_| BackupError::Broken)?;
        Self::from_bytes(&bytes, |_| true)?;
        Ok(bytes)
    }

    /// Reads and checks a file, and changes nothing. Call it outside the interface thread.
    pub fn open(path: &Path, goes_along: impl Fn(&str) -> bool) -> Result<Self, BackupError> {
        Self::from_bytes(&read(path)?, goes_along)
    }

    fn from_bytes(bytes: &[u8], goes_along: impl Fn(&str) -> bool) -> Result<Self, BackupError> {
        if bytes.len() as u64 > LONGEST {
            return Err(BackupError::TooLarge);
        }
        let broken = |_| BackupError::Broken;
        // A newer one may have another shape, and is not broken.
        let Format { format } = serde_json::from_slice(bytes).map_err(broken)?;
        if format > FORMAT {
            return Err(BackupError::Newer);
        }
        let written: Written = serde_json::from_slice(bytes).map_err(broken)?;
        written.check(goes_along).ok_or(BackupError::Broken)
    }

    /// Puts it together with the library in the data folder of the app, which must be closed. The songs go into the
    /// folder `songs`. When something fails, everything is as before.
    pub fn bring_back(self, data: &Path, songs: &Path) -> Result<(), BackupError> {
        let (mut store, ..) = Store::open(data)?;
        let (here, files) = (store.kept()?, store.files()?);
        let known: Vec<_> = files.here.iter().map(|path| files.identity(path)).collect();
        let is_new =
            |made: &&MadeSong| !known.contains(&Digest::of_bytes(&made.bytes).waiting_path());
        let new: Vec<_> = self.made.iter().filter(is_new).collect();
        let folder = (!new.is_empty()).then(|| crate::library::tidy(songs));

        let mut written = NewFiles::default();
        for made in new {
            written.add(made, songs)?;
        }
        store.replace_kept(&here.put_together(self.kept, &files), folder.as_deref())?;
        written.stay();
        Ok(())
    }
}

impl Written {
    /// `None` when something in it cannot be.
    fn check(self, goes_along: impl Fn(&str) -> bool) -> Option<Backup> {
        let mut kept = Kept {
            settings: self.settings,
            ..Kept::default()
        };
        kept.settings.retain(|name, _| goes_along(name));
        let names = self.names.into_iter();
        kept.singers = names.map(|(name, at)| (short(&name), time(at))).collect();
        let paths: Vec<_> = self.songs.iter().map(|song| song.song.clone()).collect();
        let mut made = Vec::new();
        for song in self.songs {
            if song.favourite {
                kept.favourites.insert(song.song.clone());
            }
            if let Some(settings) = song.settings {
                kept.song_settings.insert(song.song.clone(), settings);
            }
            if let Some(file) = song.made_here {
                let bytes = BASE64_STANDARD.decode(file.base64).ok()?;
                let is_it = Digest::of_bytes(&bytes).waiting_path() == song.song;
                made.push(is_it.then_some(MadeSong {
                    name: file.name,
                    bytes,
                })?);
                kept.made_here.insert(song.song);
            }
        }
        for sung in self.history {
            kept.history.push(SungSong {
                id: 0,
                path: paths.get(sung.song)?.clone(),
                singer: sung.singer.as_deref().map(short),
                at: time(sung.at),
                seconds: sung.seconds,
                score: None,
            });
        }
        Some(Backup {
            kept,
            made,
            unread: 0,
        })
    }
}

fn short(name: &str) -> String {
    name.chars().take(LONGEST_NAME).collect()
}

fn time(at: i64) -> i64 {
    at.clamp(0, LAST_TIME)
}

fn read(path: &Path) -> Result<Vec<u8>, BackupError> {
    // Opening a pipe would wait for a writer that may never come.
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(LONGEST + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The songs of a backup that are written so far. They go away again unless everything worked.
#[derive(Default)]
struct NewFiles(Vec<PathBuf>);

impl NewFiles {
    fn add(&mut self, made: &MadeSong, folder: &Path) -> Result<(), BackupError> {
        fs::create_dir_all(folder)?;
        let Some((path, mut file)) = create(made, folder)? else {
            return Ok(());
        };
        self.0.push(path.clone());
        file.write_all(&made.bytes)?;
        let song = SongFiles::Kar(path).read(None);
        song.map(|_| ()).map_err(|_| BackupError::Broken)
    }

    fn stay(mut self) {
        self.0.clear();
    }
}

impl Drop for NewFiles {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

/// Makes a file with a name that is free. `None` when the song is there already, from a time before, when no scan came
/// in between.
fn create(made: &MadeSong, folder: &Path) -> io::Result<Option<(PathBuf, File)>> {
    let name = file_name(&made.name);
    let digest = Digest::of_bytes(&made.bytes);
    let mut path = folder.join(format!("{name}.kar"));
    let mut number = 1;
    loop {
        match File::create_new(&path) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if Digest::of_files(std::slice::from_ref(&path)).is_ok_and(|it| it == digest) {
                    return Ok(None);
                }
            }
            made => return made.map(|file| Some((path, file))),
        }
        number += 1;
        path = folder.join(format!("{name} {number}.kar"));
    }
}

/// A name that every system takes for a file in a folder. The one in a backup can be any text.
fn file_name(name: &str) -> String {
    let is_bad = |c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c);
    let mut name = name.replace(is_bad, " ");
    name.truncate(name.floor_char_boundary(LONGEST_FILE_NAME));
    let name = name.trim_matches([' ', '.']);
    // Windows keeps some short names for devices, also with an ending.
    let start = name.split('.').next().unwrap_or_default().trim_end();
    if is_device(start) {
        format!("Song {name}").trim_end().to_owned()
    } else {
        name.to_owned()
    }
}

fn is_device(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    let is_port = |kind| {
        let number = name.strip_prefix(kind);
        number.is_some_and(|number| number.chars().count() == 1)
    };
    ["", "CON", "PRN", "AUX", "NUL"].contains(&name.as_str()) || is_port("COM") || is_port("LPT")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_a_backup_is_a_file_in_the_folder_on_every_system() {
        let long = "ก".repeat(200);
        let names = [
            ("Moon", "Moon"),
            ("../../Moon", "Moon"),
            (r"C:\Moon\n?", "C  Moon n"),
            (".hidden. ", "hidden"),
            ("", "Song"),
            ("...", "Song"),
            ("con", "Song con"),
            ("Lpt1.x", "Song Lpt1.x"),
            ("com10", "com10"),
            ("Con te", "Con te"),
            (&long, &long[..198]),
        ];
        for (name, file) in names {
            assert_eq!(file_name(name), file, "{name}");
        }
    }

    #[test]
    fn a_backup_that_would_not_be_read_again_is_not_made() {
        let made = MadeSong {
            name: String::new(),
            bytes: vec![0; LONGEST as usize * 3 / 4],
        };
        let path = Digest::of_bytes(&made.bytes).waiting_path();
        let backup = Backup {
            kept: Kept {
                made_here: [path].into(),
                ..Kept::default()
            },
            made: vec![made],
            unread: 0,
        };
        let error = backup.to_bytes(Vec::new()).unwrap_err();
        assert!(matches!(error, BackupError::TooLarge));
    }

    #[test]
    fn a_file_may_have_100_mb_and_no_more() {
        let mut bytes = vec![b' '; LONGEST as usize];
        let open = |bytes: &[u8]| Backup::from_bytes(bytes, |_| true).unwrap_err();
        // Read to its end, and there is nothing in it.
        assert!(matches!(open(&bytes), BackupError::Broken));
        bytes.push(b' ');
        assert!(matches!(open(&bytes), BackupError::TooLarge));
    }
}
