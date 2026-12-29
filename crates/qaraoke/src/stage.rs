//! The screen the singer reads: the current line, filled in time, and the next one.

mod layout;
mod timing;

#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::{
    App, Bounds, Context, DecorationRun, Div, Hsla, LineLayout, Pixels, Render, Rgba, Size, Task,
    TextAlign, Window, canvas, div, fill, point, prelude::*, relative, size, transparent_black,
};
use qaraoke_engine::Strengths;
use qaraoke_song::LyricLine;

use crate::{
    background, countdown,
    picker::rows::{hint, listening},
    player::Place,
    theme,
    words::{self, Text},
};
use layout::{Layout, PlacedRow};
use timing::moment;

/// Diameter of a count-in dot, for one unit of text size. The space between two is the same.
const DOT: f32 = 0.25;

/// How long the title and the artist show.
const TITLE_TIME: Duration = Duration::from_secs(5);

/// How long a new value shows, for example of the key.
const VALUE_TIME: Duration = Duration::from_secs(2);

/// The size of a new value, for one unit of the text around the lyrics.
const VALUE_SIZE: f32 = 1.5;

pub struct Stage {
    title: Text<String>,
    artist: Option<String>,
    /// Shows together with the title.
    singer: Option<String>,
    lyrics: Vec<LyricLine>,
    place: Box<dyn Fn(&mut App) -> Place>,
    strengths: Box<dyn Fn(&mut App) -> Strengths>,
    layout: Option<Layout>,
    /// The key for more, which shows together with the title.
    hint: Option<(&'static str, Text)>,
    value: Option<Text<String>>,
    hiding_value: Option<Task<()>>,
    /// What keeps the song from going on.
    trouble: Option<Text<String>>,
    /// The microphone is open.
    is_listening: bool,
}

impl Stage {
    /// `place` says where the song is, and is asked once for each frame. When the song stops moving,
    /// so do the frames, until something else draws the window.
    pub fn new(
        title: impl Into<Text<String>>,
        artist: Option<String>,
        lyrics: Vec<LyricLine>,
        place: impl Fn(&mut App) -> Place + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            artist,
            singer: None,
            lyrics,
            place: Box::new(place),
            strengths: Box::new(|_| Strengths::default()),
            layout: None,
            hint: None,
            value: None,
            hiding_value: None,
            trouble: None,
            is_listening: false,
        }
    }

    /// Says whose song it is.
    pub fn with_singer(mut self, singer: Option<String>) -> Self {
        self.singer = singer;
        self
    }

    /// `strengths` says how strong the instruments are at that place, for the picture that moves with them.
    pub fn with_strengths(mut self, strengths: impl Fn(&mut App) -> Strengths + 'static) -> Self {
        self.strengths = Box::new(strengths);
        self
    }

    pub fn with_hint(mut self, key: &'static str, does: Text) -> Self {
        self.hint = Some((key, does));
        self
    }

    /// Shows a new value for a moment, in the place of the title.
    pub fn show_value(&mut self, value: Text<String>, cx: &mut Context<Self>) {
        self.value = Some(value);
        self.hiding_value = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(VALUE_TIME).await;
            let _ = this.update(cx, |this, cx| {
                this.value = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Says why the song waits, in the place of the title, and shows a small sign while the microphone listens.
    /// Both stay until this is called again.
    pub fn set_state(
        &mut self,
        trouble: Option<Text<String>>,
        is_listening: bool,
        cx: &mut Context<Self>,
    ) {
        if self.trouble != trouble || self.is_listening != is_listening {
            (self.trouble, self.is_listening) = (trouble, is_listening);
            cx.notify();
        }
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Place {
            position,
            is_moving,
        } = (self.place)(cx);
        if is_moving {
            window.request_animation_frame();
        }
        let viewport = window.viewport_size();
        let layout = match self.layout.take() {
            Some(layout) if layout.window == viewport => layout,
            _ => Layout::new(&self.lyrics, viewport, window.text_system()),
        };
        let layout = self.layout.insert(layout);

        let scene = moment(&self.lyrics, position).map(|moment| {
            let sung_bytes = self.lyrics[moment.line].sung_bytes(position);
            let (current, next) = layout.place(moment.line);
            let line = |line: usize| layout.lines[line].shaped.clone();
            (
                line(moment.line),
                current,
                sung_bytes,
                (!next.is_empty()).then(|| (line(moment.line + 1), next)),
                moment.dots,
            )
        });

        let screen = background::behind_song(&self.strengths, cx);
        let text_size = theme::text_size(viewport);
        let top = match (&self.trouble, &self.value) {
            (Some(trouble), _) => Some(
                at_the_top(text_size, viewport, cx)
                    .text_color(theme::danger(cx))
                    .child(trouble.get(cx)),
            ),
            (None, Some(value)) => Some(
                at_the_top(text_size * VALUE_SIZE, viewport, cx)
                    .debug_selector(|| "value".to_owned())
                    .child(div().truncate().child(value.get(cx))),
            ),
            (None, None) => (position < TITLE_TIME).then(|| self.render_title(viewport, cx)),
        };
        // In the corner that is free on this side, as the small time of the new year is on the other.
        let sign = self.is_listening.then(|| {
            let sign = listening(text_size, cx);
            sign.absolute().top(text_size).left(text_size)
        });
        let (text, muted) = (theme::text(cx), theme::muted(cx));
        screen.children(top).children(sign).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let Some((current, rows, sung_bytes, next, dots)) = scene else {
                        return;
                    };
                    let top = rows[0].origin.y;
                    paint_dots(dots, current.font_size, top, bounds, window, cx);
                    paint_line(&current, &rows, sung_bytes, text, window, cx);
                    if let Some((next, rows)) = next {
                        paint_line(&next, &rows, 0, muted, window, cx);
                    }
                },
            )
            .size_full(),
        )
    }
}

