//! The files in the folder that a person syncs. Nothing here touches one that is not ours.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, Read, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use super::{
    file::{LONGEST, SyncTrouble, unpack},
    shared::Shared,
};

/// How long all files together have to be read. A service may load one from the cloud first, and without a network that
/// can go on for good.
const PATIENCE: Duration = Duration::from_secs(30);

/// The most files that are read. Each has a thread, so that one that never comes holds up none of the others.
const MOST_FILES: usize = 50;

/// The most bytes in all files together, unpacked. What is read of them is in memory at once.
const LONGEST_TOGETHER: u64 = 3 * LONGEST;

/// What a file in the folder is, by its name alone. The number is the one of a computer, or of a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// What a computer knows.
    Known(u32),
    /// Somebody deleted everything.
    Notice(u32),
    /// Such a file that is not finished, or one that the service set aside or has only in the cloud. It has names in it
    /// too.
    Other(u32),
}

impl Kind {
    /// `None` for a file that is not ours.
    fn of(name: &str) -> Option<Self> {
        // How iCloud Drive on older systems shows a file that is only in the cloud.
        let cloud = name.strip_prefix('.');
        let cloud = cloud.and_then(|name| name.strip_suffix(".icloud"));
        let rest = cloud.unwrap_or(name).strip_prefix("Qaraoke ")?;
        // A notice says all by its name, so one that is only in the cloud is as good.
        if let Some(rest) = rest.strip_prefix("deleted ") {
            return Some(Self::Notice(number(rest.strip_suffix(".sync")?)?));
        }
        let (id, end) = rest.split_at_checked(8)?;
        let id = number(id)?;
        if end == ".sync" && cloud.is_none() {
            return Some(Self::Known(id));
        }
        is_other(end).then_some(Self::Other(id))
    }
}

/// Whether this is behind the number of a computer in such a file, as in `Qaraoke 7f3a91c2 (conflicted copy).sync` and
/// `Qaraoke 7f3a91c2.sync-conflict-20261231.sync`.
fn is_other(end: &str) -> bool {
    !end.starts_with(char::is_alphanumeric) && (end.ends_with(".sync") || end.ends_with(UNFINISHED))
}

const UNFINISHED: &str = ".sync.part";

/// Whether this can be the number in a name. Without a letter in it, it could be a date that somebody wrote there.
pub(super) fn is_id(id: u32) -> bool {
    let text = format!("{id:08x}");
    text.contains(|sign: char| sign.is_ascii_alphabetic())
}

fn number(text: &str) -> Option<u32> {
    let is_digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    let is_number = text.len() == 8 && text.bytes().all(is_digit);
    let id = u32::from_str_radix(text, 16).ok();
    id.filter(|id| is_number && is_id(*id))
}

/// The files that are ours.
fn ours(folder: &Path) -> io::Result<Vec<(Kind, PathBuf)>> {
    let mut ours = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_name().to_str().and_then(Kind::of);
        ours.extend(kind.map(|kind| (kind, entry.path())));
    }
    Ok(ours)
}

/// What a look at the folder found.
#[derive(Debug, Default)]
pub struct SyncFound {
    /// What each computer knows, by its number.
    pub(super) computers: Vec<(u32, Shared)>,
    pub(super) notices: BTreeSet<u32>,
    /// Why some files were left alone.
    pub troubles: Vec<SyncTrouble>,
}

/// Reads the files of all computers. It can take half a minute, and the folder itself may never answer, so call it on a
/// thread that nobody waits for.
pub fn look(folder: &Path) -> io::Result<SyncFound> {
    look_for(folder, PATIENCE, read)
}

fn look_for(
    folder: &Path,
    patience: Duration,
    read: fn(&Path, &AtomicU64) -> Result<Vec<u8>, SyncTrouble>,
) -> io::Result<SyncFound> {
    let mut found = SyncFound::default();
    let known = sort_out(ours(folder)?, &mut found);
    let waits_for = known.len();
    let answers = read_all(known, read);
    // One after the other, because a file takes much more memory while it is read than it has bytes.
    let mut room = LONGEST_TOGETHER;
    let end = Instant::now() + patience;
    for _ in 0..waits_for {
        let left = end.saturating_duration_since(Instant::now());
        let answer = answers.recv_timeout(left);
        let (id, bytes) = answer.unwrap_or((0, Err(SyncTrouble::Away)));
        match bytes.and_then(|bytes| open(&bytes, &mut room)) {
            Ok(shared) => found.computers.push((id, shared)),
            Err(trouble) => found.troubles.push(trouble),
        }
    }
    // Whichever came first.
    found.computers.sort_by_key(|(id, _)| *id);
    Ok(found)
}

/// Gives the files to read, and notes what the names of the others say.
fn sort_out(ours: Vec<(Kind, PathBuf)>, found: &mut SyncFound) -> Vec<(u32, PathBuf)> {
    let mut known = Vec::new();
    for (kind, path) in ours {
        match kind {
            Kind::Notice(id) => _ = found.notices.insert(id),
            Kind::Known(id) => known.push((id, path)),
            Kind::Other(_) if path.extension().is_some_and(|end| end == "icloud") => {
                found.troubles.push(SyncTrouble::Away);
            }
            Kind::Other(_) => {}
        }
    }
    let too_many = known.len().saturating_sub(MOST_FILES);
    known.truncate(MOST_FILES);
    found.troubles.extend(vec![SyncTrouble::TooLarge; too_many]);
    known
}

