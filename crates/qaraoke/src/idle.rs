//! The screen for when nobody sings and nobody waits: a clock, and an invitation to start.

use std::{
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{App, Context, Entity, Render, Task, Window, div, prelude::*, relative};
use jiff::ZonedDateTime;

use qaraoke_library::{Night, Song};

use crate::{
    background,
    host::Host,
    phones::Phones,
    theme, title_bar,
    words::{self, Text},
};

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

/// How long people can guess before the title is there.
const TITLE_AFTER: Duration = Duration::from_secs(10);

/// How long a song to guess stays.
const GUESS_FOR: Duration = Duration::from_secs(60);

/// The least width for a song to guess, as a part of the window. The place that is left is for moving.
const WIDTH: f32 = 0.6;

/// The most for the line that asks for a name. There is room for the code for phones beside it.
const INVITATION_WIDTH: f32 = 0.7;

/// After fewer songs there is nothing to look back at.
const SONGS_TO_LOOK_BACK_AT: usize = 3;

/// Moves slowly, so that nothing burns into a television.
pub struct Idle {
    /// Gives `None` when the system does not say its time zone.
    clock: Rc<dyn Fn() -> Option<ZonedDateTime>>,
    /// While Enter sings the song in it.
    offer: Option<Offer>,
    /// Whether people guess songs here. A line has its place then, also while there is none.
    lets_guess: bool,
    /// Whose code is next to the clock while they can join.
    phones: Option<Entity<Phones>>,
    since: Instant,
    /// Since when it stands still.
    rests: Option<Instant>,
    /// `None` while it stands still.
    frames: Option<Task<()>>,
}

struct Offer {
    host: Entity<Host>,
    /// The one of the clock in which the song was chosen.
    minute: i64,
    /// There is none when every song was sung lately.
    song: Option<Arc<Song>>,
    /// What people guess it by. `None` when no song has a line that says enough, or nobody wants to guess.
    line: Option<String>,
    since: Instant,
}

impl Idle {
    pub fn new(
        clock: Rc<dyn Fn() -> Option<ZonedDateTime>>,
        lets_guess: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            clock,
            offer: None,
            lets_guess,
            phones: None,
            since: cx.background_executor().now(),
            rests: None,
            frames: Some(Self::keep_drawing(cx)),
        }
    }

    pub fn with_phones(mut self, phones: Entity<Phones>) -> Self {
        self.phones = Some(phones);
        self
    }

    fn keep_drawing(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            // Not with the frames of the display, which can be 120 a second for a whole night.
            while let Ok(pause) = this.update(cx, |this, cx| {
                this.renew_offer(cx);
                cx.notify();
                if cx.reduce_motion() {
                    STILL_FRAME
                } else {
                    FRAME
                }
            }) {
                cx.background_executor().timer(pause).await;
            }
        })
    }

    /// Offers a song of this host, another one each minute.
    pub fn begin_offers(&mut self, host: Entity<Host>, cx: &mut Context<Self>) {
        self.lets_guess = host.read(cx).lets_guess();
        self.offer = Some(Offer::new(host, cx));
        cx.notify();
    }

    /// Gives the song that was offered. After a rest there is none, and the clock moves again.
    pub fn end_offers(&mut self, cx: &mut Context<Self>) -> Option<PathBuf> {
        cx.notify();
        if let Some(rest) = self.rests.take() {
            // It goes on from where it is.
            self.since += cx.background_executor().now() - rest;
            self.frames = Some(Self::keep_drawing(cx));
        }
        let song = self.offer.take()?.song?;
        Some(song.path.clone())
    }

    /// Whether there is something to play. People look at it without touching the computer.
    pub fn is_played(&self) -> bool {
        self.lets_guess && self.rests.is_none()
    }

    /// Nobody plays any more, so nothing is drawn from now on. The time goes too, because a clock that stands
    /// still is wrong, and so does the song, because Enter must not sing what nobody sees.
    pub fn rest(&mut self, cx: &mut Context<Self>) {
        self.offer = None;
        self.rests = Some(cx.background_executor().now());
        self.frames = None;
        cx.notify();
    }

    /// The line of the song to guess.
    pub fn line(&self) -> Option<&str> {
        self.offer.as_ref()?.line.as_deref()
    }

    /// What it says about the song that Enter sings: its title, or a question while people guess.
    pub fn about_song(&self, cx: &App) -> Option<Text<String>> {
        let offer = self.offer.as_ref()?;
        let song = offer.song.as_ref()?;
        let is_asked = offer.line.is_some() && offer.age(cx) < TITLE_AFTER;
        Some(if is_asked {
            words::WHICH_SONG.into()
        } else {
            words::offer(&song.title)
        })
    }

    /// The song that somebody asked for from a phone, while it waits for an Enter. It takes the place of the offer.
    pub fn wish(&self, cx: &App) -> Option<Text<String>> {
        let host = self.offer.as_ref()?.host.read(cx);
        let next = host.next_song().filter(|_| host.is_silent())?;
        let title = host.title(&next.path);
        Some(words::wish(next.singer.as_deref(), &title))
    }

    /// Where the clock is now, as [`place`] has it.
    pub fn place(&self, cx: &App) -> (f32, f32) {
        let now = self.rests.unwrap_or(cx.background_executor().now());
        place(now - self.since, cx.reduce_motion())
    }

    /// Whether it says how to see the summary of the night. Somebody has to be able to read what the keys
    /// do, as with the offer.
    pub fn looks_back(&self, cx: &App) -> bool {
        let night = |offer: &Offer| offer.host.read(cx).night().map(Night::songs);
        let songs = self.offer.as_ref().and_then(night);
        songs.is_some_and(|songs| songs >= SONGS_TO_LOOK_BACK_AT)
    }

    fn renew_offer(&mut self, cx: &App) {
        if let Some(offer) = self.offer.as_mut().filter(|offer| offer.is_over(cx)) {
            *offer = Offer::new(offer.host.clone(), cx);
        }
    }

    /// The song that Enter sings now.
    pub fn offered(&self) -> Option<&Arc<Song>> {
        self.offer.as_ref()?.song.as_ref()
    }
}

