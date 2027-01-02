//! Starts the app with its window in a process of its own, to see how long that takes and how much memory
//! it needs.
//!
//! There are two times. The picker can be used once it is drawn with its songs, and that is what N-1 asks for.
//! The speaker opens after that by itself, and only a song has to wait for it.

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

use gpui::{App, AppContext, Entity, QuitMode, Window};
use qaraoke::{
    log::Event,
    main_window::{self, MainWindow, Start},
    microphones::SystemMicrophones,
    phones::HomeNetwork,
    speakers::SystemSpeakers,
    system::System,
    updates::NoUpdates,
};

use crate::{
    memory,
    report::{Numbers, Report, megabytes},
    stop::Stop,
};

/// The argument for the other process.
const LAUNCH: &str = "--launch";

/// The first one is often the slowest, because nothing is in the memory of the system yet.
const TIMES: usize = 3;

/// The system draws no frame when the screen is locked, and then nothing is measured. An app that ends may take up to
/// 10 seconds for its speaker, and as long for other work.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long the app has to settle before its memory is measured.
const SETTLE: Duration = Duration::from_secs(3);

/// The time between two looks for the speaker, or for the end of the app.
const LOOK_PAUSE: Duration = Duration::from_millis(50);

/// What the app says when the picker was drawn with its songs, and when the speaker is open. The second can
/// come first.
const PICKER: &str = "picker";
const SPEAKER: &str = "speaker";

/// The command that starts this program as the app.
pub fn app(data_folder: &Path, sound_font: &Path) -> io::Result<Command> {
    let mut app = Command::new(std::env::current_exe()?);
    app.arg(LAUNCH).args([data_folder, sound_font]);
    Ok(app)
}

/// The longest time and the most memory of a few launches.
pub fn measure(mut app: Command, report: &mut Report) -> io::Result<Numbers> {
    app.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut all = Vec::new();
    for _ in 0..TIMES {
        let start = Instant::now();
        let mut app = app.spawn()?;
        let one = follow(&mut app, start);
        end(&mut app, PATIENCE)?;
        match one {
            Some(Launch {
                picker,
                speaker,
                memory,
            }) => {
                let memory = megabytes(Some(memory));
                report.line(&format!(
                    "launch: the picker after {picker:.2?}, the speaker after {speaker:.2?}, then {memory} in use"
                ));
            }
            None => {
                report.line("launch: not measured. Is the screen locked, or is there no speaker?");
            }
        }
        all.push(one);
    }
    let all: Option<Vec<_>> = all.into_iter().collect();
    let all = all.unwrap_or_default();
    Ok(Numbers {
        picker: all.iter().map(|one| one.picker).max(),
        memory: all.iter().map(|one| one.memory).max(),
        search: None,
        without_launches: false,
    })
}

/// Lets the app quit, which takes a moment because it lets go of its speaker. Only one that hangs is killed.
fn end(app: &mut Child, patience: Duration) -> io::Result<()> {
    drop(app.stdin.take());
    let start = Instant::now();
    while app.try_wait()?.is_none() {
        if start.elapsed() >= patience {
            app.kill()?;
            app.wait()?;
            return Ok(());
        }
        thread::sleep(LOOK_PAUSE);
    }
    Ok(())
}

/// One start of the app.
struct Launch {
    picker: Duration,
    speaker: Duration,
    memory: u64,
}

