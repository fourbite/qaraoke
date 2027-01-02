//! Looks for songs in a folder, and at what changed since the last time.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    fmt::Write,
    fs::{self, DirEntry},
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

use qaraoke_song::{Catcher, catch};

use crate::{
    digest::Digest,
    song::{ReadError, SongReader},
    store::{Content, Scanned},
    watch::SETTLED,
};

/// The reason for a file whose name is not Unicode. It could not be kept under its path.
const UNREADABLE_NAME: &str = "name";
/// The reason for a file on which the reader panics.
const PANIC: &str = "panic";
/// How the fingerprint of a file starts that a helper read, or could not. No encoding starts like this, so a fingerprint
/// without one is as it always was.
const BY: &str = "by ";
/// How the fingerprint of a file ends that is there but could not be read. It is never the one of a file that was read, so
/// the next scan tries again.
pub(crate) const UNREAD: &str = "\nunread";
/// A wait has this many parts. Between them, single songs are read, and the scan can be stopped.
const PAUSES: u32 = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Folder(PathBuf),
    /// A folder in which a look saw a change. Nobody asked for this scan, so it says nothing.
    Changes(PathBuf),
    /// One song that must be read again.
    Song(PathBuf),
}

impl Target {
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::Folder(folder) | Self::Changes(folder) => Some(folder),
            Self::Song(_) => None,
        }
    }
}

pub(crate) struct Task {
    pub target: Target,
    /// Other folders of the library. A scan leaves the ones inside its own folder to theirs.
    pub others: Vec<PathBuf>,
    /// What the last scan found in this folder.
    pub known: HashMap<PathBuf, Known>,
    /// The encodings that the user chose.
    pub encodings: HashMap<PathBuf, String>,
    /// Files that may still be written to. Their songs are left as they are.
    pub unsettled: HashSet<PathBuf>,
    pub stop: Arc<AtomicBool>,
    pub between: Between,
}

/// Single songs that somebody waits for while a folder is scanned. They go between two of its files.
#[derive(Clone, Default)]
pub(crate) struct Between(Arc<Mutex<VecDeque<Task>>>);

impl Between {
    pub fn add(&self, task: Task) {
        self.lock().push_back(task);
    }

