//! What a script draws: shapes in parts, and where each of them is at a moment of the song. `reading.rs` makes a picture from
//! an answer.
//!
//! The screen is 100 high, and as wide as its shape says: 177.8 on a television.

use std::{sync::Arc, time::Duration};

use super::words::{GROW, LYRICS_SIZE, LYRICS_Y};

/// How many times as large a shape gets, with all groups around it. Larger numbers are too rough to say where it is.
pub(super) const MOST_GROWN: f32 = GROW.to;

/// Red, green and blue, each from 0 to 1.
pub type Rgb = [f32; 3];
pub type Point = [f32; 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub lyrics: Lyrics,
    /// From the lowest to the highest one. A part that stays is the same one in the next picture.
    pub parts: Vec<Arc<Part>>,
}

/// The words are drawn by the app. This is what a script may say about them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lyrics {
    /// The middle of the current line.
    pub y: f32,
    /// For one unit of the usual size.
    pub size: f32,
    pub sung: Option<Rgb>,
    pub rest: Option<Rgb>,
}

impl Default for Lyrics {
    fn default() -> Self {
        Self {
            y: LYRICS_Y.usual,
            size: LYRICS_SIZE.usual,
            sung: None,
            rest: None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub(super) shapes: Vec<Shape>,
    pub(super) load: Load,
}

/// How much there is of what takes time to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Load {
    pub shapes: usize,
    pub points: usize,
    pub letters: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub(super) form: Form,
    pub(super) color: Rgb,
    pub(super) alpha: f32,
    pub(super) moves: Option<Move>,
}

/// Every place is the one that the script gave. A group and a movement come on top.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// Left, top, width and height.
    Rect {
        at: [f32; 4],
        round: f32,
    },
    Circle {
        at: Point,
        radius: f32,
    },
    Path(Vec<Point>),
    /// `at` is the middle.
    Text {
        at: Point,
        size: f32,
        text: String,
    },
    /// The number of the picture in the package.
    Image {
        at: [f32; 4],
        number: usize,
    },
    Group(Vec<Shape>),
}

/// It counts from a place in the song and not from the answer. So a late answer makes nothing jump, and what comes in one
/// picture after the other goes on in the same movement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub(super) by: Point,
    pub(super) alpha: f32,
    /// In degrees, with the clock.
    pub(super) turn: f32,
    /// How many times as large it gets.
    pub(super) grow: f32,
    /// In milliseconds.
    pub(super) from: f32,
    pub(super) over: f32,
    pub(super) again: Again,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    Once,
    /// From the start.
    Always,
    /// There and back.
    Back,
}

/// A moment of the song.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    pub at: Duration,
    /// The system asks for less motion, so a shape is where it goes, without the way there.
    pub is_still: bool,
}

impl Move {
    /// How far it is, from 0 to 1.
    fn part(&self, Moment { at, is_still }: Moment) -> f32 {
        let part = ((at.as_secs_f32() * 1000. - self.from) / self.over).max(0.);
        match (self.again, is_still) {
            (Again::Once, false) => part.min(1.),
            (Again::Once, true) => part.ceil().min(1.),
            (Again::Always, false) => part.fract(),
            (Again::Always, true) => 1.,
            (Again::Back, false) => 1. - (part % 2. - 1.).abs(),
            // It ends where it began.
            (Again::Back, true) => 0.,
        }
    }
}

/// Makes a shape larger, turns it, and then puts it somewhere else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub scale: f32,
    /// In degrees.
    pub turn: f32,
    pub by: Point,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            scale: 1.,
            turn: 0.,
            by: [0.; 2],
        }
    }
}

impl Place {
    pub fn of(&self, [x, y]: Point) -> Point {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let [x, y] = [x * self.scale, y * self.scale];
        [
            x * cos - y * sin + self.by[0],
            x * sin + y * cos + self.by[1],
        ]
    }

    /// `inner` first, and then this.
    fn after(&self, inner: Self) -> Self {
        Self {
            scale: self.scale * inner.scale,
            turn: self.turn + inner.turn,
            by: self.of(inner.by),
        }
    }

