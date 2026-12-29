use std::{
    env,
    net::{Shutdown, TcpListener, TcpStream},
    sync::{Arc, atomic::AtomicU32},
};

use super::*;

const NEW: &str = "dev.fourbite.qaraoke-0.0.2-full.nupkg";

/// An installed app in a folder of its own, gone at the end, and a place with newer versions.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("qaraoke-updates-{}-{number}", std::process::id());
        let home = Self(env::temp_dir().join(name));
        for folder in ["releases", "packages"] {
            fs::create_dir_all(home.0.join(folder)).unwrap();
        }
        make_app(&home.app().root, "0.0.1");
        home
    }

    fn app(&self) -> Found {
        Found {
            root: self.0.join("Qaraoke.app"),
            program: self.0.join("Qaraoke.app/qaraoke"),
            updater: self.0.join("updater"),
            packages: self.0.join("packages"),
            version: Version::new(0, 0, 1),
            channel: "test".to_owned(),
        }
    }

    fn releases(&self) -> PathBuf {
        self.0.join("releases")
    }

    /// Puts a whole newer version into the place for them.
    fn release(&self) -> Vec<u8> {
        make_app(&self.0.join("made/lib/app"), "0.0.2");
        let package = self.releases().join(NEW);
        pack(&self.0.join("made"), &package);
        let bytes = fs::read(&package).unwrap();
        self.list(&[(NEW, "0.0.2", &bytes)]);
        bytes
    }

    fn list(&self, versions: &[(&str, &str, &[u8])]) {
        let about = |(file, version, bytes): &(&str, &str, &[u8])| {
            let sum = Sha256::digest(bytes);
            let sum: String = sum.iter().map(|byte| format!("{byte:02X}")).collect();
            serde_json::json!({"PackageId": ID, "Version": version, "Type": "Full", "FileName": file,
                "Size": bytes.len(), "SHA256": sum})
        };
        let all: Vec<_> = versions.iter().map(about).collect();
        let list = serde_json::json!({ "Assets": all }).to_string();
        fs::write(self.releases().join("releases.test.json"), list).unwrap();
    }

    fn open(&self, source: Source) -> Installed {
        let app = Installed::new(self.app(), source).unwrap();
        app.set_on(true);
        app
    }

    fn open_folder(&self) -> Installed {
        self.open(Source::Folder(self.releases()))
    }

    /// The package that the updater gets.
    #[cfg(unix)]
    fn for_updater(&self) -> PathBuf {
        let name = if cfg!(target_os = "macos") {
            "checked.nupkg"
        } else {
            NEW
        };
        self.0.join("packages").join(name)
    }

    /// The packages that are kept, whole or not, without the one that is made for the updater.
    fn kept(&self) -> Vec<String> {
        let files = fs::read_dir(self.0.join("packages")).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let ours = [".velopack_lock", "checked.nupkg"];
        names.filter(|name| !ours.contains(&&**name)).collect()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(target_os = "macos")]
fn make_app(app: &Path, version: &str) {
    signature::tests::make_app(app, ID, version);
}

#[cfg(target_os = "macos")]
fn pack(folder: &Path, package: &Path) {
    bundle::pack(folder, package).unwrap();
}

/// Nobody looks inside.
#[cfg(not(target_os = "macos"))]
fn make_app(app: &Path, _: &str) {
    fs::create_dir_all(app).unwrap();
}

#[cfg(not(target_os = "macos"))]
fn pack(_: &Path, package: &Path) {
    fs::write(package, vec![7; 300_000]).unwrap();
}

/// A server on this computer that gives each of these answers once, in this order.
fn serve(answers: Vec<Vec<u8>>) -> (Source, Arc<Mutex<Vec<String>>>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/new", server.local_addr().unwrap());
    let asked = Arc::<Mutex<Vec<String>>>::default();
    let all_asked = asked.clone();
    thread::spawn(move || {
        for answer in answers {
            let (mut asker, _) = server.accept().unwrap();
            all_asked.lock().unwrap().push(read_head(&mut asker));
            let _ = asker.write_all(&answer);
            let _ = asker.shutdown(Shutdown::Write);
        }
    });
    (Source::Web(address), asked)
}