    pub fn take(&self) -> Option<Task> {
        self.lock().pop_front()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<Task>> {
        // Nothing is left half done where it is locked.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Task {
    fn encoding(&self, path: &Path) -> Option<&str> {
        self.encodings.get(path).map(String::as_str)
    }

    /// Whether one of the files of a song may still be written to.
    fn is_unsettled(&self, path: &Path, files: &[PathBuf]) -> bool {
        let mut files = files.iter().map(PathBuf::as_path).chain([path]);
        files.any(|file| self.unsettled.contains(file))
    }
}

pub(crate) struct Known {
    pub fingerprint: String,
    pub is_song: bool,
    pub is_available: bool,
}

#[derive(Debug)]
pub(crate) enum Finding {
    /// Something new or changed.
    Changed {
        scanned: Scanned,
        /// What is in the files. `None` when they could not be read.
        digest: Option<Digest>,
        is_new_song: bool,
    },
    /// As it was.
    Same {
        path: PathBuf,
        is_song: bool,
        was_available: bool,
    },
    /// Nothing can be said about it now, so it stays as it is. It may still be written to. With its path when the scan
    /// saw that by itself: it could not be read, and is not as it was a moment ago.
    Left(Option<PathBuf>),
    /// Out of reach for now. With a fingerprint, there is a file that cannot be read, such as one that is only in the cloud. It
    /// can have another song by now.
    Unavailable(PathBuf, Option<String>),
    /// No longer there.
    Gone(Vec<PathBuf>),
    /// About a single song that went between the files of a folder.
    Single(Box<Finding>),
    /// The scan ended. Always the last one.
    Done,
}

/// Tells what it finds, one file at a time.
pub(crate) fn scan(
    task: &mut Task,
    reader: &dyn SongReader,
    pause: &dyn Fn(Duration),
    tell: &mut dyn FnMut(Finding),
) {
    start(reader);
    match &task.target {
        Target::Song(path) => check(path, task, reader).into_iter().for_each(&mut *tell),
        Target::Folder(folder) | Target::Changes(folder) => {
            scan_folder(folder.clone(), task, reader, pause, tell);
        }
    }
    tell(Finding::Done);
}

fn start(reader: &dyn SongReader) {
    let _ = ask(|| {
        reader.scan_starts();
        Ok(())
    });
}

fn scan_between(task: &mut Task, reader: &dyn SongReader, tell: &mut dyn FnMut(Finding)) {
    while let Some(single) = task.between.take() {
        // What the reader remembers about the folders may be older than this song.
        start(reader);
        if let Target::Song(path) = &single.target
            && let Some(finding) = check(path, &single, reader)
        {
            tell(Finding::Single(Box::new(finding)));
        }
        // Somebody may have chosen another one for this song, and the folder has it once more.
        task.encodings = single.encodings;
    }
}

fn scan_folder(
    folder: PathBuf,
    task: &mut Task,
    reader: &dyn SongReader,
    pause: &dyn Fn(Duration),
    tell: &mut dyn FnMut(Finding),
) {
    let Some(mut walk) = walk(folder, task, reader, tell) else {
        return;
    };
    let failed = std::mem::take(&mut walk.failed);
    if !failed.is_empty() {
        if !wait(task, reader, pause, tell) {
            return;
        }
        // It may remember a folder without a file that is there now.
        start(reader);
        for one in failed {
            tell(one.judge(task, reader));
        }
    }
    tell_missing(walk, task, tell);
}

/// What a scan saw in a folder.
#[derive(Default)]
struct Walk {
    seen: HashSet<PathBuf>,
    listed: Vec<PathBuf>,
    unlisted: Vec<PathBuf>,
    failed: Vec<Failed>,
}

/// A file that could not be read. It may be damaged, or not finished.
struct Failed {
    path: PathBuf,
    /// Of the time before it was read, or right after when it could not even be opened.
    fingerprint: Option<String>,
    finding: Finding,
}

impl Walk {
    /// Tells what was found, or keeps it back when the file could not be read.
    fn take(
        &mut self,
        path: PathBuf,
        finding: Finding,
        task: &Task,
        reader: &dyn SongReader,
        tell: &mut dyn FnMut(Finding),
    ) {
        self.seen.insert(path.clone());
        let text = match &finding {
            Finding::Changed { scanned, .. } if matches!(scanned.content, Content::Skipped(_)) => {
                &scanned.fingerprint
            }
            // A known song. To those who share, this says that another one may be there by now.
            Finding::Unavailable(_, Some(unread)) => unread,
            _ => return tell(finding),
        };
        let text = text.strip_suffix(UNREAD).unwrap_or(text);
        let before = Some(text.to_owned()).filter(|text| !text.is_empty());
        self.failed.push(Failed {
            fingerprint: before.or_else(|| fingerprint_now(&path, task, reader)),
            path,
            finding,
        });
    }
}

impl Failed {
    fn judge(self, task: &Task, reader: &dyn SongReader) -> Finding {
        if fingerprint_now(&self.path, task, reader) == self.fingerprint {
            self.finding
        } else {
            Finding::Left(Some(self.path))
        }
    }
}

/// Lets so much time pass that a file which is still written to changes. Gives `false` when the scan was stopped.
fn wait(
    task: &mut Task,
    reader: &dyn SongReader,
    pause: &dyn Fn(Duration),
    tell: &mut dyn FnMut(Finding),
) -> bool {
    (0..PAUSES).all(|_| {
        pause(SETTLED / PAUSES);
        scan_between(task, reader, tell);
        !task.stop.load(Ordering::Relaxed)
    })
}

/// Tells about all files but the ones that could not be read. Gives `None` when the scan was stopped.
fn walk(
    folder: PathBuf,
    task: &mut Task,
    reader: &dyn SongReader,
    tell: &mut dyn FnMut(Finding),
) -> Option<Walk> {
    let mut walk = Walk::default();
    let mut folders = vec![folder];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = list(&folder, |_| ()) else {
            walk.unlisted.push(folder);
            continue;
        };
        for (path, is_folder, ()) in entries {
            scan_between(task, reader, tell);
            if task.stop.load(Ordering::Relaxed) {
                return None;
            }
            if is_folder {
                if !task.others.contains(&path) {
                    folders.push(path);
                }
            } else if let Some(finding) = check(&path, task, reader) {
                walk.take(path, finding, task, reader, tell);
            }
        }
        walk.listed.push(folder);
    }
    Some(walk)
}

/// Tells about the files that were there at the last scan and were not seen now.
fn tell_missing(walk: Walk, task: &Task, tell: &mut dyn FnMut(Finding)) {
    let Walk {
        seen,
        listed,
        mut unlisted,
        ..
    } = walk;
    // A drive that went away meanwhile may have given a list that only looked complete.
    unlisted.extend(listed.into_iter().filter(|folder| !is_reachable(folder)));
    let unseen = task.known.keys().filter(|path| !seen.contains(*path));
    let (unavailable, gone): (Vec<_>, Vec<_>) = unseen
        .cloned()
        .partition(|path| unlisted.iter().any(|folder| path.starts_with(folder)));
    unavailable
        .into_iter()
        .for_each(|path| tell(Finding::Unavailable(path, None)));
    // The interface draws the list again for whatever it is told.
    if !gone.is_empty() {
        tell(Finding::Gone(gone));
    }
}

/// The files and folders in a folder, by name, each with whether it is a folder and what more is asked
/// about it. One that cannot be listed to its end is an error, so
/// that a drive that goes away does not look like a folder with fewer songs.
pub(crate) fn list<T>(
    folder: &Path,
    more: impl Fn(&DirEntry) -> T,
) -> io::Result<Vec<(PathBuf, bool, T)>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        // macOS keeps details of a file in a second one with this start, on drives of other systems.
        if !entry.file_name().to_string_lossy().starts_with("._") {
            // A link to a folder counts as a file, so a link back up does not go round.
            entries.push((entry.path(), entry.file_type()?.is_dir(), more(&entry)));
        }
    }
    entries.sort_by(|(one, ..), (other, ..)| one.cmp(other));
    Ok(entries)
}

