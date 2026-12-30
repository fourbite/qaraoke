use std::{
    cell::RefCell,
    fs,
    sync::{
        LazyLock,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use qaraoke_library::{ReadError, SongReader};
use qaraoke_song::Problem;

use super::*;
use crate::{
    language::Language,
    made_plugin as made,
    reader::{Reader, Unread, Wanted, read_error, read_song},
    words,
};

/// Without another one, tests share this: adding one takes a moment.
static WITH_MUSIC: LazyLock<Vec<u8>> = LazyLock::new(|| made::plugin("1", "abc", &["mid"]));

thread_local! {
    static LOGGED: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

fn log(event: Event) {
    LOGGED.with_borrow_mut(|logged| logged.push(event));
}

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-plugins-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn add(&self, name: &str, kind: &str, rest: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, [kind.as_bytes(), rest].concat()).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A song with one word, and this title.
fn kar(title: &str) -> Vec<u8> {
    let title = format!("@T{title}");
    let title = [&[0, 0xFF, 1, title.len() as u8], title.as_bytes()].concat();
    let notes = b"\0\x90\x3C\x64\x10\xFF\x01\x03/la\x60\x80\x3C\0\0\xFF\x2F\0";
    let track = [&title, &notes[..]].concat();
    let length = (track.len() as u32).to_be_bytes();
    [b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk", &length[..], &track].concat()
}

fn plugins(on: &[(&str, &[u8])]) -> Plugins {
    let plugins = Plugins::new(log);
    for (hash, file) in on {
        plugins.turn_on((*hash).to_owned(), Plugin::new(file).unwrap());
    }
    plugins
}

fn sing(path: &Path, plugins: &Plugins) -> Result<String, Unread> {
    let song = read_song(path, None, plugins, &Arc::default());
    song.map(|(song, _)| song.title)
}

/// What the scan finds, as the library asks for it.
fn scan(path: &Path, plugins: &Plugins) -> Option<Result<String, ReadError>> {
    let reader = Reader::new(plugins.clone());
    let files = reader.files(path)?;
    let helper = reader.helper(path);
    let song = files.and_then(|_| reader.read(path, helper.as_deref(), None));
    Some(song.map(|song| song.title))
}

#[test]
fn the_scan_and_the_player_read_a_file_through_a_plugin() {
    let folder = Folder::new();
    let plugins = plugins(&[("a", &WITH_MUSIC)]);
    let song = folder.add("1.ABC", "k", &kar("Moon"));
    assert_eq!(sing(&song, &plugins).unwrap(), "Moon");
    assert_eq!(scan(&song, &plugins).unwrap().unwrap(), "Moon");
    assert_eq!(Reader::new(plugins.clone()).helper(&song).unwrap(), "a");
    // Our own files need nobody.
    let ours = folder.add("2.kar", "", &kar("Sun"));
    assert_eq!(scan(&ours, &plugins).unwrap().unwrap(), "Sun");
    assert_eq!(Reader::new(plugins.clone()).helper(&ours), None);
    let other = folder.add("3.txt", "k", b"");
    assert_eq!(scan(&other, &plugins), None);
    assert_eq!(scan(Path::new("abc"), &plugins), None);
}

#[test]
fn the_files_that_a_plugin_wants_go_along_when_they_are_there() {
    let folder = Folder::new();
    let plugins = plugins(&[("a", &WITH_MUSIC)]);
    let song = folder.add("1.abc", "+", b"");
    let reader = Reader::new(plugins.clone());
    assert_eq!(reader.files(&song), Some(Ok(vec![song.clone()])));
    // It is up to the plugin what it says without it.
    let bad = Unread::Plugin(Fault::BadAnswer);
    assert_eq!(sing(&song, &plugins), Err(bad));

    let music = folder.add("1.MID", "", &kar("Rain"));
    assert_eq!(sing(&song, &plugins).unwrap(), "Rain");
    let files = Reader::new(plugins.clone()).files(&song).unwrap().unwrap();
    assert_eq!(files.len(), 2);
    let same = |path| fs::canonicalize(path).unwrap();
    assert_eq!(same(&files[1]), same(&music));
}

#[test]
fn music_that_belongs_to_a_song_of_a_plugin_is_no_song_without_words() {
    let folder = Folder::new();
    let music = folder.add("1.mid", "", &kar("Rain"));
    let missing = Some(Err(ReadError::Broken("words-missing".to_owned())));
    let on = plugins(&[("a", &WITH_MUSIC)]);
    assert_eq!(scan(&music, &on), missing);
    folder.add("1.abc", "+", b"");
    assert_eq!(scan(&music, &on), None);
    assert_eq!(scan(&music, &plugins(&[])), missing);
    // The one that has the ending now does not want it.
    let alone = made::plugin("1", "abc", &[]);
    assert_eq!(
        scan(&music, &plugins(&[("a", &WITH_MUSIC), ("b", &alone)])),
        missing
    );
    // A whole NCN song is one, whatever lies beside it.
    folder.add("1.lyr", "", b"Title\r\nArtist\r\nC\r\n\r\nla");
    folder.add("1.cur", "", &[0, 0, 24, 0, 48, 0, 0xFF]);
    assert_eq!(scan(&music, &on), Some(Ok("Title".to_owned())));
}

#[test]
fn an_answer_goes_through_our_own_readers() {
    let folder = Folder::new();
    let plugins = plugins(&[("a", &WITH_MUSIC)]);
    let part = |name: &str, content: &[u8]| {
        let length = (content.len() as u32).to_le_bytes();
        [&[3], name.as_bytes(), &length, content].concat()
    };
    let ncn = |cur: &[u8]| {
        let lyr = b"Star\r\nArtist\r\nC\r\n\r\nla";
        [part("mid", &kar("")), part("lyr", lyr), part("cur", cur)].concat()
    };
    let song = folder.add("1.abc", "n", &ncn(&[0, 0, 24, 0, 48, 0, 0xFF]));
    assert_eq!(sing(&song, &plugins).unwrap(), "Star");
    // The file is not to blame for these.
    let bad = Unread::Plugin(Fault::BadSong);
    for (kind, rest) in [
        ("n", ncn(b"")),
        ("k", b"no music".to_vec()),
        ("k", vec![0; 4 * 1024 * 1024 - 1]),
    ] {
        let song = folder.add("1.abc", kind, &rest);
        let broken = Err(ReadError::Broken("plugin-song".to_owned()));
        assert_eq!(scan(&song, &plugins), Some(broken));
        assert_eq!(sing(&song, &plugins), Err(bad));
    }
    assert_eq!(LOGGED.take(), [Event::Plugin(Fault::BadSong)]);
    // It never gets more than this.
    let large = folder.add("1.abc", "k", &vec![0; 4 * 1024 * 1024]);
    assert_eq!(sing(&large, &plugins), Err(Problem::TooLarge.into()));
    folder.add("1.abc", "+", &vec![0; 3 * 1024 * 1024]);
    folder.add("1.mid", "", &vec![0; 2 * 1024 * 1024]);
    assert_eq!(sing(&large, &plugins), Err(Problem::TooLarge.into()));
    folder.add("1.mid", "", &kar("Rain"));
    assert_eq!(sing(&large, &plugins).unwrap(), "Rain");
    fs::remove_file(&large).unwrap();
    assert!(matches!(
        scan(&large, &plugins),
        Some(Err(ReadError::Unreadable(_)))
    ));
}

#[test]
fn every_failure_has_its_reason_and_one_line_in_the_log() {
    let folder = Folder::new();
    let plugins = plugins(&[("a", &WITH_MUSIC)]);
    let mut reasons = Vec::new();
    for (kind, fault) in [
        ("l", Fault::TooManySteps),
        ("m", Fault::TooMuchMemory),
        ("x", Fault::Stopped),
        ("b", Fault::BadAnswer),
        ("k", Fault::BadSong),
        ("e", Fault::Refused),
    ] {
        let song = folder.add("Malee.abc", kind, b"");
        LOGGED.take();
        let Some(Err(ReadError::Broken(reason))) = scan(&song, &plugins) else {
            panic!("{fault:?}");
        };
        assert_eq!(sing(&song, &plugins), Err(Unread::Plugin(fault)));
        assert_eq!(LOGGED.take(), [Event::Plugin(fault)]);
        let text = Event::Plugin(fault).to_string();
        assert!(text.contains("plugin") && !text.contains("Malee"), "{text}");
        reasons.push(words::reason(&reason));
    }
    reasons.push(words::reason("plugin-off"));
    reasons.push(words::reason("no such code"));
    for language in Language::ALL {
        let mut texts: Vec<_> = reasons.iter().map(|text| text.of(language)).collect();
        texts.sort();
        texts.dedup();
        assert_eq!(texts.len(), 8);
    }
}

#[test]
fn what_a_plugin_says_is_one_plain_line_and_not_in_the_log() {
    let folder = Folder::new();
    let plugins = plugins(&[("a", &WITH_MUSIC)]);
    let said = |text: &str| {
        let song = folder.add("1.abc", "e", text.as_bytes());
        let Some(Err(ReadError::Broken(reason))) = scan(&song, &plugins) else {
            panic!("{text}");
        };
        words::reason(&reason)
    };
    let text = said("No\nmusic\t\u{202e}for\u{200b}\u{7}Malee\u{feff}\r\n");
    assert_eq!(text.english, "Plugin: No music for Malee");
    assert_eq!(text.thai, "ปลั๊กอิน: No music for Malee");
    assert!(said("น้ำใส ๆ").thai.ends_with(": น้ำใส ๆ"));
    let long = said(&"ก".repeat(300)).english;
    assert_eq!(long.matches('ก').count(), 200);
    // Nothing that can be seen is left of it.
    assert_eq!(said("\u{200b}\n"), words::reason("plugin-refused"));
    assert_eq!(LOGGED.take(), [Event::Plugin(Fault::Refused)]);
}

#[test]
fn the_plugin_that_was_turned_on_last_reads_an_ending() {
    let folder = Folder::new();
    let song = folder.add("1.abc", "k", &kar("Moon"));
    let other = made::plugin("2", "abc", &[]);
    let plugins = plugins(&[("a", &WITH_MUSIC), ("b", &other)]);
    let reader = Reader::new(plugins.clone());
    let helper = || reader.helper(&song);
    assert_eq!(helper().as_deref(), Some("b"));
    plugins.turn_off("b");
    assert_eq!(helper().as_deref(), Some("a"));
    plugins.turn_on("b".to_owned(), Plugin::new(&other).unwrap());
    // Turned on once more, it is the last one, and there only once.
    plugins.turn_on("a".to_owned(), Plugin::new(&WITH_MUSIC).unwrap());
    assert_eq!(helper().as_deref(), Some("a"));
    plugins.turn_off("a");
    assert_eq!(helper().as_deref(), Some("b"));
    plugins.turn_off("a");
    plugins.turn_off("b");
    assert_eq!(helper(), None);
}

#[test]
fn a_song_is_never_read_by_another_plugin_than_the_library_thinks() {
    let folder = Folder::new();
    let song = folder.add("1.abc", "k", &kar("Moon"));
    let plugins = plugins(&[("a", &WITH_MUSIC)]);
    let reader = Reader::new(plugins.clone());
    for helper in [None, Some("b")] {
        let read = reader.read(&song, helper, None);
        assert_eq!(read, Err(ReadError::Cancelled));
    }
    plugins.turn_off("a");
    assert_eq!(
        reader.read(&song, Some("a"), None),
        Err(ReadError::Cancelled)
    );
    assert_eq!(reader.files(&song), None);
    let off = Unread::Plugin(Fault::Off);
    assert_eq!(sing(&song, &plugins), Err(off));
    assert!(off.is_away());
    assert!(!Unread::Plugin(Fault::Refused).is_away());
    // The same when it is turned off while it reads.
    assert_eq!(read_error(Failure::Cancelled.into()), ReadError::Cancelled);
}

/// Reads on another thread until something ends that, and gives how it ended.
fn end_of_read(plugins: &Plugins, song: &Path, end: impl FnOnce(Wanted)) -> Result<String, Unread> {
    let wanted = Wanted::default();
    let (cancelled, one) = (wanted.cancelled(), plugins.reader_of(song).unwrap());
    let (shared, song) = (plugins.clone(), song.to_owned());
    let read = thread::spawn(move || {
        read_song(&song, None, &shared, &cancelled).map(|(song, _)| song.title)
    });
    let start = Instant::now();
    while lock(&one.reads).as_ref().is_some_and(Vec::is_empty) {
        assert!(start.elapsed() < Duration::from_secs(60), "nothing is read");
        thread::yield_now();
    }
    end(wanted);
    read.join().unwrap()
}

#[test]
fn a_read_ends_when_nobody_wants_it_or_its_plugin_is_off() {
    let folder = Folder::new();
    let song = folder.add("1.abc", "l", b"");
    let off = Err(Unread::Plugin(Fault::Off));
    let on = plugins(&[("a", &WITH_MUSIC)]);
    assert_eq!(end_of_read(&on, &song, drop), off);
    // The others go on, and nothing is left of this one.
    let one = on.reader_of(&song).unwrap();
    assert_eq!(lock(&one.reads).as_ref().map(Vec::len), Some(0));
    for turn_off in [|on: &Plugins| on.turn_off("a"), Plugins::stop] {
        let on = plugins(&[("a", &WITH_MUSIC)]);
        let one = on.reader_of(&song).unwrap();
        let end = |wanted| {
            turn_off(&on);
            // It ends without this one.
            std::mem::forget(wanted);
        };
        assert_eq!(end_of_read(&on, &song, end), off);
        // Whoever looked it up before does not begin either.
        let late = one.read(&song, None, &mut SongFinder::default(), &Arc::default());
        assert_eq!(late.unwrap_err().why, Unread::Plugin(Fault::Off));
    }
    // That says nothing about the plugin.
    assert_eq!(LOGGED.take(), []);
}

#[test]
fn the_scan_stops_asking_a_plugin_that_reaches_its_limit_on_file_after_file() {
    let folder = Folder::new();
    // This one wants too much memory, which is quicker than too many steps and counts the same.
    let bad = folder.add("bad.abc", "m", b"");
    let good = folder.add("good.abc", "k", &kar("Moon"));
    let plugins = plugins(&[("a", &WITH_MUSIC)]);
    let bad_ones = |count| {
        for _ in 0..count {
            let read = scan(&bad, &plugins).unwrap();
            assert_eq!(read, Err(ReadError::Broken("plugin-memory".into())));
        }
    };
    bad_ones(4);
    // One good file starts the count again.
    assert!(scan(&good, &plugins).unwrap().is_ok());
    bad_ones(4);
    assert!(!plugins.has_given_up("a"));
    let logged = || LOGGED.with_borrow(|logged| logged.contains(&Event::PluginGivenUp));
    assert!(!logged());
    bad_ones(1);
    assert!(plugins.has_given_up("a") && !plugins.has_given_up("b") && logged());
    // Nothing is said about the other files, so they are read when it is turned on again.
    assert_eq!(scan(&good, &plugins).unwrap(), Err(ReadError::Cancelled));
    // Somebody who wants to sing waits for this one song.
    assert_eq!(sing(&good, &plugins).as_deref(), Ok("Moon"));
    plugins.turn_off("a");
    plugins.turn_on("a".to_owned(), Plugin::new(&WITH_MUSIC).unwrap());
    assert!(scan(&good, &plugins).unwrap().is_ok());
}

#[test]
fn a_computer_without_free_memory_is_tried_again() {
    let why = Unread::Plugin(Fault::from(&Failure::NoFreeMemory));
    assert!(why.is_away());
    let error = read_error(why.into());
    assert_eq!(error, ReadError::Unreadable("no-free-memory".into()));
    let plugins = plugins(&[("a", &WITH_MUSIC)]);
    let one = plugins.reader_of(Path::new("1.abc")).unwrap();
    for _ in 0..4 {
        one.count(Some(Unread::Plugin(Fault::TooManySteps)));
    }
    // It neither counts nor starts the count again.
    one.count(Some(why));
    assert!(!plugins.has_given_up("a"));
    one.count(Some(Unread::Plugin(Fault::TooManySteps)));
    assert!(plugins.has_given_up("a"));
}

#[test]
fn a_new_list_keeps_what_was_on_and_stops_what_is_not_in_it() {
    let load = || Plugin::new(&WITH_MUSIC).unwrap();
    let plugins = plugins(&[("a", &WITH_MUSIC), ("b", &WITH_MUSIC)]);
    let song = Path::new("1.abc");
    let [a, b] = ["b", "a"].map(|other| {
        plugins.turn_on(other.to_owned(), load());
        plugins.reader_of(song).unwrap()
    });
    let list = |hashes: &[&str]| {
        hashes
            .iter()
            .map(|hash| (*hash).to_owned())
            .collect::<Vec<_>>()
    };
    plugins.set(
        &list(&["c", "b", "lost"]),
        HashMap::from([("c".to_owned(), load())]),
    );
    assert_eq!(plugins.hash_of_reader(song).as_deref(), Some("b"));
    assert!(plugins.is_on("c") && !plugins.is_on("a") && !plugins.is_on("lost"));
    assert!(Arc::ptr_eq(&plugins.reader_of(song).unwrap(), &a));
    assert!(lock(&b.reads).is_none() && lock(&a.reads).is_some());
    assert!(plugins.set(&[], HashMap::new()));
    assert_eq!(plugins.hash_of_reader(song), None);
}
