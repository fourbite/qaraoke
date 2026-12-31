//! What a shape covers. What draws a shape and what looks for flashes both take this, so they never see two different things.

use super::{
    look::Area,
    picture::{Drawn, Form, Point},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Circle {
        at: Point,
        radius: f32,
    },
    /// The points of its corners. No two sides cross.
    Path(Vec<Point>),
    /// What stands upright, with the radius of its corners.
    Rect {
        area: Area,
        round: f32,
    },
}

/// How wide a letter is at most, as a part of the size of its text.
const LETTER: f32 = 1.;
/// The same for how high a text is, with the marks above and below. What reaches farther is cut off.
const HIGH: f32 = 1.5;

/// The largest that an image is drawn.
const LARGEST: f32 = 800.;

/// So many corners of a path take as long as its area. The graphics card looks at the sides near it for each pixel.
const CORNERS: f32 = 8.;
/// What the smallest shape takes, in screens: 500 of them are one and a half.
const LEAST: f32 = 0.003;

impl Drawn<'_> {
    pub fn outline(&self) -> Outline {
        let scale = self.place.scale;
        // It stays upright, at the place where its middle goes.
        let upright = |middle: Point, width: f32, height: f32, round: f32| {
            let [x, y] = self.place.of(middle);
            let (half, high) = (width * scale / 2., height * scale / 2.);
            Outline::Rect {
                area: [x - half, y - high, x + half, y + high],
                round: round * scale,
            }
        };
        let moved = |points: &[Point]| {
            Outline::Path(points.iter().map(|point| self.place.of(*point)).collect())
        };
        match self.form {
            Form::Circle { at, radius } => Outline::Circle {
                at: self.place.of(*at),
                radius: radius * scale,
            },
            Form::Path(points) => moved(points),
            Form::Rect { at, round } if self.place.turn != 0. => moved(&corners(*at, *round)),
            Form::Rect { at, round } => upright(middle(at), at[2], at[3], *round),
            Form::Image { at, .. } => {
                let most = LARGEST / scale;
                upright(middle(at), at[2].min(most), at[3].min(most), 0.)
            }
            Form::Text { at, size, text } => {
                let width = text.chars().count() as f32 * size * LETTER;
                upright(*at, width, size * HIGH, 0.)
            }
            // untested: a group is never drawn, only what is in it
            Form::Group(_) => Outline::Path(Vec::new()),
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

impl Outline {
    pub(super) fn bounds(&self) -> Area {
        match self {
            Self::Circle { at: [x, y], radius } => [x - radius, y - radius, x + radius, y + radius],
            Self::Rect { area, .. } => *area,
            Self::Path(points) => points.iter().fold(
                [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
                |[left, top, right, bottom], [x, y]| {
                    [left.min(*x), top.min(*y), right.max(*x), bottom.max(*y)]
                },
            ),
        }
    }

    /// What it takes to draw it on a screen that is this wide, in screens. `None` when nothing of it is on the screen.
    pub(super) fn cost(&self, width: f32) -> Option<f32> {
        let [left, top, right, bottom] = self.bounds();
        let inside = |from: f32, to: f32, size: f32| (to.min(size) - from.max(0.)) / size;
        let (across, down) = (inside(left, right, width), inside(top, bottom, 100.));
        if across <= 0. || down <= 0. {
            return None;
        }
        let area = across * down;
        let cost = match self {
            Self::Path(points) => area * (1. + points.len() as f32 / CORNERS),
            _ => area,
        };
        Some(cost.max(LEAST))
    }

    /// Whether a point inside of its bounds is inside of it too. `sides` are those of a path that reach the height of the point.
    pub(super) fn holds(&self, [x, y]: Point, sides: &[[Point; 2]]) -> bool {
        match self {
            Self::Circle { at, radius } => is_near([x - at[0], y - at[1]], *radius),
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
