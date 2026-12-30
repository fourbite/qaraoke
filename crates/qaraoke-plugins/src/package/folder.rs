//! Reads the folder that a package is made from.

use std::{
    fs::{self, DirEntry, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use super::{
    Unfit,
    files::{Files, check_name},
    text::shown,
};

/// Somebody can choose the wrong folder, such as all of their documents.
const MAX_FOLDERS: usize = 200;

pub fn read(folder: &Path) -> Result<Files, Unfit> {
    let mut files = Files::default();
    let mut to_do = vec![(folder.to_owned(), String::new())];
    let mut folders = 0;
    while let Some((folder, before)) = to_do.pop() {
        folders += 1;
        if folders > MAX_FOLDERS {
            return Err(Unfit::TooManyFiles);
        }
        for entry in fs::read_dir(folder).map_err(unreadable)? {
            to_do.extend(add(&entry.map_err(unreadable)?, &before, &mut files)?);
        }
    }
    Ok(files)
}

/// Takes one entry of a folder. One that is a folder itself is given back, with the start of the names in it.
fn add(
    entry: &DirEntry,
    before: &str,
    files: &mut Files,
) -> Result<Option<(PathBuf, String)>, Unfit> {
    let name = format!("{before}{}", entry.file_name().to_string_lossy());
    check_name(&name)?;
    // It says what a link is, and not where it leads.
    let kind = entry.file_type().map_err(unreadable)?;
    if kind.is_dir() {
        return Ok(Some((entry.path(), format!("{name}/"))));
    }
    if !kind.is_file() {
        return Err(Unfit::NoFile(shown(&name)));
    }
    files.add(&name, content(&entry.path(), files.room())?)?;
    Ok(None)
}

/// At most one byte more than there is room for, which is enough to refuse it.
pub fn content(file: &Path, room: usize) -> Result<Vec<u8>, Unfit> {
    let mut content = Vec::new();
    let file = File::open(file).map_err(unreadable)?;
    let mut file = file.take(room as u64 + 1);
    file.read_to_end(&mut content).map_err(unreadable)?;
    Ok(content)
}

fn unreadable(_: io::Error) -> Unfit {
    Unfit::Unreadable
}
