//! What of a shape is drawn. What draws a shape and what looks for flashes both take this, so they never see two different things.

use super::{
    cut::cut,
    look::Area,
    picture::{Drawn, Form, Point},
};

/// The screen in units, of which it is 100 high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub width: f32,
    /// How large a pixel is.
    pub pixel: f32,
}

impl Screen {
    /// For so many pixels.
    pub fn new(width: f32, height: f32) -> Self {
        let pixel = 100. / height.max(1.);
        Self {
            width: width * pixel,
            pixel,
        }
    }

    fn is_thin(&self, size: f32) -> bool {
        // A little less is still one, because nobody can write a pixel as a number of units.
        size < self.pixel * 0.99
    }

    /// On whole pixels, as GPUI would do it. `None` for what is thinner than one: GPUI would make a whole one of it here and
    /// nothing there.
    fn snap(&self, [left, top, right, bottom]: Area) -> Option<Area> {
        if self.is_thin(right - left) || self.is_thin(bottom - top) {
            return None;
        }
        let edges = |from: f32, to: f32| {
            let from = (from / self.pixel).round();
            [from, (to / self.pixel).round().max(from + 1.)].map(|edge| edge * self.pixel)
        };
        let ([left, right], [top, bottom]) = (edges(left, right), edges(top, bottom));
        Some([left, top, right, bottom])
    }

    fn has(&self, [left, top, right, bottom]: Area) -> bool {
        left < self.width && top < 100. && right > 0. && bottom > 0.
    }

    /// A rectangle without what is outside of the screen. Its corners stay as round as they are.
    fn cut(&self, [left, top, right, bottom]: Area, round: f32) -> Area {
        let edges = |from: f32, to: f32, size: f32| {
            let from = from.max((-round).min(to - 2. * round));
            [from, to.min((size + round).max(from + 2. * round))]
        };
        let ([left, right], [top, bottom]) =
            (edges(left, right, self.width), edges(top, bottom, 100.));
        [left, top, right, bottom]
    }

    fn rect(&self, area: Area, round: f32) -> Option<Outline> {
        if !self.has(area) {
            return None;
        }
        let area = self.snap(self.cut(area, round))?;
        // GPUI draws nothing at all when a corner is rounder than that.
        let most = (area[2] - area[0]).min(area[3] - area[1]) / 2.;
        Some(Outline::Rect {
            area,
            round: round.min(most),
        })
    }

    /// `thin` is how thin it is at its thinnest, as far as somebody knows.
    fn path(&self, points: Vec<Point>, thin: f32) -> Option<Outline> {
        // A little outside, so that nobody sees the cut.
        const OUTSIDE: f32 = 1.;
        let [left, top, right, bottom] = bounds_of(&points);
        if self.is_thin(thin.min(right - left).min(bottom - top)) {
            return None;
        }
        // untested: so far outside nobody sees where it ends
        let edges = [-OUTSIDE, -OUTSIDE, self.width + OUTSIDE, 100. + OUTSIDE];
        let points = cut(points, edges);
        (points.len() >= 3 && self.has(bounds_of(&points))).then_some(Outline::Path(points))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    /// The points of its corners. No two sides cross.
    Path(Vec<Point>),
    /// What stands upright, on whole pixels, with the radius of its corners. A circle is one that is as round as it can be.
    Rect { area: Area, round: f32 },
}

/// How high a text is at most, as a part of its size, with the marks above and below. What reaches farther is cut off.
const HIGH: f32 = 1.5;

/// The largest text, for a screen that is 100 high, also after it has grown.
const LARGEST_TEXT: f32 = 20.;
/// Texts come in this many sizes between one and twice as large. GPUI keeps a picture of each letter in each size.
const SIZES: f32 = 4.;

/// The size in which a text is drawn, with its number: the next smaller one of those that there are.
pub fn text_size(size: f32) -> (i32, f32) {
    let step = (size.min(LARGEST_TEXT).log2() * SIZES).floor();
    (step as i32, (step / SIZES).exp2())
}

/// The largest that an image is drawn.
const LARGEST: f32 = 800.;

/// So many corners of a path take as long as its area. The graphics card looks at the sides near it for each pixel.
const CORNERS: f32 = 8.;
/// What the smallest shape takes, in screens: 500 of them are one and a half.
const LEAST: f32 = 0.003;

impl Drawn<'_> {
    /// What of it is on this screen, or `None` when that is nothing.
    pub fn outline(&self, screen: &Screen) -> Option<Outline> {
        let scale = self.place.scale;
        // It stays upright, at the place where its middle goes.
        let upright = |middle: Point, width: f32, height: f32| {
            let [x, y] = self.place.of(middle);
            let (half, high) = (width * scale / 2., height * scale / 2.);
            [x - half, y - high, x + half, y + high]
        };
        let moved = |points: &[Point], thin: f32| {
            let points = points.iter().map(|point| self.place.of(*point));
            screen.path(points.collect(), thin * scale)
        };
        match self.form {
            Form::Circle { at, radius } => {
                let size = radius * 2.;
                screen.rect(upright(*at, size, size), radius * scale)
            }
            Form::Path(points) => moved(points, f32::MAX),
            Form::Rect { at, round } if self.place.turn != 0. => {
                moved(&corners(*at, *round), at[2].min(at[3]))
            }
            Form::Rect { at, round } => {
                screen.rect(upright(middle(at), at[2], at[3]), round * scale)
            }
            Form::Image { at, .. } => {
                let most = LARGEST / scale;
                let area = upright(middle(at), at[2].min(most), at[3].min(most));
                // All of it, because its pixels would be somewhere else on a part.
                let area = screen.snap(area).filter(|area| screen.has(*area))?;
                Some(Outline::Rect { area, round: 0. })
            }
            Form::Text { at, size, text } => {
                // No letter is wider than it is high.
                let width = text.chars().count() as f32 * size;
                screen.rect(upright(*at, width, size * HIGH), 0.)
            }
            // untested: a group is never drawn, only what is in it
            Form::Group(_) => None,
        }
    }
}

