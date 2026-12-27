//! The files on the disk. Every write can fail, and then the app goes on without it.

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};

use jiff::Timestamp;

/// The log is in two files, and the older one goes when the newer one is full. Together with the problem
/// files that stays under 5 MB.
const HALF: u64 = 2_400_000;

/// How many problem files stay.
const PROBLEMS: usize = 20;

#[derive(Clone)]
pub struct Files {
    folder: PathBuf,
}

impl Files {
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_owned(),
        }
    }

    /// Writes a line, and makes room for it first. Without room the line is left out.
    pub fn log(&self, now: Timestamp, text: &str) -> io::Result<()> {
        let (new, old) = (self.log_file(), self.folder.join("qaraoke.old.log"));
        let line = line(now, text);
        let size = fs::metadata(&new).map_or(0, |file| file.len());
        if size + line.len() as u64 > HALF {
            fs::rename(&new, old)?;
        }
        self.append(&line)
    }

    /// Writes a line for a thread that must not move files, because the log thread may do that now.
    pub fn log_at_once(&self, now: Timestamp, text: &str) -> io::Result<()> {
        self.append(&line(now, text))
    }

    fn append(&self, line: &str) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let mut options = OpenOptions::new();
        let mut file = options.create(true).append(true).open(self.log_file())?;
        // In one piece, so that lines of two threads do not mix.
        file.write_all(line.as_bytes())
    }

    fn log_file(&self) -> PathBuf {
        self.folder.join("qaraoke.log")
    }

    pub fn write_problem(&self, now: Timestamp, code: &str, text: &str) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let name = format!("problem-{}-{code}.txt", now.strftime("%Y%m%d-%H%M%S"));
        fs::write(self.folder.join(name), text)?;
        self.remove_old_problems()
    }

    fn remove_old_problems(&self) -> io::Result<()> {
        let mut problems = Vec::new();
        for file in fs::read_dir(&self.folder)? {
            let file = file?;
            if file.file_name().to_string_lossy().starts_with("problem-") {
                problems.push(file.path());
            }
        }
        // The time is in the name.
        problems.sort_unstable_by(|a, b| b.cmp(a));
        problems.iter().skip(PROBLEMS).try_for_each(fs::remove_file)
    }
}

fn line(now: Timestamp, text: &str) -> String {
    format!("{} {text}\n", time(now))
}

/// In UTC, because the time zone tells where somebody lives.
pub fn time(now: Timestamp) -> impl std::fmt::Display {
    now.strftime("%Y-%m-%dT%H:%M:%SZ")
}

/// The file that is there while the app runs. The system lets go of its lock however the app ends, so
/// a file without a lock is from a run that did not close.
pub struct Mark {
    path: PathBuf,
    file: File,
}

/// What a start finds.
pub enum Before {
    /// The last run closed, or there was none.
    Closed(Mark),
    /// The last run did not close. It began at this time, if that is still known.
    DidNotClose(Mark, Option<Timestamp>),
    /// Another one runs now, and the mark is its own.
    StillRuns,
}

impl Mark {
    pub fn put(folder: &Path, now: Timestamp) -> io::Result<Before> {
        fs::create_dir_all(folder)?;
        let path = folder.join("qaraoke.running");
        let was_there = path.exists();
        let mut options = OpenOptions::new();
        let options = options.create(true).truncate(false).read(true).write(true);
        let mut file = options.open(&path)?;
        // A drive that has no locks still gets the mark.
        if let Err(TryLockError::WouldBlock) = file.try_lock() {
            return Ok(Before::StillRuns);
        }

        let mut began = String::new();
        let _ = file.read_to_string(&mut began);
        // On a full disk an empty file is mark enough.
        let _ = file
            .set_len(0)
            .and_then(|()| file.rewind())
            .and_then(|()| write!(file, "{}", time(now)));
        let mark = Self { path, file };
        Ok(if was_there {
            Before::DidNotClose(mark, began.parse().ok())
        } else {
            Before::Closed(mark)
        })
    }

