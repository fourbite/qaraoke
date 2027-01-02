// Windows would open a console next to the window. A debug build keeps it for what it prints.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    env,
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    rc::Rc,
    sync::Arc,
};

use gpui::{AppContext, QuitMode};
use qaraoke::{
    log,
    main_window::{self, MainWindow, Start},
    making::{self, Try},
    microphones::SystemMicrophones,
    phones::HomeNetwork,
    speakers::SystemSpeakers,
    system::{System, xdg_folder},
    updates::{Found, Installed, NoUpdates, Source, Updates},
};
use qaraoke_plugins::script::Clock;

const USAGE: &str = "usage: qaraoke [--sound-font FILE] [--updates FOLDER]
       qaraoke --try FOLDER [--sound-font FILE]
       qaraoke --check FOLDER
       qaraoke --pack FOLDER";

fn main() -> Result<ExitCode, &'static str> {
    if let Some(call) = call_of_setup(env::args_os()) {
        if cfg!(windows) && call == REMOVED {
            remove_logs();
        }
        return Ok(ExitCode::SUCCESS);
    }
    #[cfg(windows)]
    use_terminal();
    let options = Options::new(env::args_os()).ok_or(USAGE)?;
    // untested: only the usual start goes on from here, and that opens the window
    if let Some(package) = options.package {
        return work_on(package, options.sound_font);
    }
    // untested: only an installed app is found, and `packaging/try-update.sh` runs that
    let app = env::current_exe()
        .ok()
        .and_then(|program| Found::new(&program, |name| env::var_os(name)));
    // untested: `packaging/try-update.sh` opens an app again while it is replaced
    if let Some(app) = app.as_ref().filter(|app| app.wait_for_updater()) {
        return start_again(app.program()).map(|()| ExitCode::SUCCESS);
    }
    // untested: only the whole app gets here, and `packaging/try-update.sh` runs that
    let updates = app
        .ok_or(NoUpdates::Built)
        .and_then(|app| Installed::new(app, options.updates.clone()));
    let mut start = start(options, updates.map(|updates| Arc::new(updates) as _))?;
    if let Some(folder) = log_folder() {
        start.unfinished = log::start(&folder);
        start.logs = Some(folder);
    }
    run(start);
    Ok(ExitCode::SUCCESS) // untested: the tests never run the whole app
}

fn work_on(package: Package, sound_font: Option<PathBuf>) -> Result<ExitCode, &'static str> {
    let language = System::default().language;
    match package {
        // untested: it opens a window, and the tests of the window start it with the same
        Package::Try(folder) => try_package(folder, sound_font),
        Package::Check(folder) => Ok(say(making::check(&folder, &Clock::default(), language))),
        Package::Pack(folder) => Ok(say(making::pack(&folder, language))),
    }
}

/// A program with a window has no terminal on Windows. This takes the one that it was started from, unless what it says goes into
/// a file or another program.
#[cfg(windows)]
fn use_terminal() {
    use windows::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
    };
    // SAFETY: it asks for a handle that is not closed here.
    let output = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    if output.is_ok_and(|output| output.is_invalid() || output.0.is_null()) {
        // SAFETY: it needs nothing. Without a terminal there it fails, and then nobody reads anything.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

/// Writes what came out, and gives how the program ends. Nobody may read it any more.
fn say(said: Result<String, String>) -> ExitCode {
    let (said, code) = match said {
        Ok(said) => (said, ExitCode::SUCCESS),
        Err(said) => (said, ExitCode::FAILURE),
    };
    let _ = writeln!(std::io::stdout(), "{said}");
    code
}

/// The usual app with a library of its own, so that it changes nothing for the other one, which may be open. It has no log and
/// looks for no update.
// untested: it opens a window, and the tests of the window start it with the same
fn try_package(folder: PathBuf, sound_font: Option<PathBuf>) -> Result<ExitCode, &'static str> {
    let options = Options {
        sound_font,
        ..Options::default()
    };
    let mut start = start(options, Err(NoUpdates::Built))?;
    start.data_folder.push("try");
    let tell = |line: &str| _ = writeln!(std::io::stdout(), "{line}");
    start.trying = Some(Try {
        folder,
        tell: Rc::new(tell),
    });
    run(start);
    Ok(ExitCode::SUCCESS)
}

