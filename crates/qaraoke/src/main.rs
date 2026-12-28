// Windows would open a console next to the window. A debug build keeps it for what it prints.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::{AppContext, QuitMode};
use qaraoke::{
    log,
    main_window::{self, MainWindow, Start},
    speakers::SystemSpeakers,
    system::System,
};

const USAGE: &str = "usage: qaraoke [--sound-font FILE]";

fn main() -> Result<(), &'static str> {
    if let Some(call) = call_of_setup(env::args_os()) {
        if cfg!(windows) && call == REMOVED {
            remove_logs();
        }
        return Ok(());
    }
    let mut start = start(env::args_os())?;
    if let Some(folder) = log_folder() {
        start.unfinished = log::start(&folder);
        start.logs = Some(folder);
    }
    run(start);
    Ok(())
}

fn start(args: impl Iterator<Item = OsString>) -> Result<Start, &'static str> {
    Ok(Start {
        sound_font: sound_font(args).ok_or(USAGE)?,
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
        system: System::default(),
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

/// The file after `--sound-font`, if any. Gives `None` for anything else on the command line, which
/// begins with the name of the app.
fn sound_font(args: impl Iterator<Item = OsString>) -> Option<Option<PathBuf>> {
    match args.collect::<Vec<_>>().as_slice() {
        [_] => Some(None),
        // It is kept for the next start, which may be in another folder.
        [_, name, file] if name == "--sound-font" => std::path::absolute(file).ok().map(Some),
        _ => None,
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
        in_home(".local/share")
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
        Some(env::home_dir()?.join(".local/state/Qaraoke"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Option<PathBuf>> {
        let args = std::iter::once(&"qaraoke").chain(args);
        sound_font(args.map(OsString::from))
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
            start(std::iter::once("qaraoke".into()))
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
    fn a_wrong_command_line_gets_the_right_one() {
        let args = ["qaraoke", "--help"].map(OsString::from).into_iter();
        assert_eq!(start(args).err(), Some(USAGE));
    }
}