    pub fn remove(self) -> io::Result<()> {
        fs::remove_file(&self.path)?;
        self.file.unlock()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("qaraoke-files-{}-{name}", std::process::id());
            let folder = Self(std::env::temp_dir().join(name));
            fs::create_dir_all(&folder.0).unwrap();
            folder
        }

        fn files(&self) -> Files {
            Files::new(&self.0)
        }

        fn names(&self) -> Vec<String> {
            let files = fs::read_dir(&self.0).unwrap();
            let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<_> = names.collect();
            names.sort();
            names
        }

        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.0.join(name)).unwrap()
        }

        fn size(&self) -> u64 {
            let files = fs::read_dir(&self.0).unwrap();
            files
                .map(|file| file.unwrap().metadata().unwrap().len())
                .sum()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(1_800_000_000 + second).unwrap()
    }

    #[test]
    fn the_log_stays_small_and_loses_its_oldest_part() {
        let folder = Folder::new("size");
        let files = folder.files();
        let long = "a".repeat(99_978);
        // 100,000 bytes each, so that 24 fit in a file to the last byte.
        for second in 0..100 {
            files.log(at(second), &long).unwrap();
            assert!(folder.size() <= 2 * HALF);
        }
        assert_eq!(folder.names(), ["qaraoke.log", "qaraoke.old.log"]);
        let first_time = |name| folder.read(name).lines().next().unwrap()[..20].to_owned();
        assert_eq!(folder.read("qaraoke.old.log").len() as u64, HALF);
        assert_eq!(first_time("qaraoke.old.log"), time(at(72)).to_string());
        assert_eq!(first_time("qaraoke.log"), time(at(96)).to_string());
    }

    #[test]
    fn without_room_the_log_does_not_grow() {
        let folder = Folder::new("no-room");
        let files = folder.files();
        // Something that a file cannot replace.
        fs::create_dir_all(folder.0.join("qaraoke.old.log/full")).unwrap();
        let long = "a".repeat(HALF as usize - 22);
        files.log(at(0), &long).unwrap();
        assert!(files.log(at(1), "one more").is_err());
        assert_eq!(folder.read("qaraoke.log").len() as u64, HALF);
    }

    #[test]
    fn a_line_has_its_time() {
        let folder = Folder::new("line");
        folder.files().log(at(0), "one").unwrap();
        folder.files().log_at_once(at(61), "two").unwrap();
        let log = "2027-01-15T08:00:00Z one\n2027-01-15T08:01:01Z two\n";
        assert_eq!(folder.read("qaraoke.log"), log);
    }

    #[test]
    fn the_newest_problem_files_stay() {
        let folder = Folder::new("problems");
        let files = folder.files();
        files.log(at(0), "stays").unwrap();
        for second in 0..25 {
            files.write_problem(at(second), "QK-7F3A", "text").unwrap();
        }
        let names = folder.names();
        assert_eq!(names.len(), PROBLEMS + 1);
        assert_eq!(names[0], "problem-20270115-080005-QK-7F3A.txt");
        assert_eq!(names[19], "problem-20270115-080024-QK-7F3A.txt");
        assert_eq!(names[20], "qaraoke.log");
        assert_eq!(folder.read(&names[0]), "text");
    }

    #[test]
    fn a_mark_that_was_not_removed_is_noticed() {
        let folder = Folder::new("mark");
        let Before::Closed(mark) = Mark::put(&folder.0, at(0)).unwrap() else {
            panic!("there was no run before")
        };
        assert!(matches!(
            Mark::put(&folder.0, at(1)).unwrap(),
            Before::StillRuns
        ));
        // As when the process ends.
        drop(mark);
        let Before::DidNotClose(mark, began) = Mark::put(&folder.0, at(2)).unwrap() else {
            panic!("the mark is there")
        };
        assert_eq!(began, Some(at(0)));
        mark.remove().unwrap();
        assert_eq!(folder.names(), Vec::<String>::new());

        // The power can go before the time is on the disk.
        fs::write(folder.0.join("qaraoke.running"), "").unwrap();
        let before = Mark::put(&folder.0, at(3)).unwrap();
        assert!(matches!(before, Before::DidNotClose(_, None)));
    }
}
