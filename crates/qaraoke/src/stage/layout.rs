//! Shapes the lyrics for a window and places them on it.

use std::ops::Range;

use gpui::{Pixels, Point, ShapedLine, Size, TextRun, WindowTextSystem, font, point, px};
use qaraoke_song::LyricLine;

use crate::theme;

/// Text size as a part of the window height.
const LARGEST: f32 = 0.12;
const SMALLEST: f32 = 0.06;

/// The part of the window width that lyrics may take.
const ROOM: f32 = 0.9;

/// Space between the current line and the next, for one unit of text size.
const LINE_GAP: f32 = 0.5;

/// The lyrics of a song, each line shaped once for one window size.
pub struct Layout {
    pub window: Size<Pixels>,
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
    /// From left to right, the part of the window that belongs to this row.
    pub left: Pixels,
    pub right: Pixels,
    /// The right edge of the last character sung.
    pub sung: Pixels,
}

impl Layout {
    pub fn new(lyrics: &[LyricLine], window: Size<Pixels>, text_system: &WindowTextSystem) -> Self {
        let room = window.width * ROOM;
        let largest = window.height * LARGEST;
        let shaped: Vec<_> = lyrics
            .iter()
            .map(|line| shape(line.text(), largest, text_system))
            .collect();

        let widest = shaped
            .iter()
            .map(|line| line.width())
            .fold(px(0.), Pixels::max);
        let size = size_that_fits(widest, largest, room).max(window.height * SMALLEST);
        let lines = shaped
            .into_iter()
            .map(|line| {
                // Only this line gets smaller when one stretch of it has no space to break at.
                let widest = words(&line.text)
                    .map(|word| width(&line, &word))
                    .fold(px(0.), Pixels::max);
                let size = size.min(size_that_fits(widest, largest, room));
                let shaped = if size == largest {
                    line
                } else {
                    shape(&line.text, size, text_system)
                };
                let rows = rows(&shaped, room);
                Line { shaped, rows }
            })
            .collect();
        Self { window, lines }
    }

    /// The rows of the current line in the middle of the window, and those of the next below it.
    pub fn place(&self, line: usize, sung_bytes: usize) -> (Vec<PlacedRow>, Vec<PlacedRow>) {
        let current = &self.lines[line];
        let top = (self.window.height - current.height()) / 2.;
        let next = self.lines.get(line + 1).map(|next| {
            let gap = current.shaped.font_size * LINE_GAP;
            next.place(top + current.height() + gap, 0, self.window.width)
        });
        (
            current.place(top, sung_bytes, self.window.width),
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

    fn place(&self, top: Pixels, sung_bytes: usize, window_width: Pixels) -> Vec<PlacedRow> {
        let place = |(row, bytes): (usize, &Range<usize>)| {
            let left = (window_width - width(&self.shaped, bytes)) / 2.;
            let origin_x = left - self.shaped.x_for_index(bytes.start);
            let sung_bytes = sung_bytes.clamp(bytes.start, bytes.end);
            PlacedRow {
                origin: point(origin_x, top + self.row_height() * row as f32),
                left,
                right: left + width(&self.shaped, bytes),
                sung: origin_x + self.shaped.x_for_index(sung_bytes),
            }
        };
        self.rows.iter().enumerate().map(place).collect()
    }
}

fn shape(text: &str, size: Pixels, text_system: &WindowTextSystem) -> ShapedLine {
    // The colours come when the line is drawn, so that both use this one shape.
    let run = TextRun {
        len: text.len(),
        font: font(theme::FONT),
        color: theme::text().into(),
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