/// Ends this program for the one that has its place now.
// untested: `packaging/try-update.sh` opens an app again while it is replaced
fn start_again(program: &Path) -> Result<(), &'static str> {
    const FAILED: &str = "the new version does not start";
    let mut app = Command::new(program);
    app.args(env::args_os().skip(1));
    // On macOS the Dock knows the app by its process, which stays the same like this.
    #[cfg(unix)]
    let _ = std::os::unix::process::CommandExt::exec(&mut app);
    app.spawn().map(|_| ()).map_err(|_| FAILED)
}

fn start(
    options: Options,
    updates: Result<Arc<dyn Updates>, NoUpdates>,
) -> Result<Start, &'static str> {
    Ok(Start {
        sound_font: options.sound_font,
        bundled_sound_font: env::current_exe()
            .ok()
            .and_then(|program| in_app(&program, SOUND_FONT)),
        licenses: env::current_exe()
            .ok()
            .and_then(|program| in_app(&program, LICENSES)),
        logs: None,
        unfinished: None,
        data_folder: data_folder().ok_or("there is no home folder to keep the library in")?,
        speakers: Arc::new(SystemSpeakers),
        microphones: Arc::new(SystemMicrophones),
        updates,
        network: Arc::new(HomeNetwork),
        system: System::default(),
        trying: None,
    })
}

fn run(start: Start) {
    gpui_platform::application()
        // One window is the whole app, so closing it ends the app on macOS too.
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx| {
            let window = main_window::open(cx, |window, cx| {
                cx.new(|cx| MainWindow::new(start, window, cx))
            });
            // Without its window the app would run on with nothing to see or close.
            cx.spawn(async move |_| window.await.expect("the main window opens"))
                .detach();
            // This runs after the library is saved, so a crash on the way there is noticed too.
            cx.on_app_quit(|_| async { log::end() }).detach();
            cx.activate(true);
        });
}

/// What Velopack calls the app with before it removes it.
const REMOVED: &str = "uninstall";

/// On Windows, Velopack starts the app when it was installed or updated and before it is removed, and waits
/// for it to end. This gives which of these it is. An error would make the setup say that it failed.
fn call_of_setup(mut args: impl Iterator<Item = OsString>) -> Option<String> {
    let arg = args.nth(1)?.into_string().ok()?;
    arg.strip_prefix("--veloapp-").map(str::to_owned)
}

/// Songs and settings stay when the app is removed, and nothing else does. A file that cannot be deleted must
/// not keep the app from being removed.
fn remove_logs() {
    // Without a place for the data of apps, a path could lead into any folder.
    if let Some(folder) = log_folder().filter(|folder| folder.is_absolute()) {
        let _ = fs::remove_dir_all(folder);
    }
    if let Some(folder) = data_folder().filter(|folder| folder.is_absolute()) {
        remove_setup_logs(&folder.with_file_name("velopack"));
    }
}

/// Velopack writes its logs into one folder for all apps that use it, and leaves them there.
fn remove_setup_logs(folder: &Path) {
    let _ = fs::remove_file(folder.join("velopack_dev.fourbite.qaraoke.log"));
    // Every setup writes into this one.
    let shared = folder.join("velopack.log");
    if fs::read(&shared).is_ok_and(|log| is_only_about_us(&String::from_utf8_lossy(&log))) {
        let _ = fs::remove_file(shared);
    }
    // Only when it is empty.
    let _ = fs::remove_dir(folder);
}

fn is_only_about_us(log: &str) -> bool {
    let mut packages = log
        .lines()
        .filter_map(|line| line.split_once("Package ID: "))
        .map(|(_, id)| id.trim())
        .peekable();
    packages.peek().is_some() && packages.all(|id| id == "dev.fourbite.qaraoke")
}

/// What to do with the folder in which somebody makes a package.
#[derive(Debug, PartialEq, Eq)]
enum Package {
    Try(PathBuf),
    Check(PathBuf),
    Pack(PathBuf),
}

impl Package {
    fn new(name: &str, folder: PathBuf) -> Option<Self> {
        match name {
            "--try" => Some(Self::Try(folder)),
            "--check" => Some(Self::Check(folder)),
            "--pack" => Some(Self::Pack(folder)),
            _ => None,
        }
    }
}

/// What the command line says.
#[derive(Default)]
struct Options {
    package: Option<Package>,
    sound_font: Option<PathBuf>,
    /// A folder in the place of GitHub, to try an update. What is in it goes through the same checks.
    updates: Source,
}