fn read_head(asker: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") && asker.read(&mut byte).unwrap() == 1 {
        head.push(byte[0]);
    }
    String::from_utf8(head).unwrap()
}

/// The answer of a server that promises this many bytes and sends these.
fn answer(length: usize, bytes: &[u8]) -> Vec<u8> {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
    [head.as_bytes(), bytes].concat()
}

#[test]
fn a_newer_version_is_loaded_checked_and_kept_until_the_end() {
    let home = Home::new();
    home.release();
    fs::write(home.0.join("packages/old-full.nupkg"), "old").unwrap();
    fs::write(home.0.join("packages/older.partial"), "half").unwrap();
    let app = home.open_folder();
    assert_eq!(app.fetch(), Ok(true));
    assert_eq!(home.kept(), [NEW]);
    // It is there already, so it is not loaded again.
    fs::remove_file(home.releases().join(NEW)).unwrap();
    assert_eq!(app.fetch(), Ok(true));
}

#[test]
fn only_a_newer_version_for_this_kind_of_app_counts() {
    let home = Home::new();
    let app = home.open_folder();
    assert_eq!(app.fetch(), Ok(false), "there is no list for it");
    home.list(&[
        ("a.nupkg", "0.0.1", b"same"),
        ("b.nupkg", "0.0.1-rc.1", b""),
    ]);
    assert_eq!(app.fetch(), Ok(false));
    for text in ["", "<html>", "[]", "{}"] {
        fs::write(home.releases().join("releases.test.json"), text).unwrap();
        assert_eq!(app.fetch(), Err(UpdateTrouble::NoList), "{text:?}");
    }
    assert!(home.kept().is_empty());
}

