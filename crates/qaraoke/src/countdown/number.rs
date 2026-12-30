//! One of the last seconds, as large as the window.

use gpui::{Bounds, PathBuilder, Pixels, Point, canvas, point, prelude::*};
use skrifa::{DrawMemory, Font, GlyphId, PathSink, ScalerFont};

use crate::theme;

/// Draws the number in the middle, as a shape and not as text.
///
/// Windows gives an empty picture, and no error, for a letter of more than about half a million
/// pixels. A digit on a television is larger than that. Decision 9 in docs/decisions.md has the sizes.
pub fn number(number: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let typeface = theme::typeface(cx);
            // It has all digits, or it would not be on.
            let file = typeface.as_ref().map_or(theme::FONT_FILE, |it| it.file());
            let shape = shape(number, file, bounds);
            if let Some(Ok(shape)) = shape.map(PathBuilder::build) {
                window.paint_path(shape, theme::accent(cx));
            }
        },
    )
    .absolute()
    .inset_0()
}

/// `None` when the font does not have the digits.
fn shape(number: u32, file: &[u8], bounds: Bounds<Pixels>) -> Option<PathBuilder> {
    let font = Font::new(file.to_vec(), 0)?;
    // Without a size, everything it gives is in units of the font.
    let outlines = ScalerFont::unhinted(font.clone(), None);
    let characters = font.charmap();
    let widths = outlines.linear_glyph_metrics();
    let digits = number.to_string();
    let digits: Option<Vec<_>> = digits
        .chars()
        .map(|it| characters.map_unicode(it))
        .collect();
    let digits = digits?;
    let width = |digit: GlyphId| widths.h_advance(digit);

    // As large as the window is high, or less when 10 would be too wide.
    let text_size = bounds.size.height.min(bounds.size.width * 0.75);
    let scale = text_size / f32::from(font.units_per_em());
    let wide: f32 = digits.iter().copied().map(width).sum();
    let high = outlines.metrics().cap_height().unwrap_or_default();
    let mut pen = Pen {
        shape: PathBuilder::fill(),
        start: bounds.center() + point(scale * (-wide / 2.), scale * (high / 2.)),
        scale,
    };
    for digit in digits {
        let outline = outlines.outline(digit)?;
        outline.draw(DrawMemory::Scratch, &mut pen).ok()?;
        pen.start.x += scale * width(digit);
    }
    Some(pen.shape)
}

/// Takes the outline of a digit from the font, where up is more, to the window, where it is less.
struct Pen {
    shape: PathBuilder,
    /// Where the digit starts on its base line.
    start: Point<Pixels>,
    /// The size of one unit of the font.
    scale: Pixels,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.start + point(self.scale * x, self.scale * -y)
    }
}

impl PathSink for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.shape.move_to(self.at(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.shape.line_to(self.at(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.shape.curve_to(self.at(x, y), self.at(x1, y1));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.shape
            .cubic_bezier_to(self.at(x, y), self.at(x1, y1), self.at(x2, y2));
    }

    fn close(&mut self) {
        self.shape.close();
    }
}