impl Options {
    /// Gives `None` for anything that is not in [`USAGE`]. The first argument is the name of the app.
    fn new(args: impl Iterator<Item = OsString>) -> Option<Self> {
        let mut args = args.skip(1);
        let mut options = Self::default();
        while let Some(name) = args.next() {
            // A SoundFont is kept for the next start, which may be in another folder.
            let path = std::path::absolute(args.next()?).ok()?;
            match name.to_str()? {
                "--sound-font" => options.sound_font = Some(path),
                "--updates" => options.updates = Source::Folder(path),
                name => options.add_package(name, path)?,
            }
        }
        Some(options)
    }

    /// One at a time.
    fn add_package(&mut self, name: &str, folder: PathBuf) -> Option<()> {
        let is_first = self.package.is_none();
        self.package = Some(Package::new(name, folder).filter(|_| is_first)?);
        Some(())
    }
}

/// What the packages have beside the program: a file, and a folder.
const SOUND_FONT: &str = "GeneralUser-GS.sf2";
const LICENSES: &str = "Licenses";

/// The place of a file or folder in the app that this program is part of. It gives `None` for a program
/// that runs by itself. In a bundle of macOS, whether it is there and whole shows when it is opened.
fn in_app(program: &Path, name: &str) -> Option<PathBuf> {
    let folder = program.parent()?;
    let contents = folder.parent();
    let bundle = contents.and_then(Path::parent).and_then(Path::extension);
    if bundle.is_some_and(|ending| ending == "app") {
        return Some(contents?.join("Resources").join(name));
    }
    // On Windows an app is a folder.
    Some(folder.join(name)).filter(|path| path.exists())
}

/// The place that the system has for the data of an app.
fn data_folder() -> Option<PathBuf> {
    let home = env::home_dir();
    let in_home = |folder: &str| Some(home.as_deref()?.join(folder));
    let folder = if cfg!(target_os = "macos") {
        in_home("Library/Application Support")
    } else if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        xdg_folder("XDG_DATA_HOME", ".local/share")
    };
    folder
        .as_deref()
        .map(|folder: &Path| folder.join("Qaraoke"))
}

