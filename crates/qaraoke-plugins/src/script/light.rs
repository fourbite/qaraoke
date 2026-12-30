//! How bright a picture is, in a grid of places, after everything lies on top of each other. The guard against flashes
//! and the darkness behind the lyrics need that. One shape alone says too little: a hundred small ones can flash together.
//!
//! Shapes that share a place count as if they were spread over it by chance, so many small ones side by side are reckoned a
//! little too dark. It is reckoned here and not read from the screen, because that would take longer than drawing.

use std::ops::Range;

use super::{
    image_light::{ImageCell, ImageLight},
    picture::{Drawn, Form, Point},
};
use crate::{linear, luminance};

pub const COLUMNS: usize = 32;
pub const ROWS: usize = 18;
pub const CELLS: usize = COLUMNS * ROWS;

/// In how many heights each place is looked at, at least. Across, it is exact.
const LINES: usize = 4;

/// How often all scripts together can cover the screen. More takes the graphics card too long, above all in 4K.
const MOST_COVERED: f32 = 10.;
/// So many corners of a path take as long as its area. The graphics card looks at the sides near it for each pixel.
const CORNERS: f32 = 8.;

/// What is left to draw in a frame, in screens that are covered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget(f32);

impl Budget {
    /// `room` is the part of the usual that this computer can draw, from 0 to 1.
    pub fn new(room: f32) -> Self {
        Self(MOST_COVERED * room)
    }

    /// What was used of it, as a part of the usual.
    pub fn used(&self, room: f32) -> f32 {
        room - self.0 / MOST_COVERED
    }
}

/// The part of its box that a text covers at most.
const TEXT: f32 = 0.6;

/// From 0 to 1 for each place. The first row is the highest.
pub type Grid = [f32; CELLS];

#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// What a place gives as a whole, without the texts.
    pub mean: Grid,
    /// How much brighter and how much darker the texts make it at most. Nobody knows here how much of its box a text fills, so it
    /// never hides what is below: a flash would go unseen under a row of dots.
    pub texts: [Grid; 2],
    /// The brightest thing in a place, which is what makes a word hard to read.
    pub peak: Grid,
}

impl Default for Light {
    fn default() -> Self {
        Self::even(0.)
    }
}

impl Light {
    pub fn even(light: f32) -> Self {
        Self {
            mean: [light; CELLS],
            texts: [[0.; CELLS]; 2],
            peak: [light; CELLS],
        }
    }

    /// All that can flash: without the texts, with the bright ones, and with the dark ones.
    pub fn seen(&self) -> [Grid; 3] {
        let [bright, dark] = &self.texts;
        [
            self.mean,
            std::array::from_fn(|cell| self.mean[cell] + bright[cell]),
            std::array::from_fn(|cell| self.mean[cell] - dark[cell]),
        ]
    }
}

/// What a shape covers. Everything that draws or measures it takes this.
#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Circle {
        at: Point,
        radius: f32,
    },
    /// The points of its corners. No two sides cross.
    Path(Vec<Point>),
    /// Left, top, right and bottom, for what stands upright.
    Area([f32; 4]),
}

/// How wide a letter is at most, as a part of the size of its text.
const LETTER: f32 = 1.;
/// The same for how high a text is, with the marks above and below. What reaches farther is cut off.
const HIGH: f32 = 1.5;

/// The largest that an image is drawn. A script could hide in a larger one what the light does not see.
const LARGEST: f32 = 800.;

