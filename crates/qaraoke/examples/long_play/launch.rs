//! Starts the app with its window in a process of its own, to see how long that takes and how much memory
//! it needs.
//!
//! The time is a little longer than what N-1 asks for: the songs are there and the speaker is open too.

use std::{
    cell::Cell,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use gpui::{AppContext, QuitMode, Window};
use qaraoke::{
    log::Event,
    main_window::{self, MainWindow, Start},
    speakers::SystemSpeakers,
    system::System,
};

use crate::{
    memory,
    report::{Numbers, Report, megabytes},
};

/// The argument for the other process.
const LAUNCH: &str = "--launch";

/// The first one is often the slowest, because nothing is in the memory of the system yet.
const TIMES: usize = 3;

/// The system draws no frame when the screen is locked, and then nothing is measured.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long the app has to settle before its memory is measured.
const SETTLE: Duration = Duration::from_secs(3);

const READY: &str = "ready";

/// The command that starts this program as the app.
pub fn app(data_folder: &Path, sound_font: &Path) -> io::Result<Command> {
    let mut app = Command::new(std::env::current_exe()?);
    app.arg(LAUNCH).args([data_folder, sound_font]);
    Ok(app)
}

/// The longest time and the most memory of a few launches.
pub fn measure(mut app: Command, report: &mut Report) -> io::Result<Numbers> {
    app.stdout(Stdio::piped());
    let mut all = Vec::new();
    for _ in 0..TIMES {
        let start = Instant::now();
        let mut app = app.spawn()?;
        let one = follow(&mut app, start);
        // It has closed by itself, unless something went wrong.
        let _ = app.kill();
        app.wait()?;
        match one {
            Some((time, used)) => {
                let memory = megabytes(Some(used));
                report.line(&format!("launch: {time:.1?}, then {memory} in use"));
            }
            None => report.line("launch: nothing was drawn. Is the screen locked?"),
        }
        all.push(one);
    }
    let all: Option<Vec<_>> = all.into_iter().collect();
    let all = all.unwrap_or_default();
    Ok(Numbers {
        launch: all.iter().map(|(time, _)| *time).max(),
        memory: all.iter().map(|(_, used)| *used).max(),
        search: None,
    })
}

fn follow(app: &mut Child, start: Instant) -> Option<(Duration, u64)> {
    let output = BufReader::new(app.stdout.take()?);
    let (sender, lines) = mpsc::channel();
    thread::spawn(move || {
        for line in output.lines().map_while(Result::ok) {
            let _ = sender.send((Instant::now(), line));
        }
    });
    let next = |lines: &Receiver<(Instant, String)>| lines.recv_timeout(PATIENCE).ok();
    let (ready, _) = next(&lines).filter(|(_, line)| line == READY)?;
    let (_, used) = next(&lines)?;
    Some((ready - start, used.parse().ok()?))
}

/// The files for the other process, when this is the one.
pub fn is_asked(args: &[String]) -> Option<(PathBuf, PathBuf)> {
    match args {
        [name, data_folder, sound_font] if name == LAUNCH => {
            Some((data_folder.into(), sound_font.into()))
        }
        _ => None,
    }
}

/// The other process: the app itself, until it was measured.
pub fn run(data_folder: PathBuf, sound_font: PathBuf) {
    let is_ready = Rc::new(Cell::new(false));
    let hears = is_ready.clone();
    let start = Start {
        data_folder,
        sound_font: Some(sound_font),
        bundled_sound_font: None,
        licenses: None,
        speakers: Arc::new(SystemSpeakers),
        system: System {
            log: Rc::new(move |event| hears.set(hears.get() || event == Event::SpeakerOpened)),
            ..System::default()
        },
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            let window = main_window::open(cx, move |window, cx| {
                wait_for_picture(is_ready, window);
                cx.new(|cx| MainWindow::new(start, window, cx))
            });
            cx.spawn(async move |_| window.await.expect("the window opens"))
                .detach();
            cx.activate(true);
        });
}

fn wait_for_picture(is_ready: Rc<Cell<bool>>, window: &Window) {
    window.on_next_frame(move |window, _| {
        if !is_ready.get() {
            window.refresh();
            return wait_for_picture(is_ready, window);
        }
        // This frame is drawn after this. The next one says that it was.
        window.on_next_frame(|_, cx| {
            say(READY);
            cx.spawn(async |cx| {
                cx.background_executor().timer(SETTLE).await;
                say(&memory::used().map_or("unknown".to_owned(), |used| used.to_string()));
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
        window.refresh();
    });
}

fn say(text: &str) {
    println!("{text}");
    let _ = std::io::stdout().flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_whole_command_is_a_launch() {
        let command = app(Path::new("data"), Path::new("a.sf2")).unwrap();
        let args = command
            .get_args()
            .map(|arg| arg.to_str().unwrap().to_owned());
        let args: Vec<_> = args.collect();
        assert_eq!(is_asked(&args), Some(("data".into(), "a.sf2".into())));
        assert_eq!(is_asked(&args[..2]), None);
        assert_eq!(is_asked(&["--seed", "1", "2"].map(str::to_owned)), None);
    }

    /// Measures a script in the place of the app.
    #[cfg(unix)]
    fn measured(script: &str) -> (Numbers, String) {
        let mut app = Command::new("sh");
        app.args(["-c", script]);
        let mut report = Report::default();
        let numbers = measure(app, &mut report).unwrap();
        (numbers, report.text)
    }

    #[cfg(unix)]
    #[test]
    fn the_picker_and_the_speaker_have_a_time_each() {
        let (numbers, text) =
            measured("sleep 0.1; echo picker; sleep 0.2; echo speaker; echo 2097152");
        let picker = numbers.picker.unwrap();
        assert!(picker >= Duration::from_millis(100), "{picker:?}");
        assert_eq!(numbers.memory, Some(2 << 20));
        assert_eq!(text.lines().count(), TIMES, "{text}");
        for line in text.lines() {
            let line = line.strip_prefix("launch: the picker after ").unwrap();
            let (picker, line) = line.split_once(", the speaker after ").unwrap();
            let (speaker, memory) = line.split_once(", then ").unwrap();
            assert_ne!(picker, speaker);
            assert_eq!(memory, "2.0 MB in use");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_slow_speaker_does_not_make_the_picker_late() {
        let (numbers, _) = measured("echo picker; sleep 1; echo speaker; echo 5");
        let picker = numbers.picker.unwrap();
        assert!(picker < Duration::from_secs(1), "{picker:?}");
    }

    #[cfg(unix)]
    #[test]
    fn the_speaker_may_be_open_before_the_picker_is_drawn() {
        let (numbers, _) = measured("echo speaker; sleep 0.1; echo picker; echo 5");
        let picker = numbers.picker.unwrap();
        assert!(picker >= Duration::from_millis(100), "{picker:?}");
    }

    #[cfg(unix)]
    #[test]
    fn an_app_that_shows_nothing_is_not_measured() {
        for script in [
            "exit 1",
            "echo broken; echo speaker; echo 5",
            "echo picker; echo 5",
            "echo speaker; echo 5",
            "echo picker; echo speaker",
            "echo picker; echo speaker; echo unknown",
        ] {
            let (numbers, text) = measured(script);
            assert_eq!((numbers.picker, numbers.memory), (None, None), "{script}");
            assert!(text.contains("not measured"), "{text}");
        }
    }
}