fn is_reachable(path: &Path) -> bool {
    fs::metadata(path).is_ok()
}

/// Asks the reader. One bad file must not end the thread that all scans run on.
fn ask<T>(question: impl FnOnce() -> Result<T, ReadError>) -> Result<T, ReadError> {
    // The panic hook of the app has already logged the place in the code.
    catch(Catcher::Background, question).unwrap_or_else(|| Err(ReadError::Broken(PANIC.to_owned())))
}

/// Gives `None` when no song starts at this path.
fn check(path: &Path, task: &Task, reader: &dyn SongReader) -> Option<Finding> {
    let Some(files) = ask(|| reader.files(path).transpose()).transpose() else {
        return no_song(path, task.known.get(path)?);
    };
    if task.is_unsettled(path, files.as_deref().unwrap_or_default()) {
        return Some(Finding::Left(None));
    }
    if path.to_str().is_none() {
        let reason = UNREADABLE_NAME.to_owned();
        let path = PathBuf::from(path.to_string_lossy().into_owned());
        return Some(changed(path, Read::skipped(reason), task));
    }
    let result = files.and_then(|files| read_if_changed(path, &files, task, reader));
    Some(found(path.to_owned(), result, task))
}

/// What it means for a song, or for what may be one, that its files gave this.
fn found(path: PathBuf, result: Result<Option<Read>, ReadError>, task: &Task) -> Finding {
    let known = task.known.get(&path);
    let is_song = known.is_some_and(|known| known.is_song);
    match result {
        Ok(None) => Finding::Same {
            path,
            is_song,
            was_available: known.is_some_and(|known| known.is_available),
        },
        Err(ReadError::Cancelled) => Finding::Left(None),
        Err(error) if is_away(&path, is_song, &error) => Finding::Unavailable(path, None),
        Ok(Some(read)) if is_song && read.fingerprint.ends_with(UNREAD) => {
            Finding::Unavailable(path, Some(read.fingerprint))
        }
        Ok(Some(read)) => changed(path, read, task),
        Err(ReadError::Unreadable(reason) | ReadError::Broken(reason)) => {
            changed(path, Read::skipped(reason), task)
        }
    }
}

