//! Finds and opens the files of a song.

use std::{
    collections::{HashMap, hash_map::Entry},
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use crate::{
    Encoding, Music, Part, Problem, Song, SongError, kar, music,
    ncn::{self, MAX_TIME_BYTES},
    song::MAX_LYRIC_BYTES,
};

/// The files that make one song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SongFiles {
    Kar(PathBuf),
    Ncn {
        mid: PathBuf,
        lyr: PathBuf,
        cur: PathBuf,
    },
}

/// What is in the files of one song, wherever it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SongBytes {
    Kar(Vec<u8>),
    Ncn {
        mid: Vec<u8>,
        lyr: Vec<u8>,
        cur: Vec<u8>,
    },
}

/// Finds the files of many songs, and lists each folder only once for all of them.
///
/// It does not see a file that comes later, so make a new one to look again.
#[derive(Default)]
pub struct SongFinder {
    folders: HashMap<PathBuf, Names>,
}

impl SongFinder {
    /// Takes a `.kar` or `.mid` file, and looks for the other files of an NCN song.
    pub fn find(&mut self, path: &Path) -> Result<SongFiles, SongError> {
        let is = |kind| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(kind))
        };
        if is("kar") {
            return Ok(SongFiles::Kar(path.to_owned()));
        }
        if !is("mid") {
            return Err(error(path, Problem::NotASong));
        }
        let mut part = |part, folder, extension| match self.find_part(path, folder, extension) {
            Ok(Some(found)) => Ok(found),
            Ok(None) => Err(error(path, Problem::Missing(part))),
            Err(failed) => Err(error(path, Problem::Unreadable(failed.kind()))),
        };
        Ok(SongFiles::Ncn {
            mid: path.to_owned(),
            lyr: part(Part::Words, "Lyrics", "lyr")?,
            cur: part(Part::Times, "Cursor", "cur")?,
        })
    }

    /// Looks for the file with the same name and this ending in the same folder. Case means nothing in both.
    pub fn beside(&mut self, path: &Path, ending: &str) -> Result<Option<PathBuf>, SongError> {
        let file = path.with_extension(ending);
        let (Some(folder), Some(name)) = (path.parent(), file.file_name()) else {
            return Ok(None);
        };
        self.find_in_any_case(folder, &[name.to_owned()])
            .map_err(|failed| error(path, Problem::Unreadable(failed.kind())))
    }

    /// Looks beside the `.mid` file, then in the folder that is parallel to the nearest `Song` folder.
    ///
    /// A folder that cannot be listed is an error, so that a drive that goes away for a moment does
    /// not look like a song without its words.
    fn find_part(
        &mut self,
        mid: &Path,
        folder: &str,
        extension: &str,
    ) -> io::Result<Option<PathBuf>> {
        let file = mid.with_extension(extension);
        let (Some(root), Some(name)) = (mid.parent(), file.file_name()) else {
            return Ok(None);
        };
        let beside = root.join(name);
        let parallel = parallel(&file, folder);
        let exact = parallel
            .iter()
            .map(|(root, names)| root.join(names.iter().collect::<PathBuf>()));
        // Most names are exactly right, and then no folder has to be listed.
        if let Some(path) = std::iter::once(beside).chain(exact).find(|p| p.is_file()) {
            return Ok(Some(path));
        }
        if let Some(path) = self.find_in_any_case(root, &[name.to_owned()])? {
            return Ok(Some(path));
        }
        let Some((root, names)) = parallel else {
            return Ok(None);
        };
        match self.find_in_any_case(root, &names) {
            // A collection does not need to have parallel folders.
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            found => found,
        }
    }

    fn find_in_any_case(&mut self, root: &Path, names: &[OsString]) -> io::Result<Option<PathBuf>> {
        let mut path = root.to_path_buf();
        for name in names {
            let exact = path.join(name);
            path = if exact.exists() {
                exact
            } else if let Some(name) = self.names_in(&path)?.get(name) {
                path.join(name)
            } else {
                return Ok(None);
            };
        }
        Ok(path.is_file().then_some(path))
    }

    /// A list that failed is not kept, because the drive may be back for the next song.
    fn names_in(&mut self, folder: &Path) -> io::Result<&Names> {
        match self.folders.entry(folder.to_owned()) {
            Entry::Occupied(names) => Ok(names.into_mut()),
            Entry::Vacant(place) => Ok(place.insert(list(folder)?)),
        }
    }
}

fn list(folder: &Path) -> io::Result<Names> {
    // A file in the current folder has an empty path as its parent.
    let is_current = folder.as_os_str().is_empty();
    let folder = if is_current { Path::new(".") } else { folder };
    let entries = fs::read_dir(folder)?;
    entries.map(|entry| Ok(entry?.file_name())).collect()
}

/// The names in a folder, by their form in lower case.
///
/// One that is not valid text is left out. Case means nothing in it, and a lossy conversion would make
/// different names the same.
struct Names(HashMap<String, OsString>);

impl Names {
    fn get(&self, wanted: &OsStr) -> Option<&OsString> {
        self.0.get(&wanted.to_str()?.to_lowercase())
    }
}