#[test]
fn the_newest_version_wins_and_a_strange_name_is_no_version() {
    let list = |packages: &[(&str, &str)]| {
        let about = |(file, version): &(&str, &str)| {
            format!(
                r#"{{"PackageId":"{ID}","Type":"Full","Version":"{version}","FileName":"{file}","Size":1,"SHA256":"00"}}"#
            )
        };
        let all: Vec<_> = packages.iter().map(about).collect();
        let text = format!(r#"{{"Assets":[{}]}}"#, all.join(","));
        let newest = Package::newest(&text, &Version::new(0, 9, 0)).unwrap();
        newest.map(|package| package.file)
    };
    let named = |name: &str| format!("{ID}-{name}-full.nupkg");
    let [one, two, three] = ["one", "two", "three"].map(named);
    let all = [(&*one, "0.9.1"), (&two, "0.10.0"), (&three, "0.9.9")];
    assert_eq!(list(&all), Some(two));
    let strange = ["../a", "/a", r"a\\b", "c:a", "a b"].map(named);
    let others = ["checked.nupkg", "../../x-full.nupkg", ID, ""].map(str::to_owned);
    for name in strange.iter().chain(&others) {
        assert_eq!(list(&[(name, "1.0.0")]), None, "{name}");
    }
    assert_eq!(list(&[(&one, "new")]), None);
}

#[test]
fn a_broken_download_leaves_nothing_and_the_next_look_tries_again() {
    let home = Home::new();
    let bytes = home.release();
    let list = fs::read(home.releases().join("releases.test.json")).unwrap();
    let mut changed = bytes.clone();
    changed[1000] ^= 1;
    let longer = [&*bytes, b"more"].concat();
    let half = &bytes[..bytes.len() / 2];
    let answers = [
        (answer(bytes.len(), half), Err(UpdateTrouble::NotLoaded)),
        (answer(half.len(), half), Err(UpdateTrouble::Changed)),
        (answer(changed.len(), &changed), Err(UpdateTrouble::Changed)),
        (answer(longer.len(), &longer), Err(UpdateTrouble::Changed)),
        (
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
            Err(UpdateTrouble::NotLoaded),
        ),
        (answer(bytes.len(), &bytes), Ok(true)),
    ];
    let list = answer(list.len(), &list);
    let all = answers
        .iter()
        .flat_map(|(file, _)| [list.clone(), file.clone()]);
    let (source, asked) = serve(all.collect());
    let app = home.open(source);
    for (number, (_, expected)) in answers.iter().enumerate() {
        assert_eq!(app.fetch(), *expected, "answer {number}");
        let kept = if expected.is_ok() { vec![NEW] } else { vec![] };
        assert_eq!(home.kept(), kept, "answer {number}");
    }

    // Nothing in a request says who asks, or for which version.
    let asked = asked.lock().unwrap();
    assert!(asked[0].starts_with("GET /new/releases.test.json HTTP/1.1\r\n"));
    assert!(asked[1].starts_with(&format!("GET /new/{NEW} HTTP/1.1\r\n")));
    let names = asked[0].lines().filter_map(|line| line.split_once(": "));
    let mut names: Vec<_> = names.map(|(name, _)| name.to_ascii_lowercase()).collect();
    names.sort();
    assert_eq!(names, ["accept", "host", "user-agent"]);
    assert!(asked[0].to_lowercase().contains("user-agent: qaraoke\r\n"));
}

#[test]
fn without_a_network_there_is_no_list() {
    let home = Home::new();
    // Nobody listens there any more.
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    drop(server);
    let app = home.open(Source::Web(address));
    assert_eq!(app.fetch(), Err(UpdateTrouble::NoList));
}

#[test]
fn a_package_that_was_damaged_since_the_last_time_is_loaded_again() {
    let home = Home::new();
    let bytes = home.release();
    let kept = home.0.join("packages").join(NEW);
    fs::write(&kept, "damaged").unwrap();
    assert_eq!(home.open_folder().fetch(), Ok(true));
    assert_eq!(fs::read(kept).unwrap(), bytes);
}

#[test]
fn turned_off_nothing_is_asked_and_a_download_stops() {
    let home = Home::new();
    let bytes = home.release();
    let list = fs::read(home.releases().join("releases.test.json")).unwrap();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let source = Source::Web(format!("http://{}", server.local_addr().unwrap()));
    let app = Arc::new(home.open(source));
    app.set_on(false);
    assert_eq!(app.fetch(), Ok(false));

    app.set_on(true);
    let fetch = thread::spawn({
        let app = app.clone();
        move || app.fetch()
    });
    let (mut asker, _) = server.accept().unwrap();
    read_head(&mut asker);
    asker.write_all(&answer(list.len(), &list)).unwrap();
    let (mut asker, _) = server.accept().unwrap();
    read_head(&mut asker);
    // The first part comes, and the rest only after it was turned off.
    let (first, rest) = bytes.split_at(100);
    asker.write_all(&answer(bytes.len(), first)).unwrap();
    app.set_on(false);
    let _ = asker.write_all(rest);
    assert_eq!(fetch.join().unwrap(), Ok(false));
    assert!(home.kept().is_empty());
}

/// A package with the right SHA-256, but with an app that is not the one in the list.
#[cfg(target_os = "macos")]
#[test]
fn an_app_from_somebody_else_or_an_older_one_is_not_installed() {
    for (name, version) in [("com.example.other", "0.0.2"), (ID, "0.0.1")] {
        let home = Home::new();
        let made = home.0.join("made");
        signature::tests::make_app(&made.join("lib/app"), name, version);
        let package = home.releases().join(NEW);
        pack(&made, &package);
        home.list(&[(NEW, "0.0.2", &fs::read(&package).unwrap())]);
        let app = home.open_folder();
        assert_eq!(app.fetch(), Err(UpdateTrouble::NotSigned), "{name}");
        assert!(home.kept().is_empty());
        app.install();
        assert!(!home.0.join("packages").join(INSTALLING).exists());
    }
}

/// A package can have links, and what they lead to is not part of it.
#[cfg(target_os = "macos")]
#[test]
fn a_link_in_a_package_leads_nowhere() {
    let home = Home::new();
    let (made, outside) = (home.0.join("made"), home.0.join("outside"));
    make_app(&outside.join("app"), "0.0.2");
    fs::create_dir_all(&made).unwrap();
    std::os::unix::fs::symlink(&outside, made.join("lib")).unwrap();
    let package = home.releases().join(NEW);
    // Not as Velopack does it, which has no links in a package.
    let mut ditto = Command::new("/usr/bin/ditto");
    let packed = ditto.args(["-c", "-k"]).args([&made, &package]).status();
    assert!(packed.unwrap().success());
    home.list(&[(NEW, "0.0.2", &fs::read(&package).unwrap())]);
    assert_eq!(home.open_folder().fetch(), Err(UpdateTrouble::NotSigned));
    assert!(outside.join("app/Contents/Info.plist").exists());
}

/// The updater puts the files of every folder in a `lib` into the app, so they must not reach it.
#[cfg(target_os = "macos")]
#[test]
fn the_updater_gets_only_what_was_checked() {
    let home = Home::new();
    home.release();
    let made = home.0.join("made");
    for other in ["lib/other", "mylib/app", "content"] {
        fs::create_dir_all(made.join(other)).unwrap();
        fs::write(made.join(other).join("qaraoke"), "bad").unwrap();
    }
    fs::write(made.join("lib/qaraoke"), "bad").unwrap();
    fs::write(made.join("other.nuspec"), "bad").unwrap();
    let package = home.releases().join(NEW);
    pack(&made, &package);
    home.list(&[(NEW, "0.0.2", &fs::read(&package).unwrap())]);
    assert_eq!(home.open_folder().fetch(), Ok(true));

    let seen = home.0.join("seen");
    bundle::unpack(&home.for_updater(), &seen).unwrap();
    let names = |folder: PathBuf| {
        let entries = fs::read_dir(folder).unwrap();
        let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
        names.sort();
        names
    };
    let about = "dev.fourbite.qaraoke.nuspec";
    assert_eq!(names(seen.clone()), [about, "lib"]);
    let signed = seen.join("lib/app/Contents/Resources/sq.version");
    let about = fs::read(seen.join(about)).unwrap();
    assert_eq!(about, fs::read(signed).unwrap());
    assert_eq!(names(seen.join("lib")), ["app"]);
    // The updater makes the link again.
    let link = seen.join("lib/app/Contents/MacOS/sq.version");
    let target = fs::read_to_string(link.with_extension("version.__symlink")).unwrap();
    assert_eq!(target, "../Resources/sq.version");
    std::os::unix::fs::symlink(target, &link).unwrap();
    fs::remove_file(link.with_extension("version.__symlink")).unwrap();
    let requirement = signature::requirement_of(&home.app().root).unwrap();
    assert!(signature::is_signed(&seen.join("lib/app"), &requirement));
}

/// The updater of these tests writes down what it is told.
#[cfg(unix)]
#[test]
fn the_updater_starts_at_the_end_and_only_with_something_to_install() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    home.release();
    let updater = home.app().updater;
    let script = "#!/bin/sh\necho \"$@\" >\"$0.part\"\nmv \"$0.part\" \"$0.told\"\n";
    fs::write(&updater, script).unwrap();
    fs::set_permissions(&updater, fs::Permissions::from_mode(0o755)).unwrap();
    let told = home.0.join("updater.told");
    let mark = home.0.join("packages").join(INSTALLING);

    let app = home.open_folder();
    app.install();
    assert!(!mark.exists(), "nothing is ready");
    app.fetch().unwrap();
    app.set_on(false);
    app.install();
    assert!(!mark.exists(), "it is turned off");

    app.set_on(true);
    app.fetch().unwrap();
    app.install();
    assert!(mark.exists());
    let end = Instant::now() + Duration::from_secs(20);
    while !told.exists() && Instant::now() < end {
        thread::sleep(Duration::from_millis(10));
    }
    let package = home.for_updater();
    assert!(package.exists());
    let mut expected = format!(
        "apply --silent --norestart --waitPid {} --package {}",
        std::process::id(),
        package.display()
    );
    if cfg!(target_os = "linux") {
        let (root, packages) = (home.app().root, home.app().packages);
        let (root, packages) = (root.display(), packages.display());
        expected += &format!(" --rootDir {root} --packageDir {packages} --log {packages}/log");
    }
    expected.push('\n');
    assert_eq!(fs::read_to_string(told).unwrap(), expected);
}

