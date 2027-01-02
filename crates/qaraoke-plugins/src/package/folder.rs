//! Reads the folder that a package is made from.

use std::{
    fs::{self, DirEntry, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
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
    walk(folder, |entry, name| {
        if !entry.file_type().map_err(unreadable)?.is_file() {
            return Err(Unfit::NoFile(shown(name)));
        }
        files.add(name, content(&entry.path(), files.room())?)
    })?;
    Ok(files)
}

/// A file with its size and the time of its last change.
pub type Stamp = (String, u64, Option<SystemTime>);

/// What changes when somebody saves one of the files. It reads none of them, so it can be asked all the time.
pub fn stamps(folder: &Path) -> Result<Vec<Stamp>, Unfit> {
    let mut stamps = Vec::new();
    walk(folder, |entry, name| {
        let about = entry.metadata().map_err(unreadable)?;
        stamps.push((name.to_owned(), about.len(), about.modified().ok()));
        Ok(())
    })?;
    stamps.sort();
    Ok(stamps)
}

/// Hands over everything in a folder that is no folder itself, with its name in the package.
fn walk(
    folder: &Path,
    mut each: impl FnMut(&DirEntry, &str) -> Result<(), Unfit>,
) -> Result<(), Unfit> {
    let mut to_do = vec![(folder.to_owned(), String::new())];
    let mut folders = 0;
    while let Some((folder, before)) = to_do.pop() {
        folders += 1;
        if folders > MAX_FOLDERS {
            return Err(Unfit::TooManyFiles);
        }
        for entry in fs::read_dir(folder).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            to_do.extend(step(&entry, &before, &mut each)?);
        }
    }
    Ok(())
}

/// Takes one entry of a folder. One that is a folder itself is given back, with the start of the names in it.
fn step(
    entry: &DirEntry,
    before: &str,
    each: &mut impl FnMut(&DirEntry, &str) -> Result<(), Unfit>,
) -> Result<Option<(PathBuf, String)>, Unfit> {
    let own = entry.file_name();
    let own = own.to_string_lossy();
    if stays_out(&own) {
        return Ok(None);
    }
    let name = format!("{before}{own}");
    check_name(&name)?;
    // It says what a link is, and not where it leads.
    if entry.file_type().map_err(unreadable)?.is_dir() {
        return Ok(Some((entry.path(), format!("{name}/"))));
    }
    each(entry, &name)?;
    Ok(None)
}

/// Whether this is only for the one who makes the package, or for the system, which writes such files into any folder.
fn stays_out(name: &str) -> bool {
    let name = name.to_lowercase();
    let is_of_system = matches!(name.as_str(), "thumbs.db" | "desktop.ini");
    is_of_system || name.starts_with('.') || [".md", ".d.ts"].iter().any(|end| name.ends_with(end))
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