impl Drawn<'_> {
    pub fn outline(&self) -> Outline {
        let place = |point: &Point| self.place.of(*point);
        // A text and an image stay upright, at the place where their middle goes.
        let upright = |[x, y]: Point, width: f32, height: f32| {
            let [x, y] = place(&[x, y]);
            let (half, high) = (
                width * self.place.scale / 2.,
                height * self.place.scale / 2.,
            );
            Outline::Area([x - half, y - high, x + half, y + high])
        };
        match self.form {
            Form::Circle { at, radius } => Outline::Circle {
                at: place(at),
                radius: radius * self.place.scale,
            },
            Form::Path(points) => Outline::Path(points.iter().map(place).collect()),
            Form::Rect { at, round } if self.place.turn != 0. => self.rounded(*at, *round),
            Form::Rect {
                at: [x, y, width, height],
                ..
            } => upright([x + width / 2., y + height / 2.], *width, *height),
            Form::Image {
                at: [x, y, width, height],
                ..
            } => {
                let most = LARGEST / self.place.scale;
                let middle = [x + width / 2., y + height / 2.];
                upright(middle, width.min(most), height.min(most))
            }
            Form::Text { at, size, text } => {
                let width = text.chars().count() as f32 * size * LETTER;
                upright(*at, width, size * HIGH)
            }
            // untested: a group is never drawn, only what is in it
            Form::Group(_) => Outline::Path(Vec::new()),
        }
    }

    fn rounded(&self, at: [f32; 4], round: f32) -> Outline {
        let corners = corners(at, round);
        Outline::Path(corners.iter().map(|point| self.place.of(*point)).collect())
    }
}

/// The points around a rectangle, with some more where a corner is round.
pub(super) fn corners([x, y, width, height]: [f32; 4], round: f32) -> Vec<Point> {
    const STEPS: usize = 4;
    let round = round.min(width / 2.).min(height / 2.);
    if round <= 0. {
        let (right, bottom) = (x + width, y + height);
        return vec![[x, y], [right, y], [right, bottom], [x, bottom]];
    }
    let (left, right) = (x + round, x + width - round);
    let (top, bottom) = (y + round, y + height - round);
    let middles = [[left, top], [right, top], [right, bottom], [left, bottom]];
    let mut points = Vec::with_capacity(middles.len() * (STEPS + 1));
    for (corner, [x, y]) in middles.into_iter().enumerate() {
        for step in 0..=STEPS {
            let turn = 180. + 90. * (corner as f32 + step as f32 / STEPS as f32);
            let (sin, cos) = turn.to_radians().sin_cos();
            points.push([x + cos * round, y + sin * round]);
        }
    }
    points
}

impl Outline {
    /// Its top and its bottom.
    fn heights(&self) -> Range<f32> {
        match self {
            Self::Circle { at, radius } => at[1] - radius..at[1] + radius,
            Self::Area([_, top, _, bottom]) => *top..*bottom,
            Self::Path(points) => points.iter().fold(f32::MAX..f32::MIN, |range, [_, y]| {
                range.start.min(*y)..range.end.max(*y)
            }),
        }
    }

    /// What it takes to draw it, in screens. What is outside of the screen costs nothing.
    fn cost(&self, width: f32) -> f32 {
        let across = match self {
            Self::Circle { at, radius } => at[0] - radius..at[0] + radius,
            Self::Area([left, _, right, _]) => *left..*right,
            Self::Path(points) => points.iter().fold(f32::MAX..f32::MIN, |range, [x, _]| {
                range.start.min(*x)..range.end.max(*x)
            }),
        };
        let inside = |range: Range<f32>, size: f32| {
            (range.end.min(size) - range.start.max(0.)).max(0.) / size
        };
        let area = inside(across, width) * inside(self.heights(), 100.);
        match self {
            Self::Path(points) => area * (1. + points.len() as f32 / CORNERS),
            _ => area,
        }
    }

    /// The stretches that it covers at this height, from the left to the right.
    fn across(&self, y: f32, stretches: &mut Vec<Range<f32>>) {
        stretches.clear();
        match self {
            Self::Circle { at, radius } => {
                let half = (radius * radius - (y - at[1]).powi(2)).max(0.).sqrt();
                stretches.push(at[0] - half..at[0] + half);
            }
            Self::Area([left, _, right, _]) => stretches.push(*left..*right),
            Self::Path(points) => {
                let ends = points.iter().cycle().skip(1);
                let sides = points.iter().zip(ends);
                // untested: no corner is ever at this height
                let crossed = sides.filter(|(one, other)| (one[1] > y) != (other[1] > y));
                let mut places: Vec<f32> = crossed
                    .map(|(one, other)| {
                        let part = (y - one[1]) / (other[1] - one[1]);
                        one[0] + (other[0] - one[0]) * part
                    })
                    .collect();
                places.sort_by(f32::total_cmp);
                let (pairs, _) = places.as_chunks();
                stretches.extend(pairs.iter().map(|[from, to]| *from..*to));
            }
        }
    }
}

