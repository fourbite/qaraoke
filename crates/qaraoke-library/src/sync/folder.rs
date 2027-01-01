//! The files in the folder that a person syncs. Nothing here touches one that is not ours.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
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

/// How long the folder has to answer: for its list and all files together, or for one change. A service may load a file
/// from the cloud first, and without a network that can go on for good, as it can with a drive on the network.
pub(super) const PATIENCE: Duration = Duration::from_secs(30);

/// The most files that are read. Each has a thread, so that one that never comes holds up none of the others.
pub(super) const MOST_FILES: usize = 50;

/// The most bytes in all files together, unpacked. What is read of them is in memory at once, and there are as many bytes
/// again for files that are [`SMALL`].
const LONGEST_TOGETHER: u64 = 3 * LONGEST;

/// A file with so many bytes is always read, so that large ones cannot take its room. Ten years with 10 songs each day
/// are less.
const SMALL: u64 = LONGEST_TOGETHER / MOST_FILES as u64;

/// What a file in the folder is, by its name alone. The number is the one of a computer, or of a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// What a computer knows.
    Known(u32),
    /// Somebody deleted everything.
    Notice(u32),
    /// The same, but the service has it only in the cloud.
    Away(u32),
    /// Such a file that is not finished, or one that the service set aside. It has names in it too.
    Other(u32),
}

impl Kind {
    /// `None` for a file that is not ours.
    fn of(name: &str) -> Option<Self> {
        let name = &in_one_case(name);
        // How iCloud Drive on older systems shows a file that is only in the cloud.
        let cloud = name.strip_prefix('.');
        let cloud = cloud.and_then(|name| name.strip_suffix(".icloud"));
        let rest = cloud.unwrap_or(name).strip_prefix("qaraoke ")?;
        // A notice says all by its name, so one that is only in the cloud is as good.
        if let Some(rest) = rest.strip_prefix("deleted ") {
            return Some(Self::Notice(number(rest.strip_suffix(".sync")?)?));
        }
        let (id, end) = rest.split_at_checked(8)?;
        let id = number(id)?;
        if end == ".sync" {
            return Some(cloud.map_or(Self::Known(id), |_| Self::Away(id)));
        }
        is_other(end).then_some(Self::Other(id))
    }
}

/// macOS and Windows take two names for one when only the case is not the same, and our file gets the name that somebody
/// put there first. The way over the capital letters also finds the signs that macOS takes for one of ours, such as `ſ`.
fn in_one_case(name: &str) -> String {
    name.to_uppercase().to_lowercase()
}

