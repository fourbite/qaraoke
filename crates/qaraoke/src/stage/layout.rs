//! Shapes the lyrics for a window and places them on it.

use std::ops::Range;

use gpui::{
    Font, Pixels, Point, ShapedLine, Size, TextRun, WindowTextSystem, point, px, transparent_black,
};

use crate::theme;

/// Text size as a part of the window height.
const LARGEST: f32 = 0.12;
pub const SMALLEST: f32 = 0.06;

/// The part of the window width that lyrics may take.
const ROOM: f32 = 0.9;

/// Space between the current line and the next, for one unit of text size.
const LINE_GAP: f32 = 0.5;

/// How close a script can bring them to the edge of the window, as a part of its height.
const EDGE: f32 = 0.05;

/// The lyrics of a song, each line shaped once for one window size.
pub struct Layout {
    pub window: Size<Pixels>,
    pub font: Font,
    /// Of every line that has room for it.
    pub text_size: Pixels,
    pub lines: Vec<Line>,
}

pub struct Line {
    pub shaped: ShapedLine,
    /// The bytes on each row. More than one only when the line is too long for the window.
    pub rows: Vec<Range<usize>>,
}

/// One row of a line, at its place in the window.
pub struct PlacedRow {
    /// Where the whole shaped line starts, so that this row of it is in place.
    pub origin: Point<Pixels>,
    /// The part of the line on this row.
    pub bytes: Range<usize>,
}

impl Layout {
    pub fn new<'a>(
        texts: impl Iterator<Item = &'a str>,
        window: Size<Pixels>,
        text_size: Pixels,
        font: Font,
        text_system: &WindowTextSystem,
    ) -> Self {
        let room = window.width * ROOM;
        let lines = texts
            .map(|text| {
                let line = shape(text, text_size, &font, text_system);
                // Only this line gets smaller when one stretch of it has no space to break at.
                let widest = words(text)
                    .map(|word| width(&line, &word))
                    .fold(px(0.), Pixels::max);
                let size = size_that_fits(widest, text_size, room);
                let shaped = if size == text_size {
                    line
                } else {
                    shape(text, size, &font, text_system)
                };
                let rows = rows(&shaped, room);
                Line { shaped, rows }
            })
            .collect();
        Self {
            window,
            font,
            text_size,
            lines,
        }
    }

    /// The rows of the current line in the middle of the window, and those of the next below it.
    pub fn place(&self, line: usize) -> (Vec<PlacedRow>, Vec<PlacedRow>) {
        self.place_from(line, (self.window.height - self.lines[line].height()) / 2.)
    }

    /// The same with the middle of the current line at another place, a part of the height. It goes only so far that both lines
    /// are whole, and not above `highest` when there is room for them below that.
    pub fn place_at(
        &self,
        line: usize,
        middle: f32,
        highest: Pixels,
    ) -> (Vec<PlacedRow>, Vec<PlacedRow>) {
        let current = &self.lines[line];
        let next = self.lines.get(line + 1);
        let below = next.map_or(px(0.), |next| {
            next.height() + current.shaped.font_size * LINE_GAP
        });
        let height = self.window.height;
        let edge = height * EDGE;
        let top = height * middle - current.height() / 2.;
        let lowest = height - edge - current.height() - below;
        self.place_from(line, top.max(highest).min(lowest).max(edge))
    }

    fn place_from(&self, line: usize, top: Pixels) -> (Vec<PlacedRow>, Vec<PlacedRow>) {
        let current = &self.lines[line];
        let next = self.lines.get(line + 1).map(|next| {
            let gap = current.shaped.font_size * LINE_GAP;
            next.place(top + current.height() + gap, self.window.width)
        });
        (
            current.place(top, self.window.width),
            next.unwrap_or_default(),
        )
    }
}

impl Line {
    pub fn row_height(&self) -> Pixels {
        self.shaped.font_size * theme::LINE_HEIGHT
    }

    fn height(&self) -> Pixels {
        self.row_height() * self.rows.len() as f32
    }

    fn place(&self, top: Pixels, window_width: Pixels) -> Vec<PlacedRow> {
        let place = |(row, bytes): (usize, &Range<usize>)| {
            let left = (window_width - width(&self.shaped, bytes)) / 2.;
            let line_left = left - self.shaped.x_for_index(bytes.start);
            PlacedRow {
                origin: point(line_left, top + self.row_height() * row as f32),
                bytes: bytes.clone(),
            }
        };
        self.rows.iter().enumerate().map(place).collect()
    }
}

/// The one text size for all of these lines, at which the widest of them fits. Never too small to read from far away.
pub fn text_size<'a>(
    texts: impl Iterator<Item = &'a str>,
    window: Size<Pixels>,
    font: &Font,
    text_system: &WindowTextSystem,
) -> Pixels {
    let largest = window.height * LARGEST;
    let widest = texts
        .map(|text| shape(text, largest, font, text_system).width())
        .fold(px(0.), Pixels::max);
    size_that_fits(widest, largest, window.width * ROOM).max(window.height * SMALLEST)
}

fn shape(text: &str, size: Pixels, font: &Font, text_system: &WindowTextSystem) -> ShapedLine {
    // The colours come when the line is drawn, so that both use this one shape.
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color: transparent_black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    text_system.shape_line(text.to_owned().into(), size, &[run], None)
}

/// The largest text size, up to `largest`, at which something `width` wide at `largest` fits.
fn size_that_fits(width: Pixels, largest: Pixels, room: Pixels) -> Pixels {
    if width <= room {
        largest
    } else {
        // Whole pixels, so that rounding never makes the widest line a little too wide.
        // Never zero, which some systems read as their own usual size.
        (largest * (room / width)).floor().max(px(1.))
    }
}

/// Fills each row with as many words as fit.
fn rows(line: &ShapedLine, room: Pixels) -> Vec<Range<usize>> {
    let mut rows: Vec<Range<usize>> = Vec::new();
    for word in words(&line.text) {
        match rows.last_mut() {
            Some(row) if width(line, &(row.start..word.end)) <= room => row.end = word.end,
            _ => rows.push(word),
        }
    }
    rows
}

/// The bytes of each stretch without a space.
fn words(text: &str) -> impl Iterator<Item = Range<usize>> {
    let mut end = 0;
    text.split_inclusive(char::is_whitespace)
        .map(move |piece| {
            let start = end;
            end += piece.len();
            start..start + piece.trim_end().len()
        })
        .filter(|word| !word.is_empty())
}

fn width(line: &ShapedLine, bytes: &Range<usize>) -> Pixels {
    line.x_for_index(bytes.end) - line.x_for_index(bytes.start)
}