    /// Around a point that stays where it is, apart from `by`.
    fn around([x, y]: Point, scale: f32, turn: f32, by: Point) -> Self {
        let mut place = Self {
            scale,
            turn,
            by: [0.; 2],
        };
        let [to_x, to_y] = place.of([x, y]);
        place.by = [x - to_x + by[0], y - to_y + by[1]];
        place
    }
}

/// A shape at one moment, with all groups and movements worked out. It is never a group.
#[derive(Clone, Copy, Debug)]
pub struct Drawn<'a> {
    pub form: &'a Form,
    pub place: Place,
    pub color: Rgb,
    pub alpha: f32,
    /// Which part it belongs to, and its number among all shapes in there.
    pub part: usize,
    pub number: usize,
}

impl Picture {
    /// Whether something of it is somewhere else at another moment.
    pub(super) fn moves(&self) -> bool {
        self.parts.iter().any(|part| any_moves(&part.shapes))
    }

    /// From the lowest to the highest one. What cannot be seen is left out.
    pub fn at(&self, moment: Moment) -> Vec<Drawn<'_>> {
        let mut drawn = Vec::new();
        for (part, it) in self.parts.iter().enumerate() {
            let mut placing = Placing {
                moment,
                part,
                number: 0,
                drawn: &mut drawn,
            };
            placing.add(&it.shapes, Place::default(), 1.);
        }
        drawn
    }
}

fn any_moves(shapes: &[Shape]) -> bool {
    shapes.iter().any(|shape| match &shape.form {
        _ if shape.moves.is_some() => true,
        Form::Group(shapes) => any_moves(shapes),
        _ => false,
    })
}

struct Placing<'a, 'b> {
    moment: Moment,
    part: usize,
    number: usize,
    drawn: &'b mut Vec<Drawn<'a>>,
}

impl<'a> Placing<'a, '_> {
    fn add(&mut self, shapes: &'a [Shape], place: Place, alpha: f32) {
        for shape in shapes {
            let (mut place, mut alpha) = (place, alpha * shape.alpha);
            if let Some(moves) = &shape.moves {
                let part = moves.part(self.moment);
                let middle = middle(&shape.form);
                let by = moves.by.map(|by| by * part);
                let most = MOST_GROWN / place.scale.max(f32::MIN_POSITIVE);
                let scale = (1. + (moves.grow - 1.) * part).min(most);
                place = place.after(Place::around(middle, scale, moves.turn * part, by));
                alpha *= 1. + (moves.alpha - 1.) * part;
            }
            let number = self.number;
            self.number += 1;
            if let Form::Group(shapes) = &shape.form {
                self.add(shapes, place, alpha);
            } else if alpha > 0. && place.scale > 0. {
                self.drawn.push(Drawn {
                    form: &shape.form,
                    place,
                    color: shape.color,
                    alpha,
                    part: self.part,
                    number,
                });
            }
        }
    }
}

fn middle(form: &Form) -> Point {
    let [left, top, right, bottom] = bounds(form);
    [(left + right) / 2., (top + bottom) / 2.]
}

/// Left, top, right and bottom, as the script gave it.
pub(super) fn bounds(form: &Form) -> [f32; 4] {
    match form {
        Form::Rect { at, .. } | Form::Image { at, .. } => {
            [at[0], at[1], at[0] + at[2], at[1] + at[3]]
        }
        Form::Circle { at: [x, y], radius } => [x - radius, y - radius, x + radius, y + radius],
        Form::Text { at: [x, y], .. } => [*x, *y, *x, *y],
        Form::Path(points) => around(points.iter().map(|[x, y]| [*x, *y, *x, *y])),
        Form::Group(shapes) => around(shapes.iter().map(|shape| bounds(&shape.form))),
    }
}

fn around(all: impl Iterator<Item = [f32; 4]>) -> [f32; 4] {
    let both = |one: [f32; 4], other: [f32; 4]| {
        [
            one[0].min(other[0]),
            one[1].min(other[1]),
            one[2].max(other[2]),
            one[3].max(other[3]),
        ]
    };
    // A group can be empty.
    all.reduce(both).unwrap_or_default()
}
