//! Everything that somebody chose, sang and made here, in one file for another computer.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use qaraoke_song::{Catcher, SongFiles, catch};
use serde::{Deserialize, Serialize};

use crate::{
    digest::Digest,
    kept::{Files, Kept, Origin, Tuned},
    night::SungSong,
    scan,
    song::SongSettings,
    store::{OpenError, Store},
};

/// Goes up when an older Qaraoke would read the file wrongly.
const FORMAT: u32 = 1;

/// The most bytes in a file. All of it is in memory at once.
const LONGEST: u64 = 100_000_000;

/// The most bytes in the paths of the whole history, which has one for each entry. A song from another computer takes
/// 71, so this is enough for 30 years with 10 songs each day.
const LONGEST_HISTORY: u64 = 8_000_000;

/// The end of the year 9999, in seconds since 1970. Later times, and ones before 1970, are no times of a song.
pub(crate) const LAST_TIME: i64 = 253_402_300_799;

/// The most letters in the name of a singer.
const LONGEST_NAME: usize = 100;

/// The most bytes in a path, in the value of a setting and in the name of an encoding.
pub(crate) const LONGEST_TEXT: usize = 4096;

/// In bytes. Linux takes 255 with a number and the ending, and a Thai letter has three.
const LONGEST_FILE_NAME: usize = 200;

/// Why there is no backup, or why it changed nothing.
#[derive(Debug)]
pub enum BackupError {
    /// It is no backup, or a part of it is missing or wrong.
    Broken,
    /// A newer Qaraoke made it.
    Newer,
    /// It is more than one backup can hold, alone or together with what is here.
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
    /// Songs that were made here and that could not be read.
    pub unread: usize,
    /// Songs that nobody could look into. Another computer cannot find them.
    pub unknown: usize,
}

/// What a library has for a backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    /// Every song under its identity, see [`Files::identity`]. No settings in it are newer than those of another computer.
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
    /// From 1 to 100, when there is one.
    score: Option<u8>,
    /// The SHA-256 by which other computers know the entry. The song may have been edited since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    known_as: Option<String>,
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
        for sung in &mut kept.history {
            sung.song = files.sung(sung);
        }
        let mut made = Vec::new();
        let mut unread = 0;
        for path in std::mem::take(&mut kept.made_here) {
            // One that does not open would make the whole backup useless on the other computer.
            let Some(bytes) = read(&path).ok().filter(|_| is_song(&path)) else {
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
        for tuned in kept.song_settings.values_mut() {
            tuned.origin = Origin::FromBefore;
        }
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
            settings: (self.kept.song_settings.get(*path)).map(|tuned| tuned.settings.clone()),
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
            score: song.score,
            known_as: song.song.as_ref().map(|song| song.as_str().to_owned()),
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
        written.check(goes_along)
    }

    /// Puts it together with the library in the data folder of the app, which must be closed. The songs go into the
    /// folder `songs`. When something fails, everything is as before. `goes_along` is the one for the next backup: when
    /// all of it together would not go into one any more, nothing comes in.
    pub fn bring_back(
        self,
        data: &Path,
        songs: &Path,
        goes_along: impl Fn(&str) -> bool,
    ) -> Result<(), BackupError> {
        let mut store = Store::open_sound(data)?;
        let (here, files) = (store.kept()?, store.files()?);
        let known = files.here.iter().map(|path| files.identity(path));
        let known: HashSet<_> = known.collect();
        let is_new =
            |made: &MadeSong| !known.contains(&Digest::of_bytes(&made.bytes).waiting_path());
        let new: Vec<_> = self.made.into_iter().filter(is_new).collect();
        let folder = (!new.is_empty()).then(|| crate::library::tidy(songs));

        let kept = here.put_together(self.kept, &files);
        let new = Self::new(kept.clone(), files, goes_along).takes_in(new)?;
        let written = NewFiles::write(&new, songs)?;
        store.replace_kept(&kept, folder.as_deref())?;
        written.stay();
        Ok(())
    }

    /// Gives the songs back when they fit into this backup. Their files are not written yet, so nobody could read them.
    fn takes_in(mut self, new: Vec<MadeSong>) -> Result<Vec<MadeSong>, BackupError> {
        let songs = new.iter();
        let songs = songs.map(|made| Digest::of_bytes(&made.bytes).waiting_path());
        self.kept.made_here.extend(songs);
        let own = self.made.len();
        self.made.extend(new);
        self.to_bytes(Vec::new())?;
        Ok(self.made.split_off(own))
    }
}