/// The name of the file of a computer, without its end.
fn name_of(computer: u32) -> String {
    format!("Qaraoke {computer:08x}")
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

/// Does this on a thread of its own, and gives up waiting for it when the folder does not answer. Nothing can end the
/// work, so it goes on and is still done when the folder answers later.
pub(super) fn in_time<T: Send + 'static>(
    patience: Duration,
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    let (send, done) = mpsc::channel();
    thread::spawn(move || send.send(work()));
    let done = done.recv_timeout(patience);
    done.unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

type Ours = Vec<(Kind, PathBuf)>;

/// The files that are ours.
fn ours(folder: &Path) -> io::Result<Ours> {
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
    /// What each computer knows, by its number. The ones that were good before come first, and have the first claim to the
    /// room.
    pub(super) computers: Vec<(u32, Shared)>,
    /// The numbers of all files that it tried to read.
    pub(super) tried: BTreeSet<u32>,
    pub(super) notices: BTreeSet<u32>,
    /// Why some files were left alone.
    pub troubles: Vec<SyncTrouble>,
}

/// Reads the files of all computers. It can take half a minute, so call it on a thread that nobody waits for.
/// A folder that does not answer by then is an error.
///
/// The files that were [good before](crate::Library::good_files) are read first, so that whoever can write in the folder
/// cannot crowd them out.
pub fn look(folder: &Path, good: &[u32]) -> io::Result<SyncFound> {
    look_for(folder, good, PATIENCE, ours, read)
}

fn look_for(
    folder: &Path,
    good: &[u32],
    patience: Duration,
    list: fn(&Path) -> io::Result<Ours>,
    read: fn(&Path, &AtomicU64) -> Result<Vec<u8>, SyncTrouble>,
) -> io::Result<SyncFound> {
    let mut found = SyncFound::default();
    let end = Instant::now() + patience;
    let folder = folder.to_owned();
    let ours = in_time(patience, move || list(&folder))?;
    let known = sort_out(ours, good, &mut found);
    let ids: Vec<_> = known.iter().map(|(id, _)| *id).collect();
    found.tried.extend(&ids);
    let answers = read_all(known, read);
    let mut files = BTreeMap::new();
    for _ in &ids {
        let left = end.saturating_duration_since(Instant::now());
        files.extend(answers.recv_timeout(left));
    }
    // One after the other, because a file takes much more memory while it is read than it has bytes.
    let mut room = LONGEST_TOGETHER;
    for id in ids {
        let bytes = files.remove(&id).unwrap_or(Err(SyncTrouble::Away));
        match bytes.and_then(|bytes| open(&bytes, &mut room)) {
            Ok(shared) => found.computers.push((id, shared)),
            Err(trouble) => found.troubles.push(trouble),
        }
    }
    Ok(found)
}

/// Gives the files to read, the ones that were good before in front, and notes what the names of the others say.
fn sort_out(ours: Ours, good: &[u32], found: &mut SyncFound) -> Vec<(u32, PathBuf)> {
    let mut known = BTreeMap::new();
    for (kind, path) in ours {
        match kind {
            Kind::Notice(id) => _ = found.notices.insert(id),
            // Where capital letters make two files, somebody could take all places with the ways to write one number.
            Kind::Known(id) if path.ends_with(format!("{}.sync", name_of(id))) => {
                known.insert(id, path);
            }
            Kind::Known(id) => _ = known.entry(id).or_insert(path),
            Kind::Away(_) => found.troubles.push(SyncTrouble::Away),
            Kind::Other(_) => {}
        }
    }
    let mut known: Vec<_> = known.into_iter().collect();
    let place = |id| good.iter().position(|one| *one == id);
    known.sort_by_key(|(id, _)| place(*id).unwrap_or(usize::MAX));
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

/// Takes the room for a file that is not small before it reads it, because all files are read at once.
fn read(path: &Path, room: &AtomicU64) -> Result<Vec<u8>, SyncTrouble> {
    let away = |_| SyncTrouble::Away;
    let about = fs::metadata(path).map_err(away)?;
    // Opening a pipe would wait for a writer that may never come.
    if !about.is_file() {
        return Err(SyncTrouble::Broken);
    }
    let length = about.len();
    let left = |room: u64| room.checked_sub(length);
    let has_room = || length <= SMALL || room.try_update(Relaxed, Relaxed, left).is_ok();
    if length > LONGEST || !has_room() {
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

/// The computers that left one folder. Nobody writes their files any more.
type Left = Arc<Mutex<BTreeSet<u32>>>;

/// By their folder, so that one that never answers holds up no other. This is never held while a folder is asked. Two paths
/// to one folder are two here, because only the folder itself could tell. Each computer keeps to the one that it was given.
static LEFT: Mutex<BTreeMap<PathBuf, Left>> = Mutex::new(BTreeMap::new());

/// Changes something in a folder while nobody else does. So a slow write that was begun before somebody stopped or
/// deleted everything never brings the names back after that.
fn alone<T>(folder: &Path, change: impl FnOnce(&mut BTreeSet<u32>) -> T) -> T {
    let mut all = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
    let left = all.entry(folder.to_owned()).or_default().clone();
    drop(all);
    change(&mut left.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Writes the file of a computer under another name first, so that no service sends half of it. Does nothing when there is
/// a notice that is not known, or after [`remove`].
pub(super) fn write(
    folder: &Path,
    computer: u32,
    known: &BTreeSet<u32>,
    bytes: &[u8],
) -> io::Result<()> {
    alone(folder, |left| {
        if left.contains(&computer) || !notices(folder)?.is_subset(known) {
            return Ok(());
        }
        put(folder, &name_of(computer), bytes)
    })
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
    alone(folder, |left| {
        left.insert(computer);
        if ours(folder)?.is_empty() {
            return Err(io::ErrorKind::NotFound.into());
        }
        remove_files(folder, computer)
    })
}

/// The same for the file from before this computer was copied. The other one may still write it.
pub(super) fn leave(folder: &Path, computer: u32) -> io::Result<()> {
    alone(folder, |_| remove_files(folder, computer))
}

fn remove_files(folder: &Path, computer: u32) -> io::Result<()> {
    remove_all(
        folder,
        |kind| matches!(kind, Kind::Known(id) | Kind::Away(id) | Kind::Other(id) if id == computer),
    )
}

/// Deletes the files of all computers. The notice goes in first, so that no other computer goes on when this ends in the
/// middle.
pub(super) fn delete_everything(folder: &Path, notice: u32, about: &[u8]) -> io::Result<()> {
    alone(folder, |_| {
        put(folder, &format!("Qaraoke deleted {notice:08x}"), about)?;
        remove_all(folder, |kind| kind != Kind::Notice(notice))
    })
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