impl Stage {
    fn render_title(&self, window: Size<Pixels>, cx: &App) -> Div {
        let artist = self.artist.clone();
        let hint = self.hint.map(|(key, does)| hint(key, does.get(cx), cx));
        let singer = self.singer.as_deref().map(words::next_singer);
        at_the_top(theme::text_size(window), window, cx)
            .children(singer.map(|singer| {
                let singer = div().truncate().child(singer.get(cx));
                singer.text_color(theme::accent(cx))
            }))
            .child(div().truncate().child(self.title.get(cx)))
            .children(
                artist.map(|artist| div().truncate().text_color(theme::muted(cx)).child(artist)),
            )
            .children(hint.map(|hint| div().flex().justify_center().child(hint)))
    }

    #[cfg(test)]
    pub fn first_words(&self) -> &str {
        self.lyrics[0].text()
    }

    #[cfg(test)]
    pub fn lyrics(&self) -> &[LyricLine] {
        &self.lyrics
    }

    #[cfg(test)]
    pub fn title(&self, cx: &App) -> String {
        self.title.get(cx)
    }

    #[cfg(test)]
    pub fn singer(&self) -> Option<&str> {
        self.singer.as_deref()
    }

    #[cfg(test)]
    pub fn trouble(&self, cx: &App) -> Option<String> {
        self.trouble.as_ref().map(|trouble| trouble.get(cx))
    }

    #[cfg(test)]
    pub fn value(&self, cx: &App) -> Option<String> {
        self.value.as_ref().map(|value| value.get(cx))
    }
}

/// Where no lyrics are, in the middle between two corners.
fn at_the_top(text_size: Pixels, window: Size<Pixels>, cx: &App) -> Div {
    div()
        .absolute()
        .top_0()
        .w_full()
        .py(text_size)
        .px(countdown::corner(window))
        .text_center()
        .font_family(theme::FONT)
        .text_size(text_size)
        .line_height(relative(theme::LINE_HEIGHT))
        .text_color(theme::text(cx))
}

/// Draws a line from its one shape, with the first `sung_bytes` in the sung colour.
///
/// The colour changes between two characters and not at a place on the screen, because a mark can
/// reach over the next letter, as in รัก. An edge there would cut the mark in two.
fn paint_line(
    line: &LineLayout,
    rows: &[PlacedRow],
    sung_bytes: usize,
    not_sung: Rgba,
    window: &mut Window,
    cx: &mut App,
) {
    let row_height = line.font_size * theme::LINE_HEIGHT;
    for PlacedRow { origin, bytes } in rows {
        let sung_end = sung_bytes.clamp(bytes.start, bytes.end);
        let colors = [
            // Each row draws the whole line and hides what is on the other rows.
            run(bytes.start, transparent_black()),
            run(sung_end - bytes.start, theme::accent(cx).into()),
            run(bytes.end - sung_end, not_sung.into()),
            run(line.len - bytes.end, transparent_black()),
        ];
        let painted = line.paint(
            *origin,
            row_height,
            TextAlign::Left,
            None,
            &colors,
            window,
            cx,
        );
        // A letter that the system cannot draw must not end the song.
        painted.ok();
    }
}

fn run(len: usize, color: Hsla) -> DecorationRun {
    DecorationRun {
        len: len as u32,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// Draws the count-in just above the line, one dot for each second left.
fn paint_dots(
    dots: u32,
    text_size: Pixels,
    line_top: Pixels,
    area: Bounds<Pixels>,
    window: &mut Window,
    cx: &App,
) {
    let dot = text_size * DOT;
    let left = area.center().x - dot * (dots as f32 - 0.5);
    for index in 0..dots {
        let origin = point(left + dot * (2 * index) as f32, line_top - dot * 2.);
        let bounds = Bounds::new(origin, size(dot, dot));
        window.paint_quad(fill(bounds, theme::accent(cx)).corner_radii(dot / 2.));
    }
}
