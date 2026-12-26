//! The screen the singer reads: the current line, filled in time, and the next one.

mod layout;
mod timing;

#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::{
    App, Bounds, Context, DecorationRun, Hsla, LineLayout, Pixels, Render, Rgba, TextAlign, Window,
    canvas, div, fill, point, prelude::*, relative, size, transparent_black,
};
use qaraoke_song::LyricLine;

use crate::{player::Place, theme};
use layout::{Layout, PlacedRow};
use timing::moment;

/// Diameter of a count-in dot, for one unit of text size. The space between two is the same.
const DOT: f32 = 0.25;

/// How long the title and the artist show.
const TITLE_TIME: Duration = Duration::from_secs(5);

pub struct Stage {
    title: String,
    artist: Option<String>,
    lyrics: Vec<LyricLine>,
    place: Box<dyn Fn(&mut App) -> Place>,
    layout: Option<Layout>,
}

impl Stage {
    /// `place` says where the song is, and is asked once for each frame. When the song stops moving,
    /// so do the frames, until something else draws the window.
    pub fn new(
        title: String,
        artist: Option<String>,
        lyrics: Vec<LyricLine>,
        place: impl Fn(&mut App) -> Place + 'static,
    ) -> Self {
        Self {
            title,
            artist,
            lyrics,
            place: Box::new(place),
            layout: None,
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

        let screen = div().size_full().relative().bg(theme::background());
        let screen = screen.when(position < TITLE_TIME, |screen| {
            screen.child(self.render_title(theme::text_size(viewport)))
        });
        screen.child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let Some((current, rows, sung_bytes, next, dots)) = scene else {
                        return;
                    };
                    paint_dots(dots, current.font_size, rows[0].origin.y, bounds, window);
                    paint_line(&current, &rows, sung_bytes, theme::text(), window, cx);
                    if let Some((next, rows)) = next {
                        paint_line(&next, &rows, 0, theme::muted(), window, cx);
                    }
                },
            )
            .size_full(),
        )
    }
}

impl Stage {
    /// At the top, where no lyrics are.
    fn render_title(&self, text_size: Pixels) -> impl IntoElement + use<> {
        let artist = self.artist.clone();
        div()
            .absolute()
            .top_0()
            .w_full()
            .p(text_size)
            .text_center()
            .font_family(theme::FONT)
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .text_color(theme::text())
            .child(div().truncate().child(self.title.clone()))
            .children(
                artist.map(|artist| div().truncate().text_color(theme::muted()).child(artist)),
            )
    }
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
            run(sung_end - bytes.start, theme::accent().into()),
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
) {
    let dot = text_size * DOT;
    let left = area.center().x - dot * (dots as f32 - 0.5);
    for index in 0..dots {
        let origin = point(left + dot * (2 * index) as f32, line_top - dot * 2.);
        let bounds = Bounds::new(origin, size(dot, dot));
        window.paint_quad(fill(bounds, theme::accent()).corner_radii(dot / 2.));
    }
}