/// Puts the shapes of one script on top of what is there, on a screen that is this wide. `coming` is how many scripts share the
/// budget, with this one. Gives how many of the shapes fit into that. The rest is not drawn.
pub fn put_on(
    light: &mut Light,
    shapes: &[Drawn],
    images: &[ImageLight],
    width: f32,
    budget: &mut Budget,
    coming: usize,
) -> usize {
    let share = budget.0 / coming as f32;
    let mut left = share;
    let mut stretches = Vec::new();
    let mut count = 0;
    for shape in shapes {
        let drawn = shape.outline();
        let cost = drawn.cost(width);
        if cost > left {
            break;
        }
        left -= cost;
        let outline = match shape.form {
            // What is outside of a round corner stays as it is.
            Form::Rect { at, round } => &shape.rounded(*at, *round),
            _ => &drawn,
        };
        Cover::new(shape, outline, images).put_on(light, width, &mut stretches);
        count += 1;
    }
    budget.0 -= share - left;
    count
}

/// A shape on its way onto the light.
struct Cover<'a> {
    outline: &'a Outline,
    heights: Range<f32>,
    alpha: f32,
    light: f32,
    is_text: bool,
    /// With the place that it takes on the screen.
    image: Option<(&'a ImageLight, [f32; 4])>,
}

impl<'a> Cover<'a> {
    fn new(shape: &Drawn, outline: &'a Outline, images: &'a [ImageLight]) -> Self {
        let image = match (shape.form, outline) {
            (Form::Image { number, .. }, Outline::Area(area)) => Some((&images[*number], *area)),
            _ => None,
        };
        Self {
            outline,
            heights: outline.heights(),
            alpha: shape.alpha,
            light: luminance(shape.color.map(linear)),
            is_text: matches!(shape.form, Form::Text { .. }),
            image,
        }
    }

    fn put_on(&self, light: &mut Light, width: f32, stretches: &mut Vec<Range<f32>>) {
        let wide = width / COLUMNS as f32;
        let mut lines = Vec::new();
        for row in within_any(&self.heights, HEIGHT, ROWS) {
            let mut parts = [0.; COLUMNS];
            self.lines(row, &mut lines);
            for line in &lines {
                let high = (line.end - line.start) / HEIGHT;
                // Between two corners all sides are straight, so the middle has the mean width.
                self.outline
                    .across(line.start.midpoint(line.end), stretches);
                for stretch in stretches.iter() {
                    for column in within_any(stretch, wide, COLUMNS) {
                        let left = column as f32 * wide;
                        let inside = stretch.end.min(left + wide) - stretch.start.max(left);
                        parts[column] += inside.max(0.) / wide * high;
                    }
                }
            }
            for (column, part) in parts.into_iter().enumerate().filter(|(_, part)| *part > 0.) {
                let place = [column as f32 * wide, row as f32 * HEIGHT];
                let cell = row * COLUMNS + column;
                self.cover(light, cell, self.at(place, wide), part.min(1.));
            }
        }
    }

    /// Cuts a row into lines in which the outline has no corner, and none is higher than a quarter of it. So nothing hides
    /// between two of them.
    fn lines(&self, row: usize, lines: &mut Vec<Range<f32>>) {
        let top = (row as f32 * HEIGHT).max(self.heights.start);
        let bottom = ((row + 1) as f32 * HEIGHT).min(self.heights.end);
        lines.clear();
        // untested: lines without any height go in the end
        if bottom <= top {
            return;
        }
        let step = (bottom - top) / LINES as f32;
        let mut cuts: Vec<f32> = (0..=LINES).map(|line| top + line as f32 * step).collect();
        if let Outline::Path(points) = self.outline {
            // untested: the same
            let inside = |y: &f32| *y > top && *y < bottom;
            cuts.extend(points.iter().map(|[_, y]| *y).filter(inside));
            cuts.sort_by(f32::total_cmp);
        }
        lines.extend(cuts.windows(2).map(|pair| pair[0]..pair[1]));
        lines.retain(|line| line.end > line.start);
    }

