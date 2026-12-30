//! Ends the program early in the same way as at its end: with every speaker let go. macOS keeps the session of a
//! program that ends while its speaker is open.

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use gpui::{App, AsyncApp};

/// The time between two looks.
const LOOK_PAUSE: Duration = Duration::from_millis(100);

/// Whether somebody wants the program to end.
#[derive(Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn ask(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// From now on, Ctrl + C and the end of the session only ask. This works once in a program.
    pub fn on_signals(&self) {
        let stop = self.clone();
        ctrlc::set_handler(move || stop.ask()).expect("nobody else listens for signals");
    }

    /// Whoever started this program closes its input, or is gone.
    pub fn on_end_of_input(&self) {
        let stop = self.clone();
        thread::spawn(move || {
            let _ = io::copy(&mut io::stdin(), &mut io::sink());
            stop.ask();
        });
    }

    /// Quits the app when it is over, or when somebody asks for that.
    pub fn quit_when(self, is_over: impl Fn(&AsyncApp) -> bool + 'static, cx: &App) {
        cx.spawn(async move |cx| {
            while !self.is_asked() && !is_over(cx) {
                cx.background_executor().timer(LOOK_PAUSE).await;
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    }
}
