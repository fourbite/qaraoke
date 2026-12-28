// Windows would open a console next to the window. A debug build keeps it for what it prints.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    env,
    ffi::OsString,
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
    if is_from_setup(env::args_os()) {
        return Ok(());
    }
    let start = start(env::args_os())?;
    if let Some(folder) = log_folder() {
        log::start(&folder);
    }
    run(start);
    Ok(())
}

fn start(args: impl Iterator<Item = OsString>) -> Result<Start, &'static str> {
    Ok(Start {
        sound_font: sound_font(args).ok_or(USAGE)?,
        bundled_sound_font: env::current_exe()
            .ok()
            .and_then(|program| bundled_sound_font(&program)),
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

/// On Windows, Velopack starts the app when it was installed or updated and before it is removed, and waits
/// for it to end. There is nothing to do then, but an error would make the setup say that it failed.
fn is_from_setup(mut args: impl Iterator<Item = OsString>) -> bool {
    args.nth(1)
        .is_some_and(|arg| arg.to_string_lossy().starts_with("--veloapp-"))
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

/// The place of the SoundFont in the app that this program is part of. It gives `None` for a program
/// that runs by itself. In a bundle of macOS, whether the file is there and whole shows when it is opened.
fn bundled_sound_font(program: &Path) -> Option<PathBuf> {
    const FILE: &str = "GeneralUser-GS.sf2";
    let folder = program.parent()?;
    let contents = folder.parent();
    let bundle = contents.and_then(Path::parent).and_then(Path::extension);
    if bundle.is_some_and(|ending| ending == "app") {
        return Some(contents?.join("Resources").join(FILE));
    }
    // On Windows an app is a folder.
    Some(folder.join(FILE)).filter(|file| file.is_file())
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
    fn finds_the_sound_font_of_its_app() {
        let in_app = bundled_sound_font(Path::new("/A/Qaraoke.app/Contents/MacOS/qaraoke"));
        let file = "/A/Qaraoke.app/Contents/Resources/GeneralUser-GS.sf2";
        assert_eq!(in_app, Some(file.into()));
        for alone in [
            "/code/target/release/qaraoke",
            "/A/MacOS/qaraoke",
            "qaraoke",
        ] {
            assert_eq!(bundled_sound_font(Path::new(alone)), None, "{alone}");
        }
    }

    #[test]
    fn finds_the_sound_font_beside_it_where_an_app_is_a_folder() {
        let folder = env::temp_dir().join(format!("qaraoke-beside-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("qaraoke.exe");
        assert_eq!(bundled_sound_font(&program), None);
        let file = folder.join("GeneralUser-GS.sf2");
        std::fs::write(&file, "sounds").unwrap();
        let found = bundled_sound_font(&program);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, Some(file));
    }

    #[test]
    fn knows_when_the_setup_calls() {
        let is_call = |args: &[&str]| is_from_setup(args.iter().map(OsString::from));
        for hook in ["install", "updated", "obsolete", "uninstall"] {
            let hook = format!("--veloapp-{hook}");
            assert!(is_call(&["qaraoke", &hook, "0.2.0"]), "{hook}");
        }
        assert!(!is_call(&["qaraoke"]));
        assert!(!is_call(&["qaraoke", "--sound-font", "--veloapp-install"]));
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