    fn cover(&self, light: &mut Light, cell: usize, over: ImageCell, part: f32) {
        let (mean, peak) = (&mut light.mean[cell], &mut light.peak[cell]);
        // Nobody knows whether the brightest part of an image that can be seen through is over the brightest thing below.
        let left = if self.image.is_some() && over.alpha < ALL {
            *peak
        } else {
            *peak * (1. - over.alpha)
        };
        let bright = (over.peak + left).min(1.);
        let change = over.mean - *mean * over.alpha;
        if self.is_text {
            let texts = if change > 0. { 0 } else { 1 };
            light.texts[texts][cell] += change.abs() * part * TEXT;
            *peak = peak.max(bright);
            return;
        }
        *mean += change * part;
        // It lies on the texts below too.
        for texts in &mut light.texts {
            texts[cell] *= 1. - part * over.alpha;
        }
        // Beside a shape that is smaller than the place, nothing gets darker.
        // untested: no part is exactly this one
        *peak = if part > ALL { bright } else { peak.max(bright) };
    }

    /// The light that comes from it in the place whose corner at the top left is this one.
    fn at(&self, [x, y]: Point, wide: f32) -> ImageCell {
        let Some((image, [left, top, right, bottom])) = self.image else {
            let light = self.light * self.alpha;
            return ImageCell {
                mean: light,
                peak: light,
                alpha: self.alpha,
            };
        };
        let across = [x, x + wide].map(|x| ((x - left) / (right - left)).clamp(0., 1.));
        let down = [y, y + HEIGHT].map(|y| ((y - top) / (bottom - top)).clamp(0., 1.));
        let cell = image.part([across[0], down[0], across[1], down[1]]);
        ImageCell {
            mean: cell.mean * self.alpha,
            peak: cell.peak * self.alpha,
            alpha: cell.alpha * self.alpha,
        }
    }
}

/// How high a place is.
const HEIGHT: f32 = 100. / ROWS as f32;

/// From this part on, a place is covered as a whole.
const ALL: f32 = 0.999;

/// The steps of which these two have a part. For one place it is the step that it is in.
fn within_any(range: &Range<f32>, size: f32, count: usize) -> Range<usize> {
    let first = (range.start / size).floor().clamp(0., count as f32) as usize;
    let end = (range.end / size).floor() + 1.;
    first..end.clamp(first as f32, count as f32) as usize
}

/// The brightest thing in the part of the screen between left, top, right and bottom.
pub fn brightest(light: &Light, [left, top, right, bottom]: [f32; 4], width: f32) -> f32 {
    let columns = within_any(&(left..right), width / COLUMNS as f32, COLUMNS);
    let rows = within_any(&(top..bottom), HEIGHT, ROWS);
    let places = rows.flat_map(|row| &light.peak[row * COLUMNS..][columns.clone()]);
    places.copied().fold(0., f32::max)
}

/// The same light with something dark over a part of the screen, which leaves this part of the light.
pub fn darken(light: &mut Light, [left, top, right, bottom]: [f32; 4], width: f32, left_over: f32) {
    let part = |step: usize, size: f32, from: f32, to: f32| {
        let start = step as f32 * size;
        ((to.min(start + size) - from.max(start)) / size).max(0.)
    };
    for cell in 0..CELLS {
        let across = part(cell % COLUMNS, width / COLUMNS as f32, left, right);
        let down = part(cell / COLUMNS, HEIGHT, top, bottom);
        let left = 1. - (1. - left_over) * across * down;
        light.mean[cell] *= left;
        for texts in &mut light.texts {
            texts[cell] *= left;
        }
    }
}