impl FromIterator<OsString> for Names {
    /// Always keeps the same one when names differ only in case.
    fn from_iter<T: IntoIterator<Item = OsString>>(names: T) -> Self {
        let mut by_lower: HashMap<String, OsString> = HashMap::new();
        for name in names {
            let Some(lower) = name.to_str().map(str::to_lowercase) else {
                continue;
            };
            let kept = by_lower.entry(lower).or_insert_with(|| name.clone());
            if name < *kept {
                *kept = name;
            }
        }
        Self(by_lower)
    }
}

impl SongFiles {
    /// Finds the files of one song. For many, use one [`SongFinder`].
    pub fn find(path: &Path) -> Result<Self, SongError> {
        SongFinder::default().find(path)
    }

    /// Reads the song. Without an encoding, it is detected.
    pub fn read(&self, encoding: Option<Encoding>) -> Result<Song, SongError> {
        let first = match self {
            Self::Kar(path) | Self::Ncn { mid: path, .. } => path,
        };
        let song = self.bytes()?.read(encoding, first);
        song.map_err(|problem| error(self.part_with(problem), problem))
    }

    fn bytes(&self) -> Result<SongBytes, SongError> {
        Ok(match self {
            Self::Kar(path) => SongBytes::Kar(read_file(path, music::MAX_BYTES)?),
            Self::Ncn { mid, lyr, cur } => SongBytes::Ncn {
                mid: read_file(mid, music::MAX_BYTES)?,
                lyr: read_file(lyr, MAX_LYRIC_BYTES)?,
                cur: read_file(cur, MAX_TIME_BYTES)?,
            },
        })
    }

    /// The file that has this problem.
    fn part_with(&self, problem: Problem) -> &Path {
        match (self, problem) {
            (Self::Kar(path), _) | (Self::Ncn { mid: path, .. }, Problem::Midi(_)) => path,
            (Self::Ncn { cur, .. }, Problem::CutOff(Part::Times) | Problem::WordsAfterMusic) => cur,
            (Self::Ncn { lyr, .. }, _) => lyr,
        }
    }
}

impl SongBytes {
    /// Reads the song, with every check that there is. The name of `file` is the title when the song does not
    /// say one, and the code of an NCN song. Nothing is read from there. Without an encoding, it is detected.
    pub fn read(&self, encoding: Option<Encoding>, file: &Path) -> Result<Song, Problem> {
        let name = &stem(file);
        let fits = |bytes: &[u8], limit| {
            let fits = bytes.len() <= limit;
            fits.then_some(()).ok_or(Problem::TooLarge)
        };
        match self {
            Self::Kar(bytes) => {
                fits(bytes, music::MAX_BYTES)?;
                kar::read(bytes, encoding, name)
            }
            Self::Ncn { mid, lyr, cur } => {
                fits(mid, music::MAX_BYTES)?;
                fits(lyr, MAX_LYRIC_BYTES)?;
                fits(cur, MAX_TIME_BYTES)?;
                let music = Music::from_midi(mid).map_err(Problem::Midi)?;
                ncn::read(music, lyr, cur, encoding, name)
            }
        }
    }
}

impl Music {
    /// Reads the music of a `.mid` or `.kar` file, whether it has words or not.
    pub fn open(path: &Path) -> Result<Self, SongError> {
        Self::from_midi(&read_file(path, music::MAX_BYTES)?)
            .map_err(|midi| error(path, Problem::Midi(midi)))
    }
}

pub(crate) fn error(path: &Path, problem: Problem) -> SongError {
    SongError {
        path: path.to_owned(),
        problem,
    }
}

pub(crate) fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

/// Reads a file of a song that is in another kind of file, of at most this many bytes and as large as a `.kar`.
pub fn read_part(path: &Path, limit: usize) -> Result<Vec<u8>, SongError> {
    read_file(path, limit.min(music::MAX_BYTES))
}

pub(crate) fn read_file(path: &Path, limit: usize) -> Result<Vec<u8>, SongError> {
    let read = || -> io::Result<Vec<u8>> {
        // Opening a pipe would wait for a writer that may never come.
        if !fs::metadata(path)?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut bytes = Vec::new();
        let limit = limit as u64 + 1;
        File::open(path)?.take(limit).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let bytes = read().map_err(|e| error(path, Problem::Unreadable(e.kind())))?;
    if bytes.len() > limit {
        return Err(error(path, Problem::TooLarge));
    }
    Ok(bytes)
}

/// For `Song/1/1001.lyr` and `Lyrics`: the folder that holds `Song`, and `Lyrics`, `1`, `1001.lyr`.
fn parallel<'a>(file: &'a Path, folder: &str) -> Option<(&'a Path, Vec<OsString>)> {
    let is_song = |path: &&Path| {
        path.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("song"))
    };
    let song = file.ancestors().find(is_song)?;
    let inside = file.strip_prefix(song).ok()?;
    let names = std::iter::once(OsStr::new(folder)).chain(inside);
    Some((song.parent()?, names.map(OsStr::to_owned).collect()))
}

#[cfg(test)]
mod tests;