type Answer = (u32, Result<Vec<u8>, SyncTrouble>);

/// Reads each file on a thread of its own.
fn read_all(
    files: Vec<(u32, PathBuf)>,
    read: fn(&Path, &AtomicU64) -> Result<Vec<u8>, SyncTrouble>,
) -> Receiver<Answer> {
    let (send, answers) = mpsc::channel();
    let room = Arc::new(AtomicU64::new(LONGEST_TOGETHER));
    for (id, path) in files {
        let (send, room) = (send.clone(), room.clone());
        thread::spawn(move || {
            let _ = send.send((id, read(&path, &room)));
        });
    }
    answers
}

fn open(bytes: &[u8], room: &mut u64) -> Result<Shared, SyncTrouble> {
    let text = unpack(bytes)?;
    let left = room.checked_sub(text.len() as u64);
    *room = left.ok_or(SyncTrouble::TooLarge)?;
    Shared::from_text(&text)
}

/// Takes the room for the file before it reads it, because all files are read at once.
fn read(path: &Path, room: &AtomicU64) -> Result<Vec<u8>, SyncTrouble> {
    let away = |_| SyncTrouble::Away;
    let about = fs::metadata(path).map_err(away)?;
    // Opening a pipe would wait for a writer that may never come.
    if !about.is_file() {
        return Err(SyncTrouble::Broken);
    }
    let length = about.len();
    let left = |room: u64| room.checked_sub(length);
    if length > LONGEST || room.try_update(Relaxed, Relaxed, left).is_err() {
        return Err(SyncTrouble::TooLarge);
    }
    let mut bytes = Vec::new();
    let file = File::open(path).map_err(away)?;
    // One that grows meanwhile is cut off, and then it is not whole.
    file.take(length).read_to_end(&mut bytes).map_err(away)?;
    Ok(bytes)
}

/// The notices that are there now. It opens no file.
fn notices(folder: &Path) -> io::Result<BTreeSet<u32>> {
    let ours = ours(folder)?.into_iter();
    let notices = ours.filter_map(|(kind, _)| match kind {
        Kind::Notice(id) => Some(id),
        _ => None,
    });
    Ok(notices.collect())
}

/// The files that nobody writes any more, by their folder and computer. Whoever changes something in a folder holds it. So
/// a slow write that was begun before somebody stopped or deleted everything never brings the names back after that.
static LEFT: Mutex<BTreeSet<(PathBuf, u32)>> = Mutex::new(BTreeSet::new());

fn left() -> MutexGuard<'static, BTreeSet<(PathBuf, u32)>> {
    LEFT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Writes the file of a computer under another name first, so that no service sends half of it. Does nothing when there is
/// a notice that is not known, or after [`remove`].
pub(super) fn write(
    folder: &Path,
    computer: u32,
    known: &BTreeSet<u32>,
    bytes: &[u8],
) -> io::Result<()> {
    let left = left();
    if left.contains(&(folder.to_owned(), computer)) || !notices(folder)?.is_subset(known) {
        return Ok(());
    }
    put(folder, &format!("Qaraoke {computer:08x}"), bytes)
}

fn put(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let unfinished = folder.join(format!("{name}{UNFINISHED}"));
    // Others may write in this folder too. A link under this name must not lead to another file.
    // When it cannot go, no new file can be made there.
    let _ = fs::remove_file(&unfinished);
    let written = File::create_new(&unfinished)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&unfinished, folder.join(format!("{name}.sync"))));
    if written.is_err() {
        let _ = fs::remove_file(&unfinished);
    }
    written
}

/// Deletes the file of one computer, and what a service made of it. This computer never writes it again: whoever begins
/// once more has another number.
///
/// Without any file of ours, it is an error: this can be the empty place of a drive that is away, or another drive, and the
/// file is still on the one that was there.
pub(super) fn remove(folder: &Path, computer: u32) -> io::Result<()> {
    let mut left = left();
    left.insert((folder.to_owned(), computer));
    if ours(folder)?.is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    remove_files(folder, computer)
}

/// The same for the file from before this computer was copied. The other one may still write it.
pub(super) fn leave(folder: &Path, computer: u32) -> io::Result<()> {
    let _left = left();
    remove_files(folder, computer)
}

fn remove_files(folder: &Path, computer: u32) -> io::Result<()> {
    remove_all(
        folder,
        |kind| matches!(kind, Kind::Known(id) | Kind::Other(id) if id == computer),
    )
}

/// Deletes the files of all computers. The notice goes in first, so that no other computer goes on when this ends in the
/// middle.
pub(super) fn delete_everything(folder: &Path, notice: u32, about: &[u8]) -> io::Result<()> {
    let _left = left();
    put(folder, &format!("Qaraoke deleted {notice:08x}"), about)?;
    remove_all(folder, |kind| kind != Kind::Notice(notice))
}

/// Goes on when one of them cannot be deleted, and says so at the end.
fn remove_all(folder: &Path, is_it: impl Fn(Kind) -> bool) -> io::Result<()> {
    let mut result = Ok(());
    for (_, path) in ours(folder)?.into_iter().filter(|(kind, _)| is_it(*kind)) {
        match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => result = Err(error),
            _ => {}
        }
    }
    result
}

#[cfg(test)]
mod tests;
