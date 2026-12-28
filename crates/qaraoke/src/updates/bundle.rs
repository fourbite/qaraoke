//! The app inside a package of Velopack for macOS. A package is a zip file in which every link is a file with an
//! ending of its own, so a signature is only right after the links are made again.

use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

/// A link to `target` is a file with this ending that says `target`.
const LINK: &str = ".__symlink";

/// Unpacks a package into `folder`, and when `is_right` says so about the app in it, makes another one of only that.
/// The updater takes every folder in every `lib` for the app, so nothing else may stay.
pub fn repack(
    file: &Path,
    folder: &Path,
    to: &Path,
    is_right: impl Fn(&Path) -> bool,
) -> io::Result<()> {
    let app = folder.join("lib/app");
    unpack(file, folder)?;
    keep_only(folder, "lib")?;
    keep_only(&folder.join("lib"), "app")?;
    make_links(&app)?;
    if !is_right(&app) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Outside of the app there is only what the app says about itself.
    let about = app.join("Contents/Resources/sq.version");
    fs::copy(about, folder.join("dev.fourbite.qaraoke.nuspec"))?;
    pack(folder, to)
}

/// Leaves only the folder with this name. A link is no folder, so none of them leads out of here.
fn keep_only(folder: &Path, name: &str) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            fs::remove_file(entry.path())?;
        } else if entry.file_name() != name {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

/// Everything in a folder that is not a folder, without following a link.
fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let is_folder = entry.file_type()?.is_dir();
            let list = if is_folder { &mut folders } else { &mut files };
            list.push(entry.path());
        }
    }
    Ok(files)
}

fn make_links(app: &Path) -> io::Result<()> {
    let files = files(app)?;
    if files.iter().any(|file| file.is_symlink()) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for file in files {
        let link = file.to_str().and_then(|file| file.strip_suffix(LINK));
        if let Some(link) = link {
            symlink(fs::read_to_string(&file)?, link)?;
            fs::remove_file(&file)?;
        }
    }
    Ok(())
}

/// Makes a package of what is in a folder. Its links are files then.
pub fn pack(folder: &Path, to: &Path) -> io::Result<()> {
    for link in files(folder)? {
        if link.is_symlink() {
            let target = fs::read_link(&link)?;
            fs::remove_file(&link)?;
            let mut file = link.into_os_string();
            file.push(LINK);
            let mut file = File::create_new(file)?;
            file.write_all(target.as_os_str().as_encoded_bytes())?;
        }
    }
    let only_files = ["--norsrc", "--noextattr", "--noqtn", "--noacl"];
    ditto(&[&["-c", "-k"][..], &only_files].concat(), folder, to)
}

pub fn unpack(file: &Path, folder: &Path) -> io::Result<()> {
    ditto(&["-x", "-k"], file, folder)
}

/// It comes with macOS.
fn ditto(how: &[&str], from: &Path, to: &Path) -> io::Result<()> {
    let mut ditto = Command::new("/usr/bin/ditto");
    let ended = ditto.args(how).args([from, to]).output()?;
    if ended.status.success() {
        Ok(())
    } else {
        Err(io::Error::other("ditto"))
    }
}
