//! Looks at folders again and again, to see when songs come, change or go.
//!
//! It only says that a scan is needed. A system can tell about changes by itself, but not for every
//! drive, and each system in its own way.

use std::{
    collections::{HashMap, HashSet},
    fs::DirEntry,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use crate::scan::list;

/// A file that did not change for this long is not being copied any more.
pub(crate) const SETTLED: Duration = Duration::from_secs(2);

/// The size and time of a file that was there before are read this often. They take several times as long as
/// the names, and songs come and go more often than they change.
const CHANGES: Duration = Duration::from_secs(60);

/// Hears what a look found, on another thread.
type Tell = Arc<dyn Fn(Looked) + Send + Sync>;

/// The folders that are looked at. Each has a thread of its own, because a network drive can hold one
/// for minutes.
pub(crate) struct Watches {
    folders: HashMap<PathBuf, Watched>,
    tell: Tell,
}

struct Watched {
    looks: Sender<Look>,
    is_looking: bool,
    /// The next look is for a folder that rests too.
    ends_rest: bool,
    unsettled: HashSet<PathBuf>,
    /// Files that a scan left since the last look began.
    caught: HashSet<PathBuf>,
}

struct Look {
    now: Instant,
    ends_rest: bool,
    /// Every folder of the library. The ones inside this one are looked at by themselves.
    folders: Vec<PathBuf>,
    /// Files that a scan left because they were still written to.
    caught: HashSet<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Looked {
    pub folder: PathBuf,
    pub needs_scan: bool,
    /// Whether the folder can be listed, when that is not as it was.
    pub is_available: Option<bool>,
    /// Files that may still be written to.
    pub unsettled: HashSet<PathBuf>,
}

impl Watches {
    pub fn new(tell: impl Fn(Looked) + Send + Sync + 'static) -> Self {
        Self {
            folders: HashMap::new(),
            tell: Arc::new(tell),
        }
    }

    /// Starts a look at each folder, unless the one before still goes on.
    pub fn look(&mut self, folders: &[PathBuf], now: Instant, ends_rest: bool) {
        for folder in folders {
            let watched = self.watched(folder);
            watched.ends_rest |= ends_rest;
            if !watched.is_looking {
                let ends_rest = std::mem::take(&mut watched.ends_rest);
                let folders = folders.to_vec();
                let look = Look {
                    now,
                    ends_rest,
                    folders,
                    caught: std::mem::take(&mut watched.caught),
                };
                watched.is_looking = watched.looks.send(look).is_ok();
            }
        }
    }

    /// Keeps which files may still be written to, and gives the rest back unless the folder was removed.
    pub fn take(&mut self, mut looked: Looked) -> Option<Looked> {
        let watched = self.folders.get_mut(&looked.folder)?;
        watched.is_looking = false;
        watched.unsettled = std::mem::take(&mut looked.unsettled);
        // This look began too early to know about them.
        watched.unsettled.extend(watched.caught.iter().cloned());
        Some(looked)
    }

    /// A scan saw that this file is still written to, and left it. The next look reads all sizes, because the looks may
    /// know the file only as it was before.
    pub fn caught(&mut self, folder: &Path, file: PathBuf) {
        let watched = self.watched(folder);
        watched.ends_rest = true;
        watched.unsettled.insert(file.clone());
        watched.caught.insert(file);
    }

    fn watched(&mut self, folder: &Path) -> &mut Watched {
        let watched = self.folders.entry(folder.to_owned());
        watched.or_insert_with(|| Watched::new(folder, &self.tell))
    }

    /// Its thread ends after the look that it may be at.
    pub fn forget(&mut self, folder: &Path) {
        self.folders.remove(folder);
    }

    pub fn is_looking(&self) -> bool {
        self.folders.values().any(|watched| watched.is_looking)
    }

    /// The files in a folder that may still be written to.
    pub fn unsettled(&self, folder: &Path) -> HashSet<PathBuf> {
        let watched = self.folders.get(folder);
        watched.map_or_else(HashSet::new, |watched| watched.unsettled.clone())
    }
}

impl Watched {
    fn new(folder: &Path, tell: &Tell) -> Self {
        let (looks, look_list) = mpsc::channel::<Look>();
        let mut watch = Watch::new(folder.to_owned());
        let tell = tell.clone();
        thread::spawn(move || {
            for look in look_list {
                tell(watch.look(&look));
            }
        });
        Self {
            looks,
            is_looking: false,
            ends_rest: false,
            unsettled: HashSet::new(),
            caught: HashSet::new(),
        }
    }
}

/// What is known about one folder from the looks at it.
struct Watch {
    folder: PathBuf,
    is_available: bool,
    /// `None` until it could be listed once.
    picture: Option<Picture>,
    rests_until: Option<Instant>,
    /// When the sizes and times of all files are read again.
    changes_at: Option<Instant>,
}

#[derive(Default)]
struct Picture {
    files: HashMap<PathBuf, Seen>,
    /// Folders that could not be listed. What was in them before is still in the files.
    unlisted: HashSet<PathBuf>,
}

/// The size of a file and when it was changed, if the drive says so.
type Stamp = Option<(u64, Option<SystemTime>)>;

struct Seen {
    stamp: Stamp,
    since: Instant,
    /// It is new or changed, and no scan was asked for since.
    is_unsettled: bool,
}

impl Watch {
    fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            is_available: true,
            picture: None,
            rests_until: None,
            changes_at: None,
        }
    }

    fn look(&mut self, look: &Look) -> Looked {
        let was_available = self.is_available;
        let rests = self.rests_until.is_some_and(|until| look.now < until);
        let needs_scan = (look.ends_rest || !rests) && self.list(look);
        let unsettled = self.unsettled();
        if !unsettled.is_empty() {
            self.rests_until = None;
        }
        // To the looks it may be whole since before it was caught, or a link that stays the same. Then nothing else asks.
        let is_left = look.caught.iter().any(|file| !unsettled.contains(file));
        Looked {
            folder: self.folder.clone(),
            needs_scan: needs_scan || is_left,
            is_available: (self.is_available != was_available).then_some(self.is_available),
            unsettled,
        }
    }

    fn unsettled(&self) -> HashSet<PathBuf> {
        let files = self.picture.iter().flat_map(|picture| &picture.files);
        let unsettled = files.filter(|(_, seen)| seen.is_unsettled);
        unsettled.map(|(path, _)| path.clone()).collect()
    }

    /// Gives whether something is not as it was the last time.
    fn list(&mut self, look: &Look) -> bool {
        let start = Instant::now();
        let reads_all = look.ends_rest || self.changes_at.is_none_or(|at| look.now >= at);
        if reads_all {
            self.changes_at = Some(look.now + CHANGES);
        }
        let known = self.picture.as_ref().map(|picture| &picture.files);
        let is_settled = |path: &PathBuf| {
            let seen = known.and_then(|files| files.get(path));
            seen.is_some_and(|seen| !seen.is_unsettled)
        };
        let read = |entry: &DirEntry| {
            let must_read = reads_all || !is_settled(&entry.path());
            must_read.then(|| stamp(entry))
        };
        let (files, unlisted) = files_in(&self.folder, &look.folders, read);
        let took = start.elapsed();
        self.rests_until = Some(look.now + rest(took));
        self.is_available = !unlisted.contains(&self.folder);
        if let Some(picture) = &mut self.picture {
            return picture.change(files, unlisted, look.now, took);
        }
        // The songs of a folder that is away are known from the last time the app ran, so its files are
        // not new when it comes back.
        if !self.is_available {
            return false;
        }
        let seen = |stamp: Option<Stamp>| Seen {
            stamp: stamp.flatten(),
            since: look.now,
            is_unsettled: false,
        };
        let files = files.into_iter().map(|(path, stamp)| (path, seen(stamp)));
        self.picture = Some(Picture {
            files: files.collect(),
            unlisted,
        });
        // A scan before this may have missed a file or caught it half copied.
        true
    }
}