impl Offer {
    fn new(host: Entity<Host>, cx: &App) -> Self {
        let songs = host.read(cx);
        let puzzle = songs.lets_guess().then(|| songs.puzzle()).flatten();
        let (song, line) = match puzzle {
            Some((song, line)) => (Some(song), Some(line.to_owned())),
            None => (songs.suggestion(), None),
        };
        Self {
            minute: songs.minute(),
            song,
            line,
            since: cx.background_executor().now(),
            host,
        }
    }

    fn age(&self, cx: &App) -> Duration {
        cx.background_executor().now() - self.since
    }

    /// In the next minute, or when the song cannot be sung any more. Until then it stays, whatever comes into
    /// the library, so that Enter sings the one that was read. A song to guess has a minute of its own, because
    /// one that came just before the next minute would go without its title.
    fn is_over(&self, cx: &App) -> bool {
        let host = self.host.read(cx);
        let is_away = |song: &Arc<Song>| host.song(&song.path).is_none_or(|it| !it.is_available);
        let is_old = match self.line {
            Some(_) => self.age(cx) >= GUESS_FOR,
            None => self.minute != host.minute(),
        };
        is_old || self.song.as_ref().is_some_and(is_away)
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
        let height = title_bar::room(window).height;
        let (x, y) = self.place(cx);
        let time = (self.clock)().map(|now| words::clock(now.hour(), now.minute()));
        let wish = self.wish(cx).map(|wish| wish.get(cx).to_owned());
        let about_song = match wish {
            Some(_) => Some(words::START_WISH.into()),
            None => self.about_song(cx),
        };
        // It always has this place and never makes the text wider, because the clock would jump then.
        let one_line = |size: f32| {
            div()
                .relative()
                .w_full()
                .h(height * size * theme::LINE_HEIGHT)
                .text_size(height * size)
        };
        let inside = |name: &'static str, text: String| {
            div()
                .debug_selector(move || name.to_owned())
                .absolute()
                .inset_0()
                .truncate()
                .text_center()
                .child(text)
        };
        let invitation = words::said(words::INVITATION, cx);
        let room = title_bar::room(window).width * INVITATION_WIDTH;
        let invitation_size =
            theme::fitting(&invitation, height * 0.05, height * 0.03, room, window, cx);
        let has_line = self.lets_guess || wish.is_some();
        let line = wish.or_else(|| self.line().map(str::to_owned));
        let line = line.map(|line| inside("line", line));
        let space = |part: f32| div().flex_basis(relative(0.)).flex_grow(part);
        let content = div()
            .debug_selector(|| "idle".to_owned())
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .whitespace_nowrap()
            .when(has_line, |content| {
                content.min_w(title_bar::room(window).width * WIDTH)
            })
            .children(time.map(|time| {
                div()
                    .when(self.rests.is_some(), |time| time.invisible())
                    .text_size(height * 0.25)
                    .line_height(relative(1.2))
                    .child(time)
            }))
            .child(
                div()
                    .debug_selector(|| "invitation".to_owned())
                    .max_w(room)
                    .whitespace_normal()
                    .text_center()
                    .text_size(invitation_size)
                    .text_color(theme::muted(cx))
                    .child(invitation),
            )
            .children(has_line.then(|| one_line(0.045).mt(height * 0.02).children(line)))
            .child(
                one_line(0.035)
                    .h(height * 0.05 * theme::LINE_HEIGHT)
                    .children(about_song.map(|text| inside("offer", text.get(cx)))),
            )
            .child(
                // It has its place also when it does not show, for the same reason.
                div()
                    .text_size(height * 0.035)
                    .text_color(theme::muted(cx))
                    .map(|line| {
                        if self.looks_back(cx) {
                            line.debug_selector(|| "look back".to_owned())
                        } else {
                            line.invisible()
                        }
                    })
                    .child(words::LOOK_BACK.get(cx)),
            );
        // It moves with the clock, or it would burn into a television. A rest leaves only one line.
        let phones = self.phones.as_ref().filter(|_| self.rests.is_none());
        let phones = phones.and_then(|phones| phones.read(cx).invite(window, cx));
        let content = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(height * 0.03)
            .child(content)
            .children(phones);
        background::behind(cx)
            .flex()
            .flex_col()
            .p(height * 0.03)
            // The small time of the new year has its corner above.
            .pt(height * 0.12)
            .font(theme::text_font(cx))
            .line_height(relative(theme::LINE_HEIGHT))
            .text_color(theme::text(cx))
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

    /// How often it is drawn in ten seconds, on a display with a thousand frames a second.
    fn frames(reduces_motion: bool, rests: bool) -> usize {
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
        let idle = cx.update(|cx| cx.new(|cx| Idle::new(clock, true, cx)));
        let shown = idle.clone();
        let window = cx.update(|cx| cx.open_window(Default::default(), move |_, _| shown));
        for millisecond in 0..11_000 {
            if millisecond == 1000 {
                if rests {
                    cx.update(|cx| idle.update(cx, Idle::rest));
                    cx.run_until_parked_with_frame();
                }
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
        let moving = frames(false, false);
        assert!((250..=300).contains(&moving), "{moving}");
        assert_eq!(frames(true, false), 10);
    }

    #[test]
    fn it_is_not_drawn_while_it_rests() {
        assert_eq!([false, true].map(|reduces| frames(reduces, true)), [0, 0]);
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
