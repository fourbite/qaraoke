//! Starts the app with its window in a process of its own, to see how long that takes and how much memory
//! it needs.
//!
//! The time is a little longer than what N-1 asks for: the songs are there and the speaker is open too.

use std::{
    cell::Cell,
    error::Error,
    io::{BufRead, BufReader, Write},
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
pub const LAUNCH: &str = "--launch";

/// The first one is often the slowest, because nothing is in the memory of the system yet.
const TIMES: usize = 3;

/// The system draws no frame when the screen is locked, and then nothing is measured.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long the app has to settle before its memory is measured.
const SETTLE: Duration = Duration::from_secs(3);

const READY: &str = "ready";

/// The longest time and the most memory of a few launches.
pub fn measure(
    data_folder: &Path,
    sound_font: &Path,
    report: &mut Report,
) -> Result<Numbers, Box<dyn Error>> {
    let mut all = Vec::new();
    for _ in 0..TIMES {
        let start = Instant::now();
        let mut app = Command::new(std::env::current_exe()?)
            .arg(LAUNCH)
            .args([data_folder, sound_font])
            .stdout(Stdio::piped())
            .spawn()?;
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

/// The other process: the app itself, until it was measured.
pub fn run(data_folder: PathBuf, sound_font: PathBuf) {
    let is_ready = Rc::new(Cell::new(false));
    let hears = is_ready.clone();
    let start = Start {
        data_folder,
        sound_font: Some(sound_font),
        bundled_sound_font: None,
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