impl Picture {
    /// Takes in what a look found that began at this time. A file without a stamp is as it was. Gives whether a scan would find something.
    fn change(
        &mut self,
        files: HashMap<PathBuf, Option<Stamp>>,
        unlisted: HashSet<PathBuf>,
        now: Instant,
        took: Duration,
    ) -> bool {
        let mut needs_scan = unlisted != self.unlisted;
        let mut before = std::mem::take(&mut self.files);
        for (path, stamp) in files {
            let same = before.remove(&path);
            let same = same.filter(|seen| stamp.is_none_or(|stamp| seen.stamp == stamp));
            let mut seen = same.unwrap_or(Seen {
                stamp: stamp.flatten(),
                // It was seen between the start and the end of the look.
                since: now + took,
                is_unsettled: true,
            });
            if seen.is_unsettled && now.saturating_duration_since(seen.since) >= SETTLED {
                seen.is_unsettled = false;
                needs_scan = true;
            }
            self.files.insert(path, seen);
        }
        for (path, seen) in before {
            if unlisted.iter().any(|folder| path.starts_with(folder)) {
                self.files.insert(path, seen);
            } else {
                needs_scan = true;
            }
        }
        self.unlisted = unlisted;
        needs_scan
    }
}

/// How long a folder is left alone after a look that took this long, so that a slow drive is not busy
/// with us all the time.
fn rest(took: Duration) -> Duration {
    4 * took
}

