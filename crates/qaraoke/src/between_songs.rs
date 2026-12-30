//! The break between two songs: time to hand over the microphone.

use std::time::Duration;

use gpui::{Context, Entity, Pixels, Render, Task, Window, div, prelude::*, relative};

use crate::{
    background,
    countdown::Countdown,
    countdown::corner,
    host::Host,
    phones::Phones,
    picker::rows::hint,
    player::Player,
    theme, title_bar,
    words::{self, Text},
};

/// In seconds.
const LENGTH: u32 = 10;

/// Counts down, and then lets the first song that waits start.
///
/// It goes on until that song is on, so that a song that does not open leaves no silence behind.
/// Whoever made it ends it then.
pub struct Break {
    host: Entity<Host>,
    player: Entity<Player>,
    countdown: Entity<Countdown>,
    phones: Entity<Phones>,
    /// Seconds.
    left: u32,
    /// Somebody needs more time.
    is_waiting: bool,
    _ticks: Task<()>,
}

impl Break {
    pub fn new(
        host: Entity<Host>,
        player: Entity<Player>,
        countdown: Entity<Countdown>,
        phones: Entity<Phones>,
        cx: &mut Context<Self>,
    ) -> Self {
        // An old code goes at once.
        cx.observe(&phones, |_, _, cx| cx.notify()).detach();
        Self {
            host,
            player,
            countdown,
            phones,
            left: LENGTH,
            is_waiting: false,
            _ticks: Self::tick(cx),
        }
    }

    fn tick(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, Self::count).is_err() {
                    return;
                }
            }
        })
    }

    fn count(&mut self, cx: &mut Context<Self>) {
        // Nobody sees it behind the last seconds of the year. A song that somebody chose may not open,
        // and then the count goes on.
        let is_held =
            self.countdown.read(cx).holds_song() || self.host.read(cx).opening_title().is_some();
        if self.is_waiting || is_held {
            return;
        }
        self.left = self.left.saturating_sub(1);
        // Also when it was zero already: a song that somebody chose at that moment did not open.
        if self.left == 0 {
            self.start_now(cx);
        }
        cx.notify();
    }

    pub fn start_now(&mut self, cx: &mut Context<Self>) {
        (self.left, self.is_waiting) = (0, false);
        self.host.update(cx, Host::sing_next);
        cx.notify();
    }

    /// Waits until this is called again, and then counts on.
    pub fn toggle_wait(&mut self, cx: &mut Context<Self>) {
        self.is_waiting = !self.is_waiting;
        self._ticks = Self::tick(cx);
        cx.notify();
    }

    /// The key that makes it wait, and what that does now.
    pub fn wait_hint(is_waiting: bool) -> (&'static str, Text) {
        let does = if is_waiting {
            words::COUNT_ON
        } else {
            words::WAIT
        };
        (words::SPACE_KEY, does)
    }

    pub fn is_waiting(&self) -> bool {
        self.is_waiting
    }

    pub fn seconds_left(&self) -> u32 {
        self.left
    }

    /// How much of it is over, from 0 to 1.
    pub fn part(&self) -> f32 {
        1. - self.left as f32 / LENGTH as f32
    }
}

impl Render for Break {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = title_bar::room(window);
        let text_size = theme::text_size(viewport);
        let host = self.host.read(cx);
        let next = host.next_song();
        let title = next.map(|entry| host.title(&entry.path));
        let artist = next.and_then(|entry| host.song(&entry.path)?.artist.clone());
        let opening = host.opening_title();
        let singer = host.next_singer().map(words::next_singer);
        let color = if self.is_waiting {
            theme::muted(cx)
        } else {
            theme::accent(cx)
        };
        let (wait_key, wait) = Self::wait_hint(self.is_waiting);
        let line = |text: String, size: Pixels| {
            div()
                .max_w_full()
                .text_size(size)
                .text_center()
                .line_clamp(2)
                .child(text)
        };
        let heading = match (self.player.read(cx).trouble(), &opening) {
            // The speaker may be back when the next song starts.
            (Some(trouble), _) => div()
                .text_color(theme::danger(cx))
                .child(words::trouble(trouble).get(cx)),
            (None, Some(_)) => div()
                .text_color(theme::muted(cx))
                .child(words::OPENING.get(cx)),
            (None, None) if singer.is_some() => div(),
            (None, None) => div()
                .debug_selector(|| "next song".to_owned())
                .max_w_full()
                .text_center()
                .text_color(theme::muted(cx))
                .child(words::said(words::NEXT_SONG, cx)),
        };
        background::behind(cx)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(corner(viewport))
            .font(theme::text_font(cx))
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .text_color(theme::text(cx))
            .child(heading)
            .children(singer.map(|singer| {
                line(singer.get(cx), text_size * 1.5)
                    .debug_selector(|| "next singer".to_owned())
                    .line_clamp(1)
                    .text_color(theme::accent(cx))
            }))
            .children(opening.or(title).map(|title| {
                line(title, viewport.height * 0.1).debug_selector(|| "next title".to_owned())
            }))
            .children(artist.map(|artist| {
                line(artist, text_size * 1.5)
                    .debug_selector(|| "next artist".to_owned())
                    .line_clamp(1)
                    .text_color(theme::muted(cx))
            }))
            .child(
                div()
                    .debug_selector(|| "seconds left".to_owned())
                    .text_size(viewport.height * 0.2)
                    .text_color(color)
                    .child(self.left.to_string()),
            )
            .child(
                div()
                    .flex()
                    .gap(text_size)
                    .child(hint(words::ENTER_KEY, words::START_NOW.get(cx), cx))
                    .child(hint(wait_key, wait.get(cx), cx)),
            )
            .children(self.phones.read(cx).invite(window, cx).map(|phones| {
                let edge = viewport.height * 0.03;
                phones.absolute().right(edge).bottom(edge)
            }))
    }
}
