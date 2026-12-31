//! A very small picture of what the scripts draw, really drawn: 128 x 72 points of the screen, each with the colour that is there
//! after everything lies on top of each other. The guard against flashes and the darkness behind the lyrics take it. The
//! screen itself is not read, because that would take longer than drawing.
//!
//! Nothing here is a mean. A mean of a place says the same for many small shapes side by side and for all of them on each other.

use std::sync::{Arc, LazyLock};

use super::{
    look::Area,
    outline::Outline,
    picture::{Drawn, Form, Point, Rgb},
};
use crate::{linear, luminance};

pub const COLUMNS: usize = 128;
pub const ROWS: usize = 72;
pub const POINTS: usize = COLUMNS * ROWS;

/// So many texts can lie on the same place.
const MOST_TEXTS: usize = 2;
/// Nobody knows here where in its box a text has ink. So each point has a colour for every choice of the two texts that can be on
/// it, there or not.
pub const WAYS: usize = 4;

/// How often all scripts together can cover the screen. More takes the graphics card too long, above all in 4K.
const MOST_COVERED: f32 = 10.;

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
        room - Self::part(self.0)
    }

    /// So many covered screens, as a part of the usual.
    pub fn part(screens: f32) -> f32 {
        screens / MOST_COVERED
    }
}

/// An image, as the stage draws it.
#[derive(Clone)]
pub struct ImagePixels {
    width: usize,
    height: usize,
    bytes: Arc<dyn AsRef<[u8]> + Send + Sync>,
}

impl ImagePixels {
    /// Takes blue, green, red and alpha of each pixel, row by row. `None` when that is not a whole image.
    pub fn new(width: usize, bytes: Arc<dyn AsRef<[u8]> + Send + Sync>) -> Option<Self> {
        let length = (*bytes).as_ref().len();
        let height = length.checked_div(width * 4)?;
        let is_whole = height > 0 && width * height * 4 == length;
        is_whole.then_some(Self {
            width,
            height,
            bytes,
        })
    }

    /// The colour and the alpha at a place, of which both parts are from 0 to 1.
    fn at(&self, [x, y]: Point) -> (Rgb, f32) {
        let step = |part: f32, count: usize| ((part * count as f32) as usize).min(count - 1);
        let pixel = step(y, self.height) * self.width + step(x, self.width);
        let bytes = &(*self.bytes).as_ref()[pixel * 4..][..4];
        let [blue, green, red, alpha] =
            std::array::from_fn(|channel| f32::from(bytes[channel]) / 255.);
        ([red, green, blue], alpha)
    }
}

/// Where the point is in each place, from 0 to 1 in both directions. On an even grid, a few flat shapes between two rows would
/// never be seen.
static SHIFTS: LazyLock<Vec<Point>> = LazyLock::new(|| {
    let mut state = 0_u64;
    // SplitMix64: the same numbers on every computer.
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        // untested: other numbers by chance are as good
        let mixed = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        // untested: the same
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        // untested: the same
        ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
    };
    (0..POINTS).map(|_| [next(), next()]).collect()
});

/// The light of a channel in 255ths, as the screen has it.
static LINEAR: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|value| linear(value as f32 / 255.)));

#[derive(Clone, Copy, Debug)]
struct Spot {
    colors: [Rgb; WAYS],
    /// How many texts are on it. Only two to the power of this many colours are in use.
    texts: usize,
}

impl Spot {
    fn put(&mut self, over: Rgb, alpha: f32, is_text: bool) {
        // As the graphics card mixes, in sRGB.
        let mixed = |below: Rgb| -> Rgb {
            std::array::from_fn(|at| below[at] + (over[at] - below[at]) * alpha)
        };
        let ways = 1 << self.texts;
        let (known, more) = self.colors.split_at_mut(ways);
        if is_text {
            more.iter_mut()
                .zip(known)
                .for_each(|(more, below)| *more = mixed(*below));
            self.texts += 1;
        } else {
            known.iter_mut().for_each(|color| *color = mixed(*color));
        }
    }

    /// The colour when only the texts are there whose bits are in `way`.
    fn color(&self, way: usize) -> Rgb {
        self.colors[way % (1 << self.texts)]
    }
}

/// What can flash: the light, and how much of a saturated red there is. Both are from 0 to 1.
pub type Signals = [f32; 2];

fn signals(color: Rgb) -> Signals {
    let light = color.map(|value| LINEAR[(value * 255. + 0.5) as usize]);
    let [red, green, blue] = light;
    // Which red is a saturated one, and how strong it is, are from WCAG.
    let is_red = red >= 0.8 * (red + green + blue);
    let strength = if is_red { red - green - blue } else { 0. };
    [luminance(light), strength]
}

#[derive(Clone, Debug)]
pub struct Small {
    spots: Vec<Spot>,
    /// Of the screen, which is 100 high.
    width: f32,
}

impl Default for Small {
    fn default() -> Self {
        Self::new([0.; 3], 1.)
    }
}

impl Small {
    pub fn new(below: Rgb, width: f32) -> Self {
        let spot = Spot {
            colors: [below; WAYS],
            texts: 0,
        };
        Self {
            spots: vec![spot; POINTS],
            width,
        }
    }

    /// How large a place is.
    fn step(&self) -> Point {
        [self.width / COLUMNS as f32, 100. / ROWS as f32]
    }