/// The place that the system has for logs.
fn log_folder() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(env::home_dir()?.join("Library/Logs/Qaraoke"))
    } else if cfg!(windows) {
        Some(data_folder()?.join("logs"))
    } else {
        Some(xdg_folder("XDG_STATE_HOME", ".local/state")?.join("Qaraoke"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Option<PathBuf>> {
        let args = std::iter::once(&"qaraoke").chain(args);
        Options::new(args.map(OsString::from)).map(|options| options.sound_font)
    }

    #[test]
    fn updates_come_from_github_unless_a_folder_is_given() {
        let source = |args: &[&str]| {
            let args = args.iter().map(OsString::from);
            Options::new(args).unwrap().updates
        };
        let Source::Web(address) = source(&["qaraoke"]) else {
            panic!("this is no address");
        };
        assert!(address.starts_with("https://github.com/fourbite/qaraoke/"));
        let both = ["qaraoke", "--updates", "new", "--sound-font", "a.sf2"];
        let folder = env::current_dir().unwrap().join("new");
        assert!(matches!(source(&both), Source::Folder(path) if path == folder));
    }

    #[test]
    fn takes_a_sound_font_and_nothing_else() {
        assert_eq!(parse(&[]), Some(None));
        let file = env::current_dir().unwrap().join("a.sf2");
        assert_eq!(parse(&["--sound-font", "a.sf2"]), Some(Some(file)));
        assert_eq!(parse(&["--sound-font"]), None);
        assert_eq!(parse(&["a.sf2"]), None);
        assert_eq!(parse(&["--sound-fonts", "a.sf2"]), None);
    }

    #[test]
    fn finds_the_files_of_its_app() {
        let program = Path::new("/A/Qaraoke.app/Contents/MacOS/qaraoke");
        let resources = Path::new("/A/Qaraoke.app/Contents/Resources");
        for name in [SOUND_FONT, LICENSES] {
            assert_eq!(in_app(program, name), Some(resources.join(name)));
        }
        for alone in [
            "/code/target/release/qaraoke",
            "/A/MacOS/qaraoke",
            "qaraoke",
        ] {
            assert_eq!(in_app(Path::new(alone), SOUND_FONT), None, "{alone}");
        }
    }

    #[test]
    fn finds_the_files_beside_it_where_an_app_is_a_folder() {
        let folder = env::temp_dir().join(format!("qaraoke-beside-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("qaraoke.exe");
        assert_eq!(in_app(&program, SOUND_FONT), None);
        let (file, licenses) = (folder.join(SOUND_FONT), folder.join(LICENSES));
        fs::write(&file, "sounds").unwrap();
        fs::create_dir(&licenses).unwrap();
        let found = [SOUND_FONT, LICENSES].map(|name| in_app(&program, name));
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, [Some(file), Some(licenses)]);
    }

    #[test]
    fn knows_when_the_setup_calls() {
        let call = |args: &[&str]| call_of_setup(args.iter().map(OsString::from));
        for hook in ["install", "updated", "obsolete", REMOVED] {
            let arg = format!("--veloapp-{hook}");
            assert_eq!(call(&["qaraoke", &arg, "0.2.0"]).as_deref(), Some(hook));
        }
        assert_eq!(call(&["qaraoke"]), None);
        assert_eq!(
            call(&["qaraoke", "--sound-font", "--veloapp-install"]),
            None
        );
    }

    /// What is left in the folder of Velopack after our logs are gone, when its shared one has this text.
    fn left_by_setup(name: &str, shared: &str) -> Vec<OsString> {
        let folder = env::temp_dir().join(format!("qaraoke-setup-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("velopack_dev.fourbite.qaraoke.log"), "ours").unwrap();
        fs::write(folder.join("velopack.log"), shared).unwrap();
        remove_setup_logs(&folder);
        let Ok(files) = fs::read_dir(&folder) else {
            return Vec::new();
        };
        let left = files.map(|file| file.unwrap().file_name()).collect();
        fs::remove_dir_all(&folder).unwrap();
        left
    }

    #[test]
    fn removes_the_logs_of_its_own_setup_and_of_no_other() {
        let ours = "[INFO]     Package ID: dev.fourbite.qaraoke\r\n[INFO] done\r\n";
        let other = "[INFO]     Package ID: dev.fourbite.qaraoke.other\r\n";
        let nothing: [OsString; 0] = [];
        assert_eq!(left_by_setup("ours", &ours.repeat(2)), nothing);
        for (name, text) in [("both", &*format!("{ours}{other}")), ("unknown", "text")] {
            assert_eq!(left_by_setup(name, text), ["velopack.log"], "{name}");
        }
    }

    #[test]
    fn keeps_the_library_in_a_folder_of_its_own() {
        let folder = data_folder().unwrap();
        assert!(folder.is_absolute());
        assert!(folder.ends_with("Qaraoke"));
        assert_eq!(
            start(Options::default(), Err(NoUpdates::Built))
                .unwrap()
                .data_folder,
            folder
        );
    }

    #[test]
    fn keeps_the_log_where_the_system_has_logs() {
        let folder = log_folder().unwrap();
        let end = if cfg!(target_os = "macos") {
            "Library/Logs/Qaraoke"
        } else if cfg!(windows) {
            "Qaraoke/logs"
        } else {
            ".local/state/Qaraoke"
        };
        assert!(folder.is_absolute());
        assert!(folder.ends_with(end), "{}", folder.display());
    }

    #[test]
    fn a_folder_of_a_package_is_tried_checked_or_packed() {
        let package = |args: &[&str]| {
            let args = std::iter::once(&"qaraoke").chain(args);
            Options::new(args.map(OsString::from)).unwrap().package
        };
        let folder = env::current_dir().unwrap().join("stage");
        let wanted = package(&["--sound-font", "a.sf2", "--try", "stage"]);
        assert_eq!(wanted, Some(Package::Try(folder.clone())));
        let wanted = package(&["--check", "stage"]);
        assert_eq!(wanted, Some(Package::Check(folder.clone())));
        assert_eq!(package(&["--pack", "stage"]), Some(Package::Pack(folder)));
        assert_eq!(package(&[]), None);
    }

    #[test]
    fn a_wrong_command_line_is_refused() {
        let two = ["--check", "a", "--pack", "a"];
        for args in [
            &["--help"][..],
            &["--updates"],
            &["--help", "me"],
            &["--try"],
            &two,
        ] {
            assert_eq!(parse(args), None);
        }
    }
}
