//! The files on the disk. Every write can fail, and then the app goes on without it.

use std::{
    fmt::Display,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};

use jiff::Timestamp;

use crate::report::Report;

/// The log is in two files, and the older one goes when the newer one is full. Together with the problem
/// files that stays under 5 MB.
const HALF: u64 = 2_400_000;

/// How many problem files stay.
const PROBLEMS: usize = 20;

const LOG: &str = "qaraoke.log";
const OLD_LOG: &str = "qaraoke.old.log";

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
        let (new, old) = (self.log_file(), self.folder.join(OLD_LOG));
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
        self.folder.join(LOG)
    }

    pub fn write_problem(&self, now: Timestamp, code: &str, text: &str) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let name = format!("problem-{}-{code}.txt", now.strftime("%Y%m%d-%H%M%S"));
        fs::write(self.folder.join(name), text)?;
        self.remove_old_problems()
    }

    /// What the newest problem file says, unless it is from before this time.
    pub fn last_problem(&self, since: Timestamp) -> Option<Report> {
        let names = fs::read_dir(&self.folder).ok()?.flatten();
        let names = names.filter_map(|file| file.file_name().into_string().ok());
        // The time is in the name, in whole seconds as well.
        let first = format!("problem-{}", since.strftime("%Y%m%d-%H%M%S"));
        let newest = names
            .filter(|name| is_problem(name) && *name >= first)
            .max()?;
        read_problem(&fs::read_to_string(self.folder.join(newest)).ok()?)
    }

    /// Deletes the log and the problem files. The mark of this run stays. One that cannot be deleted does not
    /// keep the others.
    pub fn delete(&self) -> io::Result<()> {
        let mut result = Ok(());
        for file in fs::read_dir(&self.folder)? {
            let file = file?;
            let name = file.file_name();
            let name = name.to_string_lossy();
            if is_problem(&name) || [LOG, OLD_LOG].contains(&&*name) {
                result = result.and(fs::remove_file(file.path()));
            }
        }
        result
    }

    fn remove_old_problems(&self) -> io::Result<()> {
        let mut problems = Vec::new();
        for file in fs::read_dir(&self.folder)? {
            let file = file?;
            if is_problem(&file.file_name().to_string_lossy()) {
                problems.push(file.path());
            }
        }
        // The time is in the name.
        problems.sort_unstable_by(|a, b| b.cmp(a));
        problems.iter().skip(PROBLEMS).try_for_each(fs::remove_file)
    }
}

fn is_problem(name: &str) -> bool {
    name.starts_with("problem-")
}

/// The text of a problem file.
pub fn problem_text(report: &Report, time: impl Display, place: impl Display) -> String {
    let Report {
        version,
        system,
        code,
        // Only the app that runs knows it.
        plugins: _,
    } = report;
    let code = code.as_deref().unwrap_or_default();
    format!("Qaraoke {version}\nSystem: {system}\nTime: {time}\nPlace: {place}\nCode: {code}\n")
}

/// Takes the three things for a report out of a problem file. A file that somebody changed gives nothing, because
/// this goes into links.
fn read_problem(text: &str) -> Option<Report> {
    let value = |name: &str| {
        let value = text.lines().find_map(|line| line.strip_prefix(name))?;
        let is_short = (1..=100).contains(&value.len());
        let is_plain = value.bytes().all(|byte| (b' '..=b'~').contains(&byte));
        (is_short && is_plain).then(|| value.to_owned())
    };
    let code = value("Code: ").filter(|code| is_code(code))?;
    Some(Report {
        version: value("Qaraoke ")?,
        system: value("System: ")?,
        code: Some(code),
        plugins: 0,
    })
}

fn is_code(code: &str) -> bool {
    let digits = code.strip_prefix("QK-").unwrap_or_default();
    digits.len() == 4 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
}

fn line(now: Timestamp, text: &str) -> String {
    format!("{} {text}\n", time(now))
}

/// In UTC, because the time zone tells where somebody lives.
pub fn time(now: Timestamp) -> impl Display {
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

    fn report(version: &str) -> Report {
        Report {
            version: version.to_owned(),
            system: "macos Version 27.2 (Build 26C5035a) aarch64".to_owned(),
            code: Some("QK-7F3A".to_owned()),
            plugins: 0,
        }
    }

    #[test]
    fn the_newest_problem_is_found_unless_it_is_too_old() {
        let folder = Folder::new("last");
        let files = folder.files();
        assert_eq!(files.last_problem(at(0)), None);
        for (second, version) in [(5, "0.1.0"), (10, "0.2.0")] {
            let text = problem_text(
                &report(version),
                time(at(second)),
                "qaraoke/src/main.rs:1:2",
            );
            files.write_problem(at(second), "QK-7F3A", &text).unwrap();
        }
        assert_eq!(files.last_problem(at(0)), Some(report("0.2.0")));
        assert_eq!(files.last_problem(at(10)), Some(report("0.2.0")));
        assert_eq!(files.last_problem(at(11)), None);
    }

    #[test]
    fn a_problem_file_that_was_changed_gives_nothing() {
        let text = problem_text(&report("0.2.0"), "now", "here");
        assert_eq!(read_problem(&text), Some(report("0.2.0")));
        let long = "a".repeat(101);
        for (part, other) in [
            ("QK-7F3A", "QK-7F3"),
            ("QK-7F3A", "QK-7F3G"),
            ("QK-7F3A", "7F3A"),
            ("0.2.0", ""),
            ("0.2.0", "ดาว"),
            ("0.2.0", "\t"),
            ("macos", &long),
            ("System: ", ""),
        ] {
            assert_eq!(read_problem(&text.replace(part, other)), None, "{other}");
        }
    }

    #[test]
    fn deleting_leaves_only_what_belongs_to_this_run() {
        let folder = Folder::new("delete");
        let files = folder.files();
        let Before::Closed(_mark) = Mark::put(&folder.0, at(0)).unwrap() else {
            panic!("there was no run before")
        };
        files.log(at(0), "one").unwrap();
        fs::write(folder.0.join(OLD_LOG), "older").unwrap();
        files.write_problem(at(1), "QK-7F3A", "text").unwrap();
        fs::write(folder.0.join("notes.txt"), "of a person").unwrap();
        files.delete().unwrap();
        assert_eq!(folder.names(), ["notes.txt", "qaraoke.running"]);
        // There is nothing left to do.
        files.delete().unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_deleted_is_told_and_does_not_keep_the_others() {
        let folder = Folder::new("not-deleted");
        // A folder is not deleted as a file.
        fs::create_dir_all(folder.0.join(OLD_LOG)).unwrap();
        folder.files().log(at(0), "one").unwrap();
        folder
            .files()
            .write_problem(at(1), "QK-7F3A", "text")
            .unwrap();
        assert!(folder.files().delete().is_err());
        assert_eq!(folder.names(), [OLD_LOG]);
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