#[test]
fn an_open_app_keeps_every_other_one_and_the_updater_away() {
    let home = Home::new();
    let app = home.open_folder();
    let second = Installed::new(home.app(), Source::default());
    assert_eq!(second.err(), Some(NoUpdates::Second));
    // That is another Qaraoke and no updater, so nobody waits for it.
    assert!(!home.app().wait_for_updater());
    drop(app);
    assert!(Installed::new(home.app(), Source::default()).is_ok());
}

#[test]
fn an_app_that_is_opened_while_it_is_replaced_waits() {
    let home = Home::new();
    let mark = home.0.join("packages").join(INSTALLING);
    fs::write(&mark, "").unwrap();
    // The updater ended already, or never began.
    assert!(!home.app().wait_for_updater());
    let updater = home.app().lock().unwrap();
    let waiting = thread::spawn({
        let app = home.app();
        move || app.wait_for_updater()
    });
    thread::sleep(Duration::from_millis(300));
    assert!(!waiting.is_finished());
    drop(updater);
    assert!(waiting.join().unwrap(), "it is another app now");
    drop(home.open_folder());
    assert!(!mark.exists());
}

#[cfg(unix)]
#[test]
fn an_app_in_a_folder_that_cannot_be_written_does_not_ask() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    let place = home.0.join("locked");
    let root = place.join("Qaraoke.app");
    fs::create_dir_all(&root).unwrap();
    let app = Found {
        root: root.clone(),
        ..home.app()
    };
    // The updater moves the whole app, and on Windows what is inside its folder.
    let locked = if cfg!(windows) { &root } else { &place };
    let set = |mode| fs::set_permissions(locked, fs::Permissions::from_mode(mode)).unwrap();
    set(0o555);
    let opened = Installed::new(app.clone(), Source::default());
    let obstacles = [&home.0, &place].map(|applications| app.obstacle(applications));
    set(0o755);
    assert!(matches!(
        opened.err(),
        Some(NoUpdates::Misplaced | NoUpdates::Fixed)
    ));
    // Applications is only worth a word where it helps, and never when the app is there already.
    let elsewhere = if cfg!(target_os = "macos") {
        NoUpdates::Misplaced
    } else {
        NoUpdates::Fixed
    };
    assert_eq!(obstacles, [Some(elsewhere), Some(NoUpdates::Fixed)]);
    assert!(Installed::new(app, Source::default()).is_ok());
}

