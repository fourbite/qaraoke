//! The countdown to the new year, on top of whatever screen is open.

mod fireworks;
mod moment;
mod number;

#[cfg(test)]
mod tests;

use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, SystemTime},
};

use gpui::{
    App, Context, Div, Entity, Pixels, Point, Render, Size, Task, Window, div, point, prelude::*,
    relative,
};
use jiff::{SignedDuration, Timestamp, ZonedDateTime, tz::TimeZone};

use crate::{theme, title_bar, words};
use fireworks::Fireworks;
use moment::{Moment, moment, until_numbers};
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
    is_on: bool,
    /// How far the clock of a try is ahead of the real one, while somebody tries the countdown.
    ahead: Rc<Cell<Option<SignedDuration>>>,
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
        let ahead = Rc::new(Cell::new(None::<SignedDuration>));
        let (real, by) = (clock.clone(), ahead.clone());
        let shown_clock = move || real()?.checked_add(by.get().unwrap_or_default()).ok();
        Self {
            shown: clock().as_ref().and_then(moment),
            fireworks: cx.new(|_| Fireworks::new(Rc::new(shown_clock))),
            clock,
            is_on: true,
            ahead,
            _ticks: Self::tick(cx),
        }
    }

    /// Looks every second, all year. One long wait until midnight would be wrong after the computer
    /// slept or its clock was changed.
    fn tick(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while let Ok(wait) = this.update(cx, Self::look) {
                cx.background_executor().timer(wait).await;
            }
        })
    }

    pub fn is_on(&self) -> bool {
        self.is_on
    }

    pub fn set_on(&mut self, is_on: bool, cx: &mut Context<Self>) {
        self.is_on = is_on;
        self.look(cx);
    }

    /// Shows the last ten seconds and the greeting now, also when the countdown is off. When it does
    /// already, that ends.
    ///
    /// Does nothing when the system does not say its time zone.
    pub fn toggle_try(&mut self, cx: &mut Context<Self>) {
        self.ahead.set(match self.ahead.get() {
            Some(_) => None,
            None => (self.clock)().as_ref().and_then(until_numbers),
        });
        self.look(cx);
        // Its seconds do not start when the real ones do.
        self._ticks = Self::tick(cx);
    }

    /// Whether a song has to wait now: during the last ten seconds and the greeting.
    pub fn holds_song(&self) -> bool {
        self.shown.is_some_and(Moment::fills_screen)
    }

    /// Whether these are the last ten seconds.
    pub fn is_counting(&self) -> bool {
        matches!(self.shown, Some(Moment::Number(_)))
    }

    /// Whether there is something to see.
    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// Where a sign can stand in the free corner: its distance from the right end of the window, and how far
    /// down its middle is. It makes room for the small time.
    pub fn beside(&self, window: Size<Pixels>) -> Point<Pixels> {
        let text_size = small_text_size(window);
        let right = if self.is_shown() { 3.75 } else { 0.5 };
        point(text_size * right, text_size * 1.25)
    }

    /// Takes in the time, and gives how long it is until the next full second.
    fn look(&mut self, cx: &mut Context<Self>) -> Duration {
        let now = (self.clock)();
        let real = now.as_ref().filter(|_| self.is_on).and_then(moment);
        // The new year does not wait for somebody who tries it.
        let ahead = self
            .ahead
            .get()
            .filter(|_| !real.is_some_and(Moment::fills_screen));
        let tried_at = now
            .as_ref()
            .zip(ahead)
            .and_then(|(now, ahead)| now.checked_add(ahead).ok());
        let tried = tried_at.as_ref().and_then(moment);
        // It ends with the greeting.
        self.ahead.set(ahead.filter(|_| tried.is_some()));

        let shown = tried.or(real);
        if self.shown != shown {
            self.shown = shown;
            cx.notify();
        }
        let waits = [now, tried_at].into_iter().flatten().map(until_full_second);
        waits.min().unwrap_or(Duration::from_secs(1))
    }
}

fn until_full_second(now: ZonedDateTime) -> Duration {
    Duration::from_secs(1) - Duration::from_nanos(now.subsec_nanosecond() as u64)
}

impl Render for Countdown {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = title_bar::room(window);
        match self.shown {
            None => div(),
            Some(Moment::Small { seconds }) => small(seconds, room, cx),
            Some(Moment::Number(left)) => full_screen(cx).child(number(left)),
            Some(Moment::Greeting { year }) => full_screen(cx)
                .child(self.fireworks.clone())
                .child(greeting(year, window, cx)),
        }
    }
}

/// The width that every screen leaves free at the right end of its top, also when nothing is there, so
/// that nothing moves when the small time or the sign that the app listens comes.
pub fn corner(window: Size<Pixels>) -> Pixels {
    small_text_size(window) * 5.
}

fn small_text_size(window: Size<Pixels>) -> Pixels {
    window.height * 0.045
}

/// In the top right corner, because the lyrics can reach the bottom of the window.
fn small(seconds: u32, window: Size<Pixels>, cx: &App) -> Div {
    let text_size = small_text_size(window);
    div()
        .absolute()
        .top(text_size / 2.)
        .right(text_size / 2.)
        .px(text_size / 2.)
        .rounded_full()
        .bg(theme::background(cx))
        .font(theme::text_font(cx))
        .text_size(text_size)
        .line_height(relative(theme::LINE_HEIGHT))
        .text_color(theme::accent(cx))
        .child(words::time(Duration::from_secs(seconds.into())))
}

/// Hides the screen below, also from the mouse.
fn full_screen(cx: &App) -> Div {
    div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::background(cx))
        .font(theme::text_font(cx))
}

/// One of a look can be longer. It gets smaller, and has more than one line when it would be too small to read.
fn greeting_line(text_size: Pixels, window: &Window, cx: &App) -> Div {
    let text = words::said(words::HAPPY_NEW_YEAR, cx);
    let room = title_bar::room(window);
    let (wide, smallest) = (room.width * 0.9, room.height * 0.06);
    div()
        .debug_selector(|| "greeting".to_owned())
        .max_w(wide)
        .whitespace_normal()
        .text_center()
        .text_size(theme::fitting(&text, text_size, smallest, wide, window, cx))
        .child(text)
}

fn greeting(year: i16, window: &Window, cx: &App) -> Div {
    let room = title_bar::room(window);
    let text_size = (room.height * 0.16).min(room.width * 0.115);
    div()
        .flex()
        .flex_col()
        .items_center()
        .whitespace_nowrap()
        .text_size(text_size)
        .line_height(relative(theme::LINE_HEIGHT))
        .text_color(theme::text(cx))
        .child(greeting_line(text_size, window, cx))
        .child(words::year(year).get(cx))
}
