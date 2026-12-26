//! The countdown to the new year, on top of whatever screen is open.

mod fireworks;
mod moment;
mod number;

#[cfg(test)]
mod tests;

use std::{
    rc::Rc,
    time::{Duration, SystemTime},
};

use gpui::{Context, Div, Entity, Pixels, Render, Size, Task, Window, div, prelude::*, relative};
use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};

use crate::{theme, words};
use fireworks::Fireworks;
use moment::{Moment, moment};
use number::number;

type Clock = dyn Fn() -> Option<ZonedDateTime>;

/// The time on this computer. Gives `None` when the system does not say its time zone, because
/// midnight at the wrong hour is worse than none.
///
/// A new time zone can take five minutes to be noticed.
pub fn system_clock() -> Option<ZonedDateTime> {
    let zone = TimeZone::try_system().ok()?;
    let now = Timestamp::try_from(SystemTime::now()).ok()?;
    Some(now.to_zoned_datetime(zone))
}

/// Draws nothing for most of the year.
///
/// It tells its observers when it changes. They ask [`Countdown::holds_song`] then.
pub struct Countdown {
    clock: Rc<Clock>,
    shown: Option<Moment>,
    fireworks: Entity<Fireworks>,
    _ticks: Task<()>,
}

impl Countdown {
    /// `clock` gives the time, in the time zone whose midnight counts.
    pub fn new(
        clock: impl Fn() -> Option<ZonedDateTime> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let clock: Rc<Clock> = Rc::new(clock);
        // It looks every second, all year. One long wait until midnight would be wrong after the
        // computer slept or its clock was changed.
        let ticks = cx.spawn(async move |this, cx| {
            while let Ok(wait) = this.update(cx, Self::look) {
                cx.background_executor().timer(wait).await;
            }
        });
        Self {
            shown: clock().as_ref().and_then(moment),
            fireworks: cx.new(|_| Fireworks::new(clock.clone())),
            clock,
            _ticks: ticks,
        }
    }

    /// Whether a song has to wait now: during the last ten seconds and the greeting.
    pub fn holds_song(&self) -> bool {
        matches!(
            self.shown,
            Some(Moment::Number(_) | Moment::Greeting { .. })
        )
    }

    /// Takes in the time, and gives how long it is until the next full second.
    fn look(&mut self, cx: &mut Context<Self>) -> Duration {
        let now = (self.clock)();
        let shown = now.as_ref().and_then(moment);
        if self.shown != shown {
            self.shown = shown;
            cx.notify();
        }
        let part = now.map(|now| now.subsec_nanosecond()).unwrap_or_default();
        Duration::from_secs(1) - Duration::from_nanos(part as u64)
    }
}

impl Render for Countdown {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let window = window.viewport_size();
        match self.shown {
            None => div(),
            Some(Moment::Small { seconds }) => small(seconds, window),
            Some(Moment::Number(left)) => full_screen().child(number(left)),
            Some(Moment::Greeting { year }) => full_screen()
                .child(self.fireworks.clone())
                .child(greeting(year, window)),
        }
    }
}

/// In the top right corner, because the lyrics can reach the bottom of the window.
fn small(seconds: u32, window: Size<Pixels>) -> Div {
    let text_size = window.height * 0.045;
    div()
        .absolute()
        .top(text_size / 2.)
        .right(text_size / 2.)
        .px(text_size / 2.)
        .rounded_full()
        .bg(theme::background())
        .font_family(theme::FONT)
        .text_size(text_size)
        .line_height(relative(theme::LINE_HEIGHT))
        .text_color(theme::accent())
        .child(words::time(Duration::from_secs(seconds.into())))
}

/// Hides the screen below, also from the mouse.
fn full_screen() -> Div {
    div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::background())
        .font_family(theme::FONT)
}

fn greeting(year: i16, window: Size<Pixels>) -> Div {
    let text_size = (window.height * 0.16).min(window.width * 0.12);
    div()
        .flex()
        .flex_col()
        .items_center()
        .whitespace_nowrap()
        .text_size(text_size)
        .line_height(relative(theme::LINE_HEIGHT))
        .text_color(theme::text())
        .child(words::HAPPY_NEW_YEAR)
        .child(year.to_string())
}
