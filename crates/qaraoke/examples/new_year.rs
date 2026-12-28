//! Shows the countdown to the new year from any time, and says when a song would wait.
//!
//! `cargo run --release -p qaraoke --example new_year -- 23:59:45`, with `--full-screen` for the whole
//! display and `--reduce-motion` for the still picture.

use gpui::{
    AppContext, Context, Entity, QuitMode, Render, Subscription, Window, div, prelude::*, relative,
};
use jiff::{ZonedDateTime, civil};
use qaraoke::{
    countdown::{Countdown, system_clock},
    main_window,
    system::System,
    theme, words,
};

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|arg| arg == name);
    let (full_screen, reduce_motion) = (has("--full-screen"), has("--reduce-motion"));
    let start = args.iter().find(|arg| !arg.starts_with("--"));
    let clock = clock_from(start.map_or("23:59:45", String::as_str));

    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            cx.set_reduce_motion(reduce_motion);
            System::default().language.show(cx);
            let window = main_window::open(cx, move |window, cx| {
                if full_screen {
                    window.toggle_fullscreen();
                }
                cx.new(|cx| Below::new(clock, cx))
            });
            cx.spawn(async move |_| window.await.expect("the window opens"))
                .detach();
            cx.activate(true);
        });
}

/// A clock that runs on from this time on 31 December.
fn clock_from(start: &str) -> impl Fn() -> Option<ZonedDateTime> + use<> {
    let start: civil::Time = start.parse().expect("a time such as 23:59:45");
    let now = system_clock().expect("the system says its time zone");
    let start = civil::date(now.year(), 12, 31)
        .to_datetime(start)
        .to_zoned_datetime(now.time_zone().clone())
        .expect("a time on 31 December");
    let ahead = now.duration_until(&start);
    move || system_clock()?.checked_add(ahead).ok()
}

/// Stands in for the screens of the app.
struct Below {
    countdown: Entity<Countdown>,
    _changes: Subscription,
}

impl Below {
    fn new(clock: impl Fn() -> Option<ZonedDateTime> + 'static, cx: &mut Context<Self>) -> Self {
        let countdown = cx.new(|cx| Countdown::new(clock, cx));
        let mut waits = false;
        let changes = cx.observe(&countdown, move |_, countdown, cx| {
            let holds = countdown.read(cx).holds_song();
            if holds != waits {
                waits = holds;
                println!(
                    "{}",
                    if holds {
                        "a song waits"
                    } else {
                        "a song goes on"
                    }
                );
            }
        });
        Self {
            countdown,
            _changes: changes,
        }
    }
}

impl Render for Below {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::background(cx))
            .font_family(theme::FONT)
            .text_size(window.viewport_size().height * 0.12)
            .line_height(relative(theme::LINE_HEIGHT))
            .text_color(theme::text(cx))
            .child(words::APP_NAME)
            .child(self.countdown.clone())
    }
}