/// Whether a file that was not read may be fine, with its drive gone. Without its first file nothing can be said about a
/// song.
fn is_away(path: &Path, is_song: bool, error: &ReadError) -> bool {
    !is_reachable(path) || (is_song && matches!(error, ReadError::Unreadable(_)))
}

/// For a file that was something before.
fn no_song(path: &Path, known: &Known) -> Option<Finding> {
    // Its other files may be missing only because the drive went away.
    if !is_reachable(path) {
        return Some(Finding::Unavailable(path.to_owned(), None));
    }
    // Writing each of thousands of songs again and again would take long.
    had_helper(&known.fingerprint).then(|| match known.is_available {
        true => Finding::Unavailable(path.to_owned(), None),
        false => Finding::Left(None),
    })
}

/// Whether a helper read the file with this fingerprint, or could not.
pub(crate) fn had_helper(fingerprint: &str) -> bool {
    fingerprint.starts_with(BY)
}

/// What a look at the files of a song gave.
struct Read {
    fingerprint: String,
    content: Content,
    digest: Option<Digest>,
}

impl Read {
    /// Without a fingerprint, the next scan tries again.
    fn skipped(reason: String) -> Self {
        Self {
            fingerprint: String::new(),
            content: Content::Skipped(reason),
            digest: None,
        }
    }
}

/// Gives `None` when nothing changed since the last scan.
fn read_if_changed(
    path: &Path,
    files: &[PathBuf],
    task: &Task,
    reader: &dyn SongReader,
) -> Result<Option<Read>, ReadError> {
    let encoding = task.encoding(path);
    let unreadable = |error: io::Error| ReadError::Unreadable(error.to_string());
    let helper = reader.helper(path);
    let fingerprint = fingerprint(files, helper.as_deref(), encoding).map_err(unreadable)?;
    let known = task.known.get(path);
    if known.is_some_and(|known| known.fingerprint == fingerprint) {
        return Ok(None);
    }
    let read = ask(|| reader.read(path, helper.as_deref(), encoding)).and_then(|details| {
        let digest = Digest::of_files(files).map_err(unreadable)?;
        Ok((Content::Song(details), Some(digest)))
    });
    let (content, digest) = match read {
        Ok(read) => read,
        Err(ReadError::Unreadable(reason)) if is_reachable(path) => {
            return Ok(Some(Read {
                fingerprint: fingerprint + UNREAD,
                ..Read::skipped(reason)
            }));
        }
        // With a file out of reach, the reader could not know. The next scan tries again.
        Err(ReadError::Broken(reason)) if files.iter().all(|file| is_reachable(file)) => {
            // The encoding that makes it a song may be waiting for it.
            (Content::Skipped(reason), Digest::of_files(files).ok())
        }
        Err(error) => return Err(error),
    };
    Ok(Some(Read {
        fingerprint,
        content,
        digest,
    }))
}

fn changed(path: PathBuf, read: Read, task: &Task) -> Finding {
    let was_song = task.known.get(&path).is_some_and(|known| known.is_song);
    Finding::Changed {
        is_new_song: !was_song && matches!(read.content, Content::Song(_)),
        digest: read.digest,
        scanned: Scanned {
            path,
            fingerprint: read.fingerprint,
            is_available: true,
            content: read.content,
        },
    }
}

/// The fingerprint that a song would get now, or `None` when its files are out of reach. One that lacks a file has that
/// of its first.
fn fingerprint_now(path: &Path, task: &Task, reader: &dyn SongReader) -> Option<String> {
    let files = ask(|| reader.files(path).transpose()).transpose()?;
    let files = files.unwrap_or_else(|_| vec![path.to_owned()]);
    fingerprint(&files, reader.helper(path).as_deref(), task.encoding(path)).ok()
}