    fn point(&self, spot: usize) -> Point {
        let [wide, high] = self.step();
        let [across, down] = SHIFTS[spot];
        [
            ((spot % COLUMNS) as f32 + across) * wide,
            ((spot / COLUMNS) as f32 + down) * high,
        ]
    }

    /// The places that have a part of this area, row by row.
    fn rows(&self, area: Area) -> impl Iterator<Item = std::ops::Range<usize>> + use<> {
        let [wide, high] = self.step();
        let [left, top, right, bottom] = area;
        let steps = |from: f32, to: f32, size: f32, count: usize| {
            let end = (to / size).ceil().clamp(0., count as f32) as usize;
            ((from / size).max(0.) as usize).min(end)..end
        };
        let columns = steps(left, right, wide, COLUMNS);
        let rows = steps(top, bottom, high, ROWS);
        rows.map(move |row| row * COLUMNS + columns.start..row * COLUMNS + columns.end)
    }

    /// Hands over each point inside of an outline, with its place.
    fn inside(&self, outline: &Outline, mut each: impl FnMut(usize, Point)) {
        let bounds = outline.bounds();
        let [left, top, right, bottom] = bounds;
        let high = self.step()[1];
        let mut sides = Vec::new();
        for spots in self.rows(bounds) {
            let row = (spots.start / COLUMNS) as f32;
            outline.sides_between(row * high, (row + 1.) * high, &mut sides);
            for spot in spots {
                let [x, y] = self.point(spot);
                // untested: no point is ever exactly on the edge
                let is_in_bounds = x >= left && x <= right && y >= top && y <= bottom;
                if is_in_bounds && outline.holds([x, y], &sides) {
                    each(spot, [x, y]);
                }
            }
        }
    }

    fn has_room_for_text(&self, outline: &Outline) -> bool {
        let mut has_room = true;
        self.inside(outline, |spot, _| {
            has_room &= self.spots[spot].texts < MOST_TEXTS;
        });
        has_room
    }

    fn put(&mut self, shape: &Drawn, outline: &Outline, images: &[ImagePixels]) {
        let is_text = matches!(shape.form, Form::Text { .. });
        let image = match shape.form {
            Form::Image { number, .. } => images.get(*number),
            _ => None,
        };
        let [left, top, right, bottom] = outline.bounds();
        let mut covered = Vec::new();
        self.inside(outline, |spot, [x, y]| {
            let (color, alpha) = image.map_or((shape.color, 1.), |image| {
                image.at([(x - left) / (right - left), (y - top) / (bottom - top)])
            });
            covered.push((spot, color, alpha * shape.alpha));
        });
        for (spot, color, alpha) in covered {
            self.spots[spot].put(color, alpha, is_text);
        }
    }

    /// Puts the shapes of one script on top of what is there. `coming` is how many scripts share the budget, with this one. Gives
    /// the numbers of those that are drawn. The rest does not fit into the budget, is outside of the screen, or is a text on two
    /// others.
    pub fn put_on(
        &mut self,
        shapes: &[Drawn],
        images: &[ImagePixels],
        budget: &mut Budget,
        coming: usize,
    ) -> Vec<usize> {
        let share = budget.0 / coming as f32;
        let mut left = share;
        let mut drawn = Vec::with_capacity(shapes.len());
        for (number, shape) in shapes.iter().enumerate() {
            let outline = shape.outline();
            let Some(cost) = outline.cost(self.width) else {
                continue;
            };
            if cost > left {
                break;
            }
            let is_text = matches!(shape.form, Form::Text { .. });
            if is_text && !self.has_room_for_text(&outline) {
                continue;
            }
            left -= cost;
            self.put(shape, &outline, images);
            drawn.push(number);
        }
        budget.0 -= share - left;
        drawn
    }

    /// What there is at each point below the dark places, for every choice of the texts.
    pub fn seen(&self, shaded: &[(Option<Area>, f32)]) -> Vec<[Signals; WAYS]> {
        let mut left = vec![1.; POINTS];
        for (area, shade) in shaded {
            let Some(area) = area else { continue };
            let dark = Outline::Rect {
                area: *area,
                round: 0.,
            };
            self.inside(&dark, |spot, _| left[spot] *= 1. - shade);
        }
        let spots = self.spots.iter().zip(left);
        let seen = spots.map(|(spot, left)| {
            std::array::from_fn(|way| signals(spot.color(way).map(|value| value * left)))
        });
        seen.collect()
    }

    /// How much of the screen an area takes, from 0 to 1.
    pub fn part(&self, [left, top, right, bottom]: Area) -> f32 {
        (right - left) * (bottom - top) / (self.width * 100.)
    }

    /// The brightest light in this part of the screen, or right beside it.
    pub fn brightest(&self, area: Area) -> f32 {
        let spots = self.rows(area).flat_map(|row| &self.spots[row]);
        let lights = spots.flat_map(|spot| (0..WAYS).map(|way| signals(spot.color(way))[0]));
        lights.fold(0., f32::max)
    }

    pub fn points(&self) -> Vec<(Point, Rgb)> {
        let spots = self.spots.iter().enumerate();
        spots
            .map(|(number, spot)| (self.point(number), spot.color(0)))
            .collect()
    }

    #[cfg(test)]
    pub fn color(&self, column: usize, row: usize, way: usize) -> Rgb {
        self.spots[row * COLUMNS + column].color(way)
    }
}
