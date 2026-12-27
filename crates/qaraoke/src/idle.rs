//! The screen for when nobody sings and nobody waits: a clock, and an invitation to start.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{Context, Render, Task, Window, div, prelude::*, relative};
use jiff::ZonedDateTime;

use crate::{theme, words};

/// Between two pictures, a little more than a thirtieth of a second.
const FRAME: Duration = Duration::from_millis(34);

/// Between two pictures when the user asked for less motion.
const STILL_FRAME: Duration = Duration::from_secs(1);

/// How long the clock stays at one place then.
const STILL: u64 = 60;

/// Seconds for the way across the window and back, and for the way down and up. They have no common
/// divisor, so that it takes hours until the clock goes the same way again.
const ACROSS: f32 = 211.;
const DOWN: f32 = 137.;

/// Moves slowly, so that nothing burns into a television.
pub struct Idle {
    /// Gives `None` when the system does not say its time zone.
    clock: Rc<dyn Fn() -> Option<ZonedDateTime>>,
    since: Instant,
    _frames: Task<()>,
}

impl Idle {
    pub fn new(clock: Rc<dyn Fn() -> Option<ZonedDateTime>>, cx: &mut Context<Self>) -> Self {
        let frames = cx.spawn(async move |this, cx| {
            // Not with the frames of the display, which can be 120 a second for a whole night.
            while let Ok(pause) = this.update(cx, |_, cx| {
                cx.notify();
                if cx.reduce_motion() {
                    STILL_FRAME
                } else {
                    FRAME
                }
            }) {
                cx.background_executor().timer(pause).await;
            }
        });
        Self {
            clock,
            since: cx.background_executor().now(),
            _frames: frames,
        }
    }
}

/// How far the clock is from the left and from the top of its room, each from 0 to 1.
fn place(since: Duration, stands_still: bool) -> (f32, f32) {
    let seconds = if stands_still {
        (since.as_secs() / STILL * STILL) as f32
    } else {
        since.as_secs_f32()
    };
    // It starts in the middle of both ways.
    let along = |way: f32| 1. - (2. * (seconds / way + 0.25).fract() - 1.).abs();
    (along(ACROSS), along(DOWN))
}

impl Render for Idle {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = window.viewport_size().height;
        let since = cx.background_executor().now() - self.since;
        let (x, y) = place(since, cx.reduce_motion());
        let time = (self.clock)().map(|now| words::clock(now.hour(), now.minute()));
        let space = |part: f32| div().flex_basis(relative(0.)).flex_grow(part);
        let content = div()
            .debug_selector(|| "idle".to_owned())
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .whitespace_nowrap()
            .children(time.map(|time| {
                div()
                    .text_size(height * 0.25)
                    .line_height(relative(1.2))
                    .child(time)
            }))
            .child(
                div()
                    .text_size(height * 0.05)
                    .text_color(theme::muted())
                    .child(words::INVITATION),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .p(height * 0.03)
            // The small time of the new year has its corner above.
            .pt(height * 0.12)
            .bg(theme::background())
            .font_family(theme::FONT)
            .line_height(relative(theme::LINE_HEIGHT))
            .text_color(theme::text())
            .child(space(y))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .child(space(x))
                    .child(content)
                    .child(space(1. - x)),
            )
            .child(space(1. - y))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{AppContext, TestAppContext};

    use super::*;

    /// How often it is drawn in the second after a while, on a display with a thousand frames a second.
    fn frames(reduces_motion: bool) -> usize {
        let cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .build();
        let drawn = Rc::new(Cell::new(0));
        let count = drawn.clone();
        let clock = Rc::new(move || {
            count.set(count.get() + 1);
            None
        });
        cx.update(|cx| cx.set_reduce_motion(reduces_motion));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| Idle::new(clock, cx))
            })
        });
        for millisecond in 0..3000 {
            if millisecond == 2000 {
                drawn.set(0);
            }
            cx.advance_clock(Duration::from_millis(1));
            cx.run_until_parked_with_frame();
        }
        drop(window);
        drawn.get()
    }

    #[test]
    fn it_is_drawn_at_most_thirty_times_a_second() {
        let moving = frames(false);
        assert!((25..=30).contains(&moving), "{moving}");
        assert_eq!(frames(true), 1);
    }

    fn at(seconds: f32) -> (f32, f32) {
        place(Duration::from_secs_f32(seconds), false)
    }

    #[test]
    fn the_clock_starts_in_the_middle_and_moves_to_every_side() {
        assert_eq!(at(0.), (0.5, 0.5));
        let is_close = |a: f32, b: f32| assert!((a - b).abs() < 0.001, "{a} and not {b}");
        is_close(at(ACROSS / 4.).0, 1.);
        is_close(at(ACROSS / 2.).0, 0.5);
        is_close(at(ACROSS * 0.75).0, 0.);
        is_close(at(DOWN / 4.).1, 1.);
        is_close(at(DOWN * 0.75).1, 0.);
    }

    #[test]
    fn the_clock_never_jumps_or_stands_still() {
        for second in 0..1000 {
            let (before, after) = (at(second as f32), at(second as f32 + 1.));
            let far = (after.0 - before.0).abs().max((after.1 - before.1).abs());
            assert!((0.002..0.02).contains(&far), "{far} after {second}");
        }
    }

    #[test]
    fn with_less_motion_the_clock_takes_another_place_every_minute() {
        let at = |seconds| place(Duration::from_secs(seconds), true);
        assert_eq!(at(0), at(59));
        assert_ne!(at(59), at(60));
        assert_eq!(at(60), at(119));
    }
}