fn middle([x, y, width, height]: &[f32; 4]) -> Point {
    [x + width / 2., y + height / 2.]
}

/// The points around a rectangle, with some more where a corner is round.
pub(super) fn corners([x, y, width, height]: [f32; 4], round: f32) -> Vec<Point> {
    const STEPS: usize = 4;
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

fn bounds_of(points: &[Point]) -> Area {
    points.iter().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[left, top, right, bottom], [x, y]| {
            [left.min(*x), top.min(*y), right.max(*x), bottom.max(*y)]
        },
    )
}

impl Outline {
    pub(super) fn bounds(&self) -> Area {
        match self {
            Self::Rect { area, .. } => *area,
            Self::Path(points) => bounds_of(points),
        }
    }

    /// What it takes to draw it on this screen, in screens.
    pub(super) fn cost(&self, screen: &Screen) -> f32 {
        let [left, top, right, bottom] = self.bounds();
        let inside = |from: f32, to: f32, size: f32| (to.min(size) - from.max(0.)) / size;
        let area = inside(left, right, screen.width) * inside(top, bottom, 100.);
        let cost = match self {
            Self::Path(points) => area * (1. + points.len() as f32 / CORNERS),
            Self::Rect { .. } => area,
        };
        cost.max(LEAST)
    }

    /// Whether a point is inside. `sides` are those of a path that reach the height of the point.
    pub(super) fn holds(&self, [x, y]: Point, sides: &[[Point; 2]]) -> bool {
        match self {
            Self::Rect {
                area: [left, top, right, bottom],
                round,
            } => {
                // How far it is outside of what is left without the round corners.
                let beside = |at: f32, from: f32, to: f32| {
                    (from + round - at).max(at - (to - round)).max(0.)
                };
                is_near([beside(x, *left, *right), beside(y, *top, *bottom)], *round)
            }
            Self::Path(_) => {
                let crossed = sides.iter().filter(|[one, other]| {
                    // untested: no point is ever exactly as high as a corner, or on a side
                    (one[1] > y) != (other[1] > y)
                        && x < one[0] + (other[0] - one[0]) * (y - one[1]) / (other[1] - one[1])
                });
                crossed.count() % 2 == 1
            }
        }
    }

    /// The sides of a path that are somewhere between these two heights.
    pub(super) fn sides_between(&self, top: f32, bottom: f32, sides: &mut Vec<[Point; 2]>) {
        sides.clear();
        if let Self::Path(points) = self {
            let ends = points.iter().cycle().skip(1);
            let all = points.iter().zip(ends).map(|(one, other)| [*one, *other]);
            // untested: one side more changes nothing but the time
            sides.extend(all.filter(|[one, other]| {
                one[1].min(other[1]) <= bottom && one[1].max(other[1]) >= top
            }));
        }
    }
}

fn is_near([x, y]: Point, far: f32) -> bool {
    // untested: no point is ever exactly on the edge
    x * x + y * y <= far * far
}