#[cfg(not(target_os = "linux"))]
#[test]
fn velopack_says_which_app_this_is() {
    let home = Home::new();
    let (program, updater, beside) = if cfg!(target_os = "macos") {
        let program = home.0.join("Two.app/Contents/MacOS/qaraoke");
        (program, "UpdateMac", "../Resources")
    } else {
        (home.0.join("two/current/qaraoke.exe"), "../Update.exe", "")
    };
    let find = |program: &Path| Found::new(program, |_| None);
    let folder = program.parent().unwrap();
    fs::create_dir_all(folder.join(beside)).unwrap();
    assert_eq!(find(&program), None);
    fs::write(folder.join(updater), "").unwrap();
    assert_eq!(find(&program), None);
    fs::write(folder.join(beside).join("sq.version"), ABOUT).unwrap();
    let app = find(&program).unwrap();
    assert_eq!(app.version, Version::new(0, 2, 0));
    assert_eq!(app.channel, "osx");
    let root = if cfg!(target_os = "macos") {
        "Two.app"
    } else {
        "two"
    };
    assert_eq!(app.root, home.0.join(root));
    assert_eq!(app.program(), program);
    assert!(app.packages.ends_with("packages"));
    assert_eq!(find(Path::new("qaraoke")), None);
}

const ABOUT: &str = "<package><metadata>\n<id>dev.fourbite.qaraoke</id>\n<version>0.2.0</version>\n\
    <channel>osx</channel></metadata></package>";

