//! Ends the app in every way, in a second process, and reads what is left on the disk.

use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

use qaraoke::{
    log::{self, Event, Unfinished},
    reader::{Plugins, read_song},
};
use qaraoke_song::{Catcher, catch};

#[path = "../../qaraoke-engine/tests/common/mod.rs"]
#[allow(dead_code)]
mod sounds;

const TITLE: &str = "Moonlit Durian";
const WORDS: &str = "sing with me tonight";
const SONG_FOLDER: &str = "Songs of Aunt Malee";

/// Tells the second process where its files are.
const FOLDER: &str = "QARAOKE_TEST_FOLDER";

/// A folder for one test, gone at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("qaraoke-log-{}-{name}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        fs::create_dir_all(&folder.0).unwrap();
        folder
    }

    fn logs(&self) -> PathBuf {
        self.0.join("logs")
    }

    fn log(&self) -> String {
        fs::read_to_string(self.logs().join("qaraoke.log")).unwrap()
    }

    fn problem_files(&self) -> Vec<PathBuf> {
        let files = fs::read_dir(self.logs()).unwrap();
        let files = files.map(|file| file.unwrap().path());
        files
            .filter(|file| file.extension().unwrap() == "txt")
            .collect()
    }

    fn has_mark(&self) -> bool {
        self.logs().join("qaraoke.running").exists()
    }

    fn command(&self, test: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--ignored", "--exact", "--nocapture", test])
            .env(FOLDER, &self.0);
        command
    }

    fn run(&self, test: &str) -> Output {
        self.command(test).output().unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn folder_of_the_test() -> PathBuf {
    std::env::var_os(FOLDER).unwrap().into()
}

fn start(folder: &Path) -> Option<Unfinished> {
    log::start(&folder.join("logs"))
}

#[test]
#[ignore = "a second process for the other tests"]
fn panics_with_a_song_in_its_hands() {
    let folder = folder_of_the_test();
    start(&folder);
    let songs = folder.join(SONG_FOLDER);
    fs::create_dir_all(&songs).unwrap();
    let text = |text: String| [&[0xFF, 1, text.len() as u8], text.as_bytes()].concat();
    let song = sounds::midi(&[
        (0, &text(format!("@T{TITLE}"))),
        (0, &[0x90, 60, 100]),
        (500, &text(WORDS.to_owned())),
        (1000, &[0x80, 60, 0]),
        (1000, &[0xFF, 0x2F, 0]),
    ]);
    let file = songs.join(TITLE).with_extension("kar");
    fs::write(&file, song).unwrap();

    let (song, _) = read_song(&file, None, &Plugins::default(), &Default::default()).unwrap();
    assert_eq!(song.title, TITLE);
    let words = song.lyrics[0].text();
    assert_eq!(words, WORDS);
    panic!(
        "cannot show {words} of {} in {}",
        song.title,
        file.display()
    );
}

#[test]
#[ignore = "a second process for the other tests"]
fn waits_to_be_killed() {
    start(&folder_of_the_test());
    println!("\nruns");
    loop {
        std::thread::park();
    }
}

#[test]
#[ignore = "a second process for the other tests"]
fn starts_and_closes() {
    start(&folder_of_the_test());
    log::write(Event::LibraryNotSaved);
    log::end();
}

#[test]
#[ignore = "a second process for the other tests"]
fn tells_how_the_last_run_ended() {
    let unfinished = start(&folder_of_the_test());
    println!("\nlast: {unfinished:?}\nreport: {:?}", log::report().code);
    log::end();
}

#[test]
#[ignore = "a second process for the other tests"]
fn deletes_the_log_and_goes_on() {
    start(&folder_of_the_test());
    log::write(Event::LibraryNotSaved);
    assert_eq!(log::delete().recv_blocking(), Ok(true));
    log::write(Event::SpeakerOpened(Some(2048)));
    log::end();
}

#[test]
#[ignore = "a second process for the other tests"]
fn waits_for_the_log_after_a_panic_in_the_callback() {
    let folder = folder_of_the_test();
    start(&folder);
    let caught = catch(Catcher::AudioCallback, || panic!("in the callback"));
    assert_eq!(caught, None::<()>);
    // Nothing else is logged that would wake the log thread.
    let end = Instant::now() + Duration::from_secs(60);
    let log = folder.join("logs/qaraoke.log");
    while !fs::read_to_string(&log).is_ok_and(|log| log.contains("in the audio callback")) {
        assert!(Instant::now() < end, "it is not in the log");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "a second process for the other tests"]
fn catches_two_panics_and_closes() {
    start(&folder_of_the_test());
    let caught = catch(Catcher::AudioCallback, || panic!("in the callback"));
    assert_eq!(caught, None::<()>);
    let caught = catch(Catcher::Background, || panic!("in a scan"));
    assert_eq!(caught, None::<()>);
    log::end();
}

/// Panics when it goes, also while a panic is on its way.
struct Fragile;

impl Drop for Fragile {
    fn drop(&mut self) {
        panic!("in a destructor");
    }
}

#[test]
#[ignore = "a second process for the other tests"]
fn panics_twice_in_the_callback() {
    start(&folder_of_the_test());
    catch(Catcher::AudioCallback, || {
        let _fragile = Fragile;
        panic!("in the callback")
    });
}

#[test]
fn a_second_panic_in_the_callback_leaves_a_problem_file() {
    let folder = Folder::new("twice");
    assert!(!folder.run("panics_twice_in_the_callback").status.success());
    let files = folder.problem_files();
    assert_eq!(files.len(), 1, "{files:?}");
    let problem = fs::read_to_string(&files[0]).unwrap();
    assert!(
        problem.contains("\nPlace: qaraoke/tests/log.rs:"),
        "{problem}"
    );
    // Both places are in the log.
    let log = folder.log();
    assert_eq!(log.matches("QK-").count(), 2, "{log}");
    assert!(folder.has_mark());
}

#[test]
fn a_panic_leaves_a_problem_file_without_the_song() {
    let folder = Folder::new("panic");
    let codes = [(); 2].map(|()| {
        let output = folder.run("panics_with_a_song_in_its_hands");
        assert!(!output.status.success());
        // It was this panic, and not an earlier one.
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        for text in [TITLE, WORDS, SONG_FOLDER] {
            assert!(said.contains(text), "{said}");
        }

        let files = folder.problem_files();
        let [file] = &files[..] else {
            panic!("{files:?}")
        };
        let problem = fs::read_to_string(file).unwrap();
        let version = format!("Qaraoke {}\n", env!("CARGO_PKG_VERSION"));
        assert!(problem.starts_with(&version), "{problem}");
        for line in ["\nSystem: ", "\nTime: 20", "\nPlace: qaraoke/tests/log.rs:"] {
            assert!(problem.contains(line), "{problem}");
        }
        let (_, code) = problem.trim_end().rsplit_once("\nCode: ").unwrap();
        assert!(code.starts_with("QK-") && code.len() == 7, "{code}");
        assert!(folder.log().contains(code));
        assert!(folder.has_mark());

        for file in fs::read_dir(folder.logs()).unwrap() {
            let file = file.unwrap().path();
            let text = fs::read_to_string(&file).unwrap();
            for secret in [TITLE, WORDS, SONG_FOLDER] {
                let is_told = text.contains(secret) || file.to_string_lossy().contains(secret);
                assert!(!is_told, "{}: {text}", file.display());
            }
        }
        let code = code.to_owned();
        fs::remove_file(file).unwrap();
        code
    });
    assert_eq!(codes[0], codes[1]);
}

#[test]
fn a_kill_is_noticed_once_at_the_next_start() {
    const NOTICE: &str = "did not end normally";
    let folder = Folder::new("kill");
    let mut child = folder
        .command("waits_to_be_killed")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let runs = lines.any(|line| line.unwrap() == "runs");
    // Another Qaraoke at the same time is not a run that failed, and leaves the mark of the first.
    let second = folder.run("starts_and_closes");
    let has_mark = folder.has_mark();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(runs && has_mark && second.status.success());
    assert!(!folder.log().contains(NOTICE), "{}", folder.log());

    for _ in 0..2 {
        assert!(folder.run("starts_and_closes").status.success());
        assert!(!folder.has_mark());
        let log = folder.log();
        assert_eq!(log.matches(NOTICE).count(), 1, "{log}");
    }
    assert!(folder.problem_files().is_empty());
}

#[test]
fn a_panic_that_is_caught_is_logged_and_is_no_crash() {
    let folder = Folder::new("caught");
    let output = folder.run("catches_two_panics_and_closes");
    assert!(output.status.success());
    let log = folder.log();
    let caught: Vec<_> = log.lines().filter(|line| line.contains("QK-")).collect();
    assert_eq!(caught.len(), 2, "{log}");
    for line in caught {
        assert!(line.contains(" at qaraoke/tests/log.rs:"), "{line}");
    }
    assert!(log.contains("in the audio callback"), "{log}");
    assert!(folder.problem_files().is_empty());
    assert!(!folder.has_mark());
    // The callback does not even write the message to the terminal.
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("in a scan"), "{said}");
    assert!(!said.contains("in the callback"), "{said}");
}

#[test]
fn a_panic_in_the_callback_is_logged_while_the_app_goes_on() {
    let folder = Folder::new("callback");
    let output = folder.run("waits_for_the_log_after_a_panic_in_the_callback");
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn the_log_tells_a_run_from_its_start_to_its_end() {
    let folder = Folder::new("run");
    assert!(folder.run("starts_and_closes").status.success());
    let log = folder.log();
    let lines: Vec<_> = log
        .lines()
        .map(|line| line.split_once(' ').unwrap().1)
        .collect();
    let start = format!(
        "Qaraoke {} starts on {} ",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    assert!(lines[0].starts_with(&start), "{log}");
    let event = Event::LibraryNotSaved.to_string();
    assert_eq!(lines[1..], [event.as_str(), "closed"]);
}

#[test]
fn the_app_runs_without_a_place_for_the_log() {
    let folder = Folder::new("no-place");
    fs::write(folder.logs(), "a file where the folder should be").unwrap();
    for test in ["starts_and_closes", "catches_two_panics_and_closes"] {
        let output = folder.run(test);
        assert!(output.status.success(), "{output:?}");
    }
    let output = folder.run("panics_with_a_song_in_its_hands");
    // The test ends as it does for any panic. A panic in the hook would abort.
    assert_eq!(output.status.code(), Some(101));
}

/// What the next start says about the last run, and the code in a report from then.
fn next_start(folder: &Folder) -> [String; 2] {
    let output = folder.run("tells_how_the_last_run_ended");
    assert!(output.status.success(), "{output:?}");
    let said = String::from_utf8(output.stdout).unwrap();
    ["last: ", "report: "].map(|name| {
        let line = said.lines().find_map(|line| line.strip_prefix(name));
        line.unwrap().to_owned()
    })
}

#[test]
fn the_start_after_a_crash_knows_its_code_and_the_ones_after_that_do_not() {
    let folder = Folder::new("next");
    assert_eq!(next_start(&folder), ["None", "None"]);
    folder.run("panics_with_a_song_in_its_hands");
    let problem = fs::read_to_string(&folder.problem_files()[0]).unwrap();
    let (_, code) = problem.trim_end().rsplit_once("\nCode: ").unwrap();
    let last = format!("Some(Unfinished {{ code: Some({code:?}) }})");
    assert_eq!(next_start(&folder), [last, format!("Some({code:?})")]);
    // The file is still there, and is not about what goes wrong now.
    assert_eq!(folder.problem_files().len(), 1);
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(next_start(&folder), ["None", "None"]);

    // A power cut after that has no code.
    fs::write(folder.logs().join("qaraoke.running"), "").unwrap();
    assert_eq!(
        next_start(&folder),
        ["Some(Unfinished { code: None })", "None"]
    );
}

#[test]
fn a_log_that_was_deleted_starts_again_with_the_version() {
    let folder = Folder::new("deleted");
    folder.run("panics_with_a_song_in_its_hands");
    let output = folder.run("deletes_the_log_and_goes_on");
    assert!(output.status.success(), "{output:?}");
    assert!(folder.problem_files().is_empty());
    let log = folder.log();
    let lines: Vec<_> = log.lines().collect();
    assert_eq!(lines.len(), 3, "{log}");
    let version = format!("Qaraoke {} ", env!("CARGO_PKG_VERSION"));
    assert!(lines[0].contains(&version) && lines[0].contains(std::env::consts::OS));
    assert!(
        lines[1].ends_with(&Event::SpeakerOpened(Some(2048)).to_string()),
        "{log}"
    );
    assert!(!folder.has_mark());
}

#[test]
fn without_a_log_nothing_is_deleted_and_the_report_has_no_code() {
    assert!(log::delete().recv_blocking().is_err());
    assert_eq!(log::report().code, None);
}