fn follow(app: &mut Child, start: Instant) -> Option<Launch> {
    let output = BufReader::new(app.stdout.take()?);
    let (sender, lines) = mpsc::channel();
    thread::spawn(move || {
        for line in output.lines().map_while(Result::ok) {
            let _ = sender.send((Instant::now(), line));
        }
    });
    let next = |lines: &Receiver<(Instant, String)>| lines.recv_timeout(PATIENCE).ok();
    let (first, second) = (next(&lines)?, next(&lines)?);
    let (picker, speaker) = match (first.1.as_str(), second.1.as_str()) {
        (PICKER, SPEAKER) => (first.0, second.0),
        (SPEAKER, PICKER) => (second.0, first.0),
        _ => return None,
    };
    let (_, used) = next(&lines)?;
    Some(Launch {
        picker: picker - start,
        speaker: speaker - start,
        memory: used.parse().ok()?,
    })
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
    let stop = Stop::default();
    stop.on_signals();
    stop.on_end_of_input();
    let has_speaker = Rc::new(Cell::new(false));
    let hears = has_speaker.clone();
    let start = Start {
        data_folder,
        sound_font: Some(sound_font),
        bundled_sound_font: None,
        licenses: None,
        logs: None,
        unfinished: None,
        speakers: Arc::new(SystemSpeakers),
        microphones: Arc::new(SystemMicrophones),
        updates: Err(NoUpdates::Built),
        network: Arc::new(HomeNetwork),
        program_port: 0,
        system: System {
            log: Rc::new(move |event| {
                if matches!(event, Event::SpeakerOpened(_)) && !hears.replace(true) {
                    say(SPEAKER);
                }
            }),
            ..System::default()
        },
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            let window = main_window::open(cx, move |window, cx| {
                let app = cx.new(|cx| MainWindow::new(start, window, cx));
                wait_for_picker(app.clone(), has_speaker, window);
                app
            });
            cx.spawn(async move |_| window.await.expect("the window opens"))
                .detach();
            stop.quit_when(|_| false, cx);
            cx.activate(true);
        });
}

fn wait_for_picker(app: Entity<MainWindow>, has_speaker: Rc<Cell<bool>>, window: &Window) {
    window.on_next_frame(move |window, cx| {
        window.refresh();
        if !app.read(cx).has_library(cx) {
            return wait_for_picker(app, has_speaker, window);
        }
        // This frame is drawn after this. The next one says that it was.
        window.on_next_frame(|_, cx| {
            say(PICKER);
            measure_memory(has_speaker, cx);
        });
    });
}

/// Without a speaker this never ends, and the one who measures has no patience for that.
fn measure_memory(has_speaker: Rc<Cell<bool>>, cx: &App) {
    cx.spawn(async move |cx| {
        while !has_speaker.get() {
            cx.background_executor().timer(LOOK_PAUSE).await;
        }
        cx.background_executor().timer(SETTLE).await;
        say(&memory::used().map_or("unknown".to_owned(), |used| used.to_string()));
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// Nobody may be there to hear it, and that is no reason to end without letting go of the speaker.
fn say(text: &str) {
    let mut output = io::stdout();
    let _ = writeln!(output, "{text}").and_then(|()| output.flush());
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
        let mut app = Command::new("sh")
            .args(["-c", "echo picker; sleep 0.5; echo speaker; echo 5"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let one = follow(&mut app, Instant::now()).unwrap();
        app.wait().unwrap();
        // Half of it, because a busy computer can be late with the first line.
        let between = one.speaker.saturating_sub(one.picker);
        assert!(between >= Duration::from_millis(250), "{between:?}");
    }

    #[cfg(unix)]
    #[test]
    fn the_speaker_may_be_open_before_the_picker_is_drawn() {
        let (numbers, _) = measured("echo speaker; sleep 0.1; echo picker; echo 5");
        let picker = numbers.picker.unwrap();
        assert!(picker >= Duration::from_millis(100), "{picker:?}");
    }

    /// What a script has written into a file after its input was closed, when it had this long.
    #[cfg(unix)]
    fn written_at_the_end(name: &str, script: &str, patience: Duration) -> bool {
        let file = std::env::temp_dir().join(format!("qaraoke-{name}-{}", std::process::id()));
        let mut app = Command::new("sh")
            .args(["-c", script, "sh"])
            .arg(&file)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        end(&mut app, patience).unwrap();
        assert!(app.try_wait().unwrap().is_some(), "it still runs");
        std::fs::remove_file(file).is_ok()
    }

    #[cfg(unix)]
    #[test]
    fn the_app_has_time_to_let_go_and_one_that_hangs_is_killed() {
        let lets_go = "read line; sleep 0.3; touch \"$1\"";
        assert!(written_at_the_end("lets-go", lets_go, PATIENCE));
        let hangs = "read line; exec sleep 60";
        let start = Instant::now();
        assert!(!written_at_the_end("hangs", hangs, LOOK_PAUSE * 4));
        assert!(start.elapsed() < Duration::from_secs(30));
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
