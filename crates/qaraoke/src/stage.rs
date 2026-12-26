//! The screen the singer reads: the current line, filled in time, and the next one.

mod layout;
mod timing;

#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::{
    App, Bounds, ContentMask, Context, DecorationRun, LineLayout, Pixels, Render, Rgba, TextAlign,
    Window, canvas, div, fill, point, prelude::*, px, size,
};
use qaraoke_song::LyricLine;

use crate::theme;
use layout::{Layout, PlacedRow};
use timing::moment;

/// Diameter of a count-in dot, for one unit of text size. The space between two is the same.
const DOT: f32 = 0.25;

pub struct Stage {
    lyrics: Vec<LyricLine>,
    clock: Box<dyn Fn() -> Duration>,
    layout: Option<Layout>,
}

impl Stage {
    /// `clock` gives the position in the song, and is read once for each frame.
    pub fn new(lyrics: Vec<LyricLine>, clock: impl Fn() -> Duration + 'static) -> Self {
        Self {
            lyrics,
            clock: Box::new(clock),
            layout: None,
        }
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        window.request_animation_frame();

        let position = (self.clock)();
        let viewport = window.viewport_size();
        let layout = match self.layout.take() {
            Some(layout) if layout.window == viewport => layout,
            _ => Layout::new(&self.lyrics, viewport, window.text_system()),
        };
        let layout = self.layout.insert(layout);

        let scene = moment(&self.lyrics, position).map(|moment| {
            let sung_bytes = self.lyrics[moment.line].sung_bytes(position);
            let (current, next) = layout.place(moment.line, sung_bytes);
            let line = |line: usize| layout.lines[line].shaped.clone();
            (
                line(moment.line),
                current,
                (!next.is_empty()).then(|| (line(moment.line + 1), next)),
                moment.dots,
            )
        });

        div().size_full().bg(theme::background()).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let Some((current, rows, next, dots)) = scene else {
                        return;
                    };
                    paint_dots(dots, current.font_size, rows[0].origin.y, bounds, window);
                    paint_line(&current, &rows, theme::text(), window, cx);
                    if let Some((next, rows)) = next {
                        paint_line(&next, &rows, theme::muted(), window, cx);
                    }
                },
            )
            .size_full(),
        )
    }
}

/// Draws the one shaped line twice for each row: sung up to the edge, and not sung after it.
///
/// Each colour stops at the edge. With the sung colour on top of the other, a pale rim shows.
fn paint_line(
    line: &LineLayout,
    rows: &[PlacedRow],
    not_sung: Rgba,
    window: &mut Window,
    cx: &mut App,
) {
    // A letter may reach a little outside its row. At the ends of a row there is only space.
    let slack = line.font_size * 0.1;
    for row in rows {
        let (from, to) = (row.left - slack, row.right + slack);
        let edge = if row.sung <= row.left {
            from
        } else if row.sung >= row.right {
            to
        } else {
            row.sung
        };
        for (color, left, right) in [(theme::accent(), from, edge), (not_sung, edge, to)] {
            if left < right {
                paint_part(line, row, color, left, right, window, cx);
            }
        }
    }
}

fn paint_part(
    line: &LineLayout,
    row: &PlacedRow,
    color: Rgba,
    left: Pixels,
    right: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    let color = DecorationRun {
        len: line.len as u32,
        color: color.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let height = window.viewport_size().height;
    let mask = ContentMask {
        bounds: Bounds::from_corners(point(left, px(0.)), point(right, height)),
        ..Default::default()
    };
    let row_height = line.font_size * theme::LINE_HEIGHT;
    let painted = window.with_content_mask(Some(mask), |window| {
        line.paint(
            row.origin,
            row_height,
            TextAlign::Left,
            None,
            &[color],
            window,
            cx,
        )
    });
    // A letter that the system cannot draw must not end the song.
    painted.ok();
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