#[cfg(target_os = "linux")]
#[test]
fn the_app_is_the_file_that_it_came_out_of() {
    let home = Home::new();
    let (open_at, image) = (home.0.join("mount"), home.0.join("Qaraoke.AppImage"));
    let bin = open_at.join("usr/bin");
    let program = bin.join("qaraoke");
    fs::create_dir_all(&bin).unwrap();
    fs::write(&image, "").unwrap();
    for file in ["qaraoke", "UpdateNix"] {
        fs::write(bin.join(file), "").unwrap();
    }
    let find = |open_at: &Path, image: &Path| {
        let variables = [("APPDIR", open_at), ("APPIMAGE", image)];
        Found::new(&program, |name| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.map(|(_, path)| path.as_os_str().to_owned())
        })
    };
    assert_eq!(find(&open_at, &image), None, "Velopack did not make it");
    fs::write(bin.join("sq.version"), ABOUT).unwrap();
    let app = find(&open_at, &image).unwrap();
    assert_eq!(app.version, Version::new(0, 2, 0));
    assert_eq!((app.root.as_path(), app.program()), (&*image, &*image));
    assert_eq!(app.updater, bin.join("UpdateNix"));
    assert!(
        app.packages
            .ends_with("velopack/dev.fourbite.qaraoke/packages")
    );

    // The variables are there, but from another AppImage that started this program.
    let other = home.0.join("other");
    fs::create_dir_all(&other).unwrap();
    assert_eq!(find(&other, &image), None);
    assert_eq!(find(&open_at, &home.0.join("gone")), None);
    assert_eq!(
        find(&open_at, Path::new("Cargo.toml")),
        None,
        "not a whole path"
    );
    assert_eq!(Found::new(&program, |_| None), None);
}

/// The updater locks with `lockf`, as Python does. A lock of the same kind as ours in this process would prove nothing.
#[cfg(target_os = "linux")]
#[test]
fn the_updater_and_the_app_see_the_locks_of_each_other() {
    let home = Home::new();
    let script = "import fcntl, sys\nfile = open(sys.argv[1], 'a')\n\
        fcntl.lockf(file, fcntl.LOCK_EX | fcntl.LOCK_NB)\nprint('locked', flush=True)\nsys.stdin.read()";
    let updater = || {
        let mut updater = Command::new("python3");
        updater.args(["-c", script]);
        updater.arg(home.app().packages.join(".velopack_lock"));
        updater.stdin(Stdio::piped()).stdout(Stdio::piped());
        updater.stderr(Stdio::null()).spawn().unwrap()
    };
    let app = home.app().lock().unwrap();
    assert!(!updater().wait().unwrap().success());
    drop(app);
    let mut working = updater();
    let mut said = [0; 6];
    working
        .stdout
        .as_mut()
        .unwrap()
        .read_exact(&mut said)
        .unwrap();
    assert!(home.app().lock().is_none());
    drop(working.stdin.take());
    assert!(working.wait().unwrap().success());
    assert!(home.app().lock().is_some());
}