impl Written {
    fn check(self, goes_along: impl Fn(&str) -> bool) -> Result<Backup, BackupError> {
        let mut kept = Kept {
            settings: self.settings,
            ..Kept::default()
        };
        kept.settings.retain(|name, _| goes_along(name));
        if !are_short(&kept.settings, &self.songs) {
            return Err(BackupError::Broken);
        }
        kept.history = history(self.history, &self.songs)?;
        let names = self.names.into_iter();
        kept.singers = names.map(|(name, at)| (short(&name), time(at))).collect();
        let mut made = Vec::new();
        for song in self.songs {
            if song.favourite {
                kept.favourites.insert(song.song.clone());
            }
            if let Some(settings) = song.settings {
                let origin = Origin::FromBefore;
                let tuned = Tuned { settings, origin };
                kept.song_settings.insert(song.song.clone(), tuned);
            }
            if let Some(file) = song.made_here {
                let bytes = BASE64_STANDARD.decode(file.base64);
                let bytes = bytes.map_err(|_| BackupError::Broken)?;
                if Digest::of_bytes(&bytes).waiting_path() != song.song {
                    return Err(BackupError::Broken);
                }
                let name = file.name;
                made.push(MadeSong { name, bytes });
                kept.made_here.insert(song.song);
            }
        }
        Ok(Backup {
            kept,
            made,
            unread: 0,
        })
    }
}

/// Whether no text is longer than anybody needs.
fn are_short(settings: &BTreeMap<String, String>, songs: &[WrittenSong]) -> bool {
    let paths = songs.iter().map(|song| song.song.as_os_str().len());
    let encodings = songs
        .iter()
        .filter_map(|song| song.settings.as_ref()?.encoding.as_ref());
    let texts = settings.values().chain(encodings).map(String::len);
    paths.chain(texts).all(|length| length <= LONGEST_TEXT)
}

/// The history with the path of its song in each entry. The file has each path only once, so a small one could ask for
/// any amount of memory.
fn history(history: Vec<WrittenSung>, songs: &[WrittenSong]) -> Result<Vec<SungSong>, BackupError> {
    let path = |sung: &WrittenSung| Some(&songs.get(sung.song)?.song);
    let length = |sung| Some(path(sung)?.as_os_str().len() as u64);
    let lengths: Option<u64> = history.iter().map(length).sum();
    if lengths.ok_or(BackupError::Broken)? > LONGEST_HISTORY {
        return Err(BackupError::TooLarge);
    }
    let entry = |sung: WrittenSung| {
        let song = match &sung.known_as {
            Some(text) => Some(Digest::from_text(text)?),
            None => None,
        };
        Some(SungSong {
            id: 0,
            path: path(&sung)?.clone(),
            singer: sung.singer.as_deref().map(short),
            at: time(sung.at),
            seconds: sung.seconds,
            score: sung.score.filter(|score| (1..=100).contains(score)),
            song,
        })
    };
    let entries: Option<_> = history.into_iter().map(entry).collect();
    entries.ok_or(BackupError::Broken)
}

/// Without signs that nobody sees. Spaces of every kind are for [`Spellings`](crate::singers::Spellings).
pub(crate) fn short(name: &str) -> String {
    let is_seen = |c: &char| !c.is_control() || c.is_whitespace();
    name.chars().filter(is_seen).take(LONGEST_NAME).collect()
}

pub(crate) fn time(at: i64) -> i64 {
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

/// Whether this file opens as a song. A mistake in the reader must not end the app, and least of all while the library
/// is closed.
fn is_song(path: &Path) -> bool {
    let song = SongFiles::Kar(path.to_owned());
    catch(Catcher::Background, || song.read(None)).is_some_and(|song| song.is_ok())
}

/// The songs of a backup that are written so far. They go away again unless everything worked.
#[derive(Default)]
struct NewFiles {
    paths: Vec<PathBuf>,
    /// What is in the songs of the folder, also in the ones from a time before, when no scan came in between.
    there: HashSet<Digest>,
    /// The last one that was put behind a name. It only goes up, so many songs with one name do not try the same
    /// names again and again.
    number: usize,
}

impl NewFiles {
    fn write(songs: &[MadeSong], folder: &Path) -> Result<Self, BackupError> {
        let mut written = Self::default();
        if !songs.is_empty() {
            written.begin(folder)?;
        }
        for made in songs {
            written.add(made, folder)?;
        }
        Ok(written)
    }

    fn begin(&mut self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        for (path, ..) in scan::list(folder, |_| ())? {
            self.there.extend(Digest::of_files(&[path]));
        }
        self.number = 1;
        Ok(())
    }

    fn add(&mut self, made: &MadeSong, folder: &Path) -> Result<(), BackupError> {
        if !self.there.insert(Digest::of_bytes(&made.bytes)) {
            return Ok(());
        }
        let (path, mut file) = self.create(&file_name(&made.name), folder)?;
        self.paths.push(path.clone());
        file.write_all(&made.bytes)?;
        is_song(&path).then_some(()).ok_or(BackupError::Broken)
    }

    /// Makes a file with a name that is free.
    fn create(&mut self, name: &str, folder: &Path) -> io::Result<(PathBuf, File)> {
        let mut path = folder.join(format!("{name}.kar"));
        loop {
            match File::create_new(&path) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                made => return made.map(|file| (path, file)),
            }
            self.number += 1;
            path = folder.join(format!("{name} {}.kar", self.number));
        }
    }

    fn stay(mut self) {
        self.paths.clear();
    }
}

impl Drop for NewFiles {
    fn drop(&mut self) {
        for path in &self.paths {
            let _ = fs::remove_file(path);
        }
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
