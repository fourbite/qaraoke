//! Files that somebody asked for, in the place that they chose.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// Where people look for such a file first: this folder in their own, or that when there is none.
pub fn home_folder(name: &str) -> PathBuf {
    let home = env::home_dir().unwrap_or_default();
    let folder = home.join(name);
    if folder.is_dir() { folder } else { home }
}

/// A file without an ending does not open with a double click. One that is there already was not asked about, so
/// it is left alone.
pub fn with_ending(file: PathBuf, ending: &str) -> PathBuf {
    let named = file.with_extension(ending);
    if file.extension().is_none() && !named.exists() {
        named
    } else {
        file
    }
}

/// Puts a file there as a whole. The one that somebody replaces stays when that does not work.
pub fn write(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = file.as_os_str().to_owned();
    name.push(".qaraoke");
    let unfinished = PathBuf::from(name);
    let written = fs::write(&unfinished, bytes).and_then(|()| fs::rename(&unfinished, file));
    if written.is_err() {
        let _ = fs::remove_file(&unfinished);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_not_there_is_not_offered() {
        let home = env::home_dir().unwrap();
        assert_eq!(home_folder("no such folder of Qaraoke"), home);
        // Every home has itself.
        assert_eq!(home_folder("."), home.join("."));
    }
}