/// Differs when a song must be read again. It is taken before the song is read, so a change during the
/// read is seen by the next scan.
fn fingerprint(
    files: &[PathBuf],
    helper: Option<&str>,
    encoding: Option<&str>,
) -> io::Result<String> {
    let helper = helper.map(|helper| format!("{BY}{helper}\t"));
    let mut text = helper.unwrap_or_default() + encoding.unwrap_or_default();
    for path in files {
        let file = fs::metadata(path)?;
        let time = file.modified()?;
        let (sign, time) = match time.duration_since(UNIX_EPOCH) {
            Ok(after) => ('+', after),
            Err(before) => ('-', before.duration()),
        };
        let (path, size, time) = (path.display(), file.len(), time.as_nanos());
        let _ = write!(text, "\n{path}\t{size}\t{sign}{time}");
    }
    Ok(text)
}

/// The size and the time of each file in a fingerprint. They stay when a file only gets another name.
pub(crate) fn sizes_and_times(fingerprint: &str) -> Vec<(&str, &str)> {
    let files = fingerprint.lines().skip(1);
    let parts = files.filter_map(|file| {
        let mut parts = file.rsplitn(3, '\t');
        let (time, size) = (parts.next()?, parts.next()?);
        parts.next().map(|_| (size, time))
    });
    parts.collect()
}