/// Every file in a folder and the folders in it, without the other folders of the library, and the
/// folders that could not be listed.
fn files_in<T>(
    folder: &Path,
    others: &[PathBuf],
    read: impl Fn(&DirEntry) -> T,
) -> (HashMap<PathBuf, T>, HashSet<PathBuf>) {
    let mut files = HashMap::new();
    let mut unlisted = HashSet::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        match list(&folder, &read) {
            Ok(entries) => {
                for (path, is_folder, more) in entries {
                    if !is_folder {
                        files.insert(path, more);
                    } else if !others.contains(&path) {
                        folders.push(path);
                    }
                }
            }
            Err(_) => {
                unlisted.insert(folder);
            }
        }
    }
    (files, unlisted)
}

fn stamp(entry: &DirEntry) -> Stamp {
    let file = entry.metadata().ok()?;
    Some((file.len(), file.modified().ok()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn look(now: Instant, ends_rest: bool) -> Look {
        Look {
            now,
            ends_rest,
            folders: Vec::new(),
            caught: HashSet::new(),
        }
    }

    #[test]
    fn a_folder_rests_after_a_look_that_took_long() {
        let name = format!("qaraoke-watch-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        let mut watch = Watch::new(folder.clone());
        let now = Instant::now();
        assert!(watch.look(&look(now, false)).needs_scan);
        let rest = watch.rests_until.unwrap() - now;
        assert!(rest > Duration::ZERO && rest < Duration::from_secs(60));
        assert_eq!(super::rest(SETTLED), Duration::from_secs(8));

        let minute = Duration::from_secs(60);
        watch.rests_until = Some(now + minute);
        fs::write(folder.join("1"), "").unwrap();
        assert!(
            watch
                .look(&look(now + minute / 2, false))
                .unsettled
                .is_empty()
        );
        // Somebody came back to the window.
        assert_eq!(watch.look(&look(now + minute / 2, true)).unsettled.len(), 1);
        // A new file does not have to wait for the rest.
        assert_eq!(watch.rests_until, None);
        assert!(watch.look(&look(now + minute, false)).needs_scan);

        watch.rests_until = Some(now + 2 * minute);
        fs::remove_file(folder.join("1")).unwrap();
        assert!(
            !watch
                .look(&look(now + 2 * minute - SETTLED, false))
                .needs_scan
        );
        assert!(watch.look(&look(now + 2 * minute, false)).needs_scan);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_settles_two_seconds_after_the_look_that_saw_it() {
        let start = Instant::now();
        let second = Duration::from_secs(1);
        let mut picture = Picture::default();
        let mut see = |size, at, took| {
            let files = HashMap::from([(PathBuf::from("1"), Some(Some((size, None))))]);
            picture.change(files, HashSet::new(), start + at, took)
        };
        // The first look was slow, so it may have seen the file only at its end.
        assert!(!see(1, Duration::ZERO, 3 * second));
        assert!(!see(1, 4 * second, second));
        assert!(see(1, 5 * second, second));
        assert!(!see(1, 9 * second, second));
        assert!(!see(2, 10 * second, second));
        assert!(!see(3, 14 * second, Duration::ZERO));
        assert!(see(3, 16 * second, Duration::ZERO));
    }

    #[test]
    fn a_look_that_is_asked_for_during_another_is_not_lost() {
        let (sender, looks) = mpsc::channel();
        let folder = PathBuf::from("/songs");
        let mut watches = Watches::new(|_| {});
        let watched = Watched {
            looks: sender,
            is_looking: false,
            ends_rest: false,
            unsettled: HashSet::new(),
            caught: HashSet::new(),
        };
        watches.folders.insert(folder.clone(), watched);
        let folders = [folder.clone()];
        let now = Instant::now();
        watches.look(&folders, now, false);
        watches.look(&folders, now, true);
        watches.look(&folders, now, false);
        assert!(watches.is_looking());
        assert_eq!(looks.try_iter().count(), 1);

        let looked = Looked {
            folder,
            needs_scan: false,
            is_available: None,
            unsettled: HashSet::from([PathBuf::from("/songs/1")]),
        };
        assert!(watches.take(looked).is_some());
        assert_eq!(watches.unsettled(&folders[0]).len(), 1);
        assert!(!watches.is_looking());
        watches.look(&folders, now, false);
        assert!(looks.try_recv().unwrap().ends_rest);

        // A scan catches another file before that look ends, which cannot know it.
        let caught = PathBuf::from("/songs/2");
        watches.caught(&folders[0], caught.clone());
        let looked = Looked {
            folder: folders[0].clone(),
            needs_scan: false,
            is_available: None,
            unsettled: HashSet::new(),
        };
        assert!(watches.take(looked).is_some());
        let caught = HashSet::from([caught]);
        assert_eq!(watches.unsettled(&folders[0]), caught);
        watches.look(&folders, now, false);
        assert_eq!(looks.try_recv().unwrap().caught, caught);

        // It was removed from the library before the look ended.
        watches.forget(&folders[0]);
        assert!(!watches.is_looking());
        let looked = Looked {
            folder: folders[0].clone(),
            needs_scan: true,
            is_available: None,
            unsettled: HashSet::new(),
        };
        assert_eq!(watches.take(looked), None);
    }
}
