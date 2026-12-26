//! Finds and opens the files of a song.

use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use crate::{
    Encoding, Music, Problem, Song, SongError, kar, music,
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

impl SongFiles {
    /// Takes a `.kar` or `.mid` file, and looks for the other files of an NCN song.
    pub fn find(path: &Path) -> Result<Self, SongError> {
        let is = |kind| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(kind))
        };
        if is("kar") {
            return Ok(Self::Kar(path.to_owned()));
        }
        if !is("mid") {
            return Err(error(path, Problem::NotASong));
        }
        Ok(Self::Ncn {
            mid: path.to_owned(),
            lyr: find_part(path, "Lyrics", "lyr")
                .ok_or_else(|| error(path, Problem::NoLyricFile))?,
            cur: find_part(path, "Cursor", "cur")
                .ok_or_else(|| error(path, Problem::NoTimeFile))?,
        })
    }

    /// Reads the song. Without an encoding, it is detected.
    pub fn read(&self, encoding: Option<Encoding>) -> Result<Song, SongError> {
        match self {
            Self::Kar(path) => {
                let bytes = read_file(path, music::MAX_BYTES)?;
                kar::read(&bytes, encoding, &stem(path)).map_err(|problem| error(path, problem))
            }
            Self::Ncn { mid, lyr, cur } => {
                let music = Music::from_midi(&read_file(mid, music::MAX_BYTES)?)
                    .map_err(|midi| error(mid, Problem::Midi(midi)))?;
                let words = read_file(lyr, MAX_LYRIC_BYTES)?;
                let times = read_file(cur, MAX_TIME_BYTES)?;
                ncn::read(music, &words, &times, encoding, &stem(mid)).map_err(|problem| {
                    let is_in_times = problem == Problem::TimesCutOff;
                    error(if is_in_times { cur } else { lyr }, problem)
                })
            }
        }
    }
}

fn error(path: &Path, problem: Problem) -> SongError {
    SongError {
        path: path.to_owned(),
        problem,
    }
}

fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

fn read_file(path: &Path, limit: usize) -> Result<Vec<u8>, SongError> {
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

/// Looks beside the `.mid` file, then in the folder that is parallel to the nearest `Song` folder.
fn find_part(mid: &Path, folder: &str, extension: &str) -> Option<PathBuf> {
    let file = mid.with_extension(extension);
    let beside = (mid.parent()?, vec![file.file_name()?.to_owned()]);
    let places = [Some(beside), parallel(&file, folder)];
    let places = || places.iter().flatten();
    // Listing a folder for each of thousands of songs is slow, so the exact names go first.
    let exact = places().map(|(root, names)| names.iter().fold(root.to_path_buf(), join));
    exact
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| places().find_map(|(root, names)| find_in_any_case(root, names)))
}

fn join(folder: PathBuf, name: &OsString) -> PathBuf {
    folder.join(name)
}

/// For `Song/1/1001.lyr` and `Lyrics`: the folder that holds `Song`, and `Lyrics`, `1`, `1001.lyr`.
fn parallel<'a>(file: &'a Path, folder: &str) -> Option<(&'a Path, Vec<OsString>)> {
    let is_song = |path: &&Path| {
        path.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("song"))
    };
    let song = file.ancestors().skip(1).find(is_song)?;
    let inside = file.strip_prefix(song).ok()?;
    let names = std::iter::once(OsStr::new(folder)).chain(inside);
    Some((song.parent()?, names.map(OsStr::to_owned).collect()))
}

fn find_in_any_case(root: &Path, names: &[OsString]) -> Option<PathBuf> {
    let found = names.iter().try_fold(root.to_path_buf(), |folder, name| {
        let exact = folder.join(name);
        if exact.exists() {
            return Some(exact);
        }
        // The path of a file in the current folder has an empty parent.
        let listed = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            &folder
        };
        let names = fs::read_dir(listed).ok()?.flatten().map(|e| e.file_name());
        Some(folder.join(match_name(names, name)?))
    })?;
    found.is_file().then_some(found)
}

/// Always gives the same one when names differ only in case.
fn match_name(names: impl Iterator<Item = OsString>, wanted: &OsStr) -> Option<OsString> {
    let lower = |name: &OsStr| name.to_string_lossy().to_lowercase();
    let wanted = lower(wanted);
    names.filter(|name| lower(name) == wanted).min()
}

#[cfg(test)]
mod tests;