// Only Unix lets a test make a name that is not Unicode from bytes, or move a folder that is being
// listed.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::song::SongDetails;

    /// A reader for which every path is a song without files.
    struct AnyPath;

    impl SongReader for AnyPath {
        fn files(&self, _: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
            Some(Ok(Vec::new()))
        }

        fn read(
            &self,
            _: &Path,
            _: Option<&str>,
            _: Option<&str>,
        ) -> Result<SongDetails, ReadError> {
            unreachable!("the name is checked first")
        }
    }

    #[test]
    fn a_fingerprint_says_how_the_files_look_from_outside_whatever_their_names_are() {
        let size_and_time = [("4", "+12"), ("8", "-3")];
        for (start, names, end) in [
            ("", ["/a.song", "/a.words"], ""),
            ("utf-8", ["/with\ta tab.song", "/b.words"], UNREAD),
        ] {
            let [song, words] = names;
            let text = format!("{start}\n{song}\t4\t+12\n{words}\t8\t-3{end}");
            assert_eq!(sizes_and_times(&text), size_and_time);
        }
        assert!(sizes_and_times("").is_empty());
    }

    /// A reader that finds the file gone in the middle of it.
    struct Vanishing;

    impl SongReader for Vanishing {
        fn files(&self, path: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
            Some(Ok(vec![path.to_owned()]))
        }

        fn read(
            &self,
            path: &Path,
            _: Option<&str>,
            _: Option<&str>,
        ) -> Result<SongDetails, ReadError> {
            fs::remove_file(path).unwrap();
            Err(ReadError::Unreadable("gone".to_owned()))
        }
    }

    #[test]
    fn a_file_that_goes_away_while_it_is_read_is_no_file_that_cannot_be_read() {
        let name = format!("qaraoke-vanishing-{}.kar", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::write(&path, "a song").unwrap();
        let mut task = Task {
            target: Target::Song(path.clone()),
            others: Vec::new(),
            known: HashMap::new(),
            encodings: HashMap::new(),
            unsettled: HashSet::new(),
            stop: Arc::default(),
            between: Between::default(),
        };
        let mut findings = Vec::new();
        scan(&mut task, &Vanishing, &|_| {}, &mut |finding| {
            findings.push(finding)
        });
        let is_it =
            |finding: &Finding| matches!(finding, Finding::Unavailable(one, None) if *one == path);
        assert!(is_it(&findings[0]), "{findings:?}");
    }

    #[test]
    fn a_name_that_is_not_unicode_is_skipped() {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

        let path = PathBuf::from(OsStr::from_bytes(b"/songs/\xC3.kar"));
        // Most readers need nobody, and do not have to say so.
        assert_eq!(AnyPath.helper(&path), None);
        let mut task = Task {
            target: Target::Song(path),
            others: Vec::new(),
            known: HashMap::new(),
            encodings: HashMap::new(),
            unsettled: HashSet::new(),
            stop: Arc::default(),
            between: Between::default(),
        };
        let mut findings = Vec::new();
        scan(&mut task, &AnyPath, &|_| {}, &mut |finding| {
            findings.push(finding)
        });
        let [Finding::Changed { scanned, .. }, Finding::Done] = &findings[..] else {
            panic!("{findings:?}");
        };
        assert_eq!(scanned.path, Path::new("/songs/\u{FFFD}.kar"));
        assert_eq!(scanned.content, Content::Skipped("name".to_owned()));
    }

    /// A reader with a song whose second file is gone when it is looked at.
    struct LostFile;

    impl SongReader for LostFile {
        fn files(&self, path: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
            Some(Ok(vec![path.to_owned(), path.join("none")]))
        }

        fn read(
            &self,
            _: &Path,
            _: Option<&str>,
            _: Option<&str>,
        ) -> Result<SongDetails, ReadError> {
            unreachable!("its files are looked at first")
        }
    }

    #[test]
    fn a_song_whose_files_cannot_be_looked_at_is_tried_again() {
        let path = std::env::current_exe().unwrap();
        let mut task = Task {
            target: Target::Song(path),
            others: Vec::new(),
            known: HashMap::new(),
            encodings: HashMap::new(),
            unsettled: HashSet::new(),
            stop: Arc::default(),
            between: Between::default(),
        };
        let mut findings = Vec::new();
        scan(&mut task, &LostFile, &|_| {}, &mut |finding| {
            findings.push(finding)
        });
        let [
            Finding::Changed {
                scanned, digest, ..
            },
            Finding::Done,
        ] = &findings[..]
        else {
            panic!("{findings:?}");
        };
        assert!(matches!(scanned.content, Content::Skipped(_)));
        // Without them, the next scan reads it again.
        assert_eq!((scanned.fingerprint.as_str(), digest), ("", &None));
    }

    /// A reader that finds no song, because the drive goes away when it looks.
    struct LooseDrive {
        folder: PathBuf,
        away: PathBuf,
    }

    impl SongReader for LooseDrive {
        fn files(&self, _: &Path) -> Option<Result<Vec<PathBuf>, ReadError>> {
            fs::rename(&self.folder, &self.away).unwrap();
            None
        }

        fn read(
            &self,
            _: &Path,
            _: Option<&str>,
            _: Option<&str>,
        ) -> Result<SongDetails, ReadError> {
            unreachable!("there is no song")
        }
    }

    #[test]
    fn a_song_stays_when_the_drive_is_back_before_the_scan_ends() {
        let name = format!("qaraoke-scan-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let (folder, away) = (root.join("songs"), root.join("away"));
        fs::create_dir_all(&folder).unwrap();
        let song = folder.join("1.kar");
        fs::write(&song, "").unwrap();
        let known = Known {
            fingerprint: String::new(),
            is_song: true,
            is_available: true,
        };
        let mut task = Task {
            target: Target::Folder(folder.clone()),
            others: Vec::new(),
            known: HashMap::from([(song.clone(), known)]),
            encodings: HashMap::new(),
            unsettled: HashSet::new(),
            stop: Arc::default(),
            between: Between::default(),
        };
        let reader = LooseDrive {
            folder: folder.clone(),
            away: away.clone(),
        };

        let mut unavailable = Vec::new();
        let mut gone = Vec::new();
        scan(&mut task, &reader, &|_| {}, &mut |finding| match finding {
            Finding::Unavailable(path, _) => {
                fs::rename(&away, &folder).unwrap();
                unavailable.push(path);
            }
            Finding::Gone(paths) => gone.extend(paths),
            _ => {}
        });
        fs::remove_dir_all(root).unwrap();
        assert_eq!(unavailable, [song]);
        assert_eq!(gone, Vec::<PathBuf>::new());
    }
}
