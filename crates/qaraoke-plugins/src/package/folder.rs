//! Reads the folder that a package is made from.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use super::{
    Unfit,
    files::{Files, check_name},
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
            let entry = entry.map_err(unreadable)?;
            let name = format!("{before}{}", entry.file_name().to_string_lossy());
            check_name(&name)?;
            // It says what a link is, and not where it leads.
            let kind = entry.file_type().map_err(unreadable)?;
            if kind.is_dir() {
                to_do.push((entry.path(), format!("{name}/")));
            } else if kind.is_file() {
                let content = content(&entry.path(), files.room())?;
                files.add(&name, content)?;
            } else {
                return Err(Unfit::NoFile(name));
            }
        }
    }
    Ok(files)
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
