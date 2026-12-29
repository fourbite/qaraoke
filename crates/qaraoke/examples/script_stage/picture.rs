//! What a script answers: where the lyrics are, and shapes. It is checked once, here, and trusted after that.
//!
//! The screen is 100 high, and as wide as its shape says: 177.8 on a television.

use std::{ops::RangeInclusive, time::Duration};

use serde_json::{Map, Value};

pub const MOST_SHAPES: usize = 500;
const MOST_POINTS: usize = 100;
const MOST_LETTERS: usize = 100;
const MOST_GROUPS: usize = 4;
/// Far enough outside of every screen.
const FAR: f32 = 10_000.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub rgb: [f32; 3],
    pub alpha: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub lyrics: Lyrics,
    pub shapes: Vec<Shape>,
}

/// The words are drawn by the app. This is what a script may say about them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lyrics {
    /// The middle of the current line.
    pub y: f32,
    /// For one unit of the usual size.
    pub size: f32,
    pub sung: Option<[f32; 3]>,
    pub rest: Option<[f32; 3]>,
}

impl Default for Lyrics {
    fn default() -> Self {
        Self {
            y: 50.,
            size: 1.,
            sung: None,
            rest: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    form: Form,
    color: Color,
    moves: Option<Move>,
}

/// Every place is the one that the script gave. A group and a movement come on top.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Rect {
        at: [f32; 4],
        round: f32,
    },
    Circle {
        at: [f32; 2],
        radius: f32,
    },
    Path(Vec<[f32; 2]>),
    /// `at` is the middle.
    Text {
        at: [f32; 2],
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
struct Move {
    by: [f32; 2],
    alpha: f32,
    from: f32,
    over: f32,
    again: Again,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Again {
    Once,
    /// From the start.
    Always,
    /// There and back.
    Back,
}

impl Move {
    /// How far it is, from 0 to 1.
    fn part(&self, now: f32) -> f32 {
        let part = ((now - self.from) / self.over).max(0.);
        match self.again {
            Again::Once => part.min(1.),
            Again::Always => part.fract(),
            Again::Back => 1. - (part % 2. - 1.).abs(),
        }
    }
}

/// A shape at one moment, with all groups and movements worked out.
pub struct Drawn<'a> {
    pub form: &'a Form,
    pub by: [f32; 2],
    pub color: Color,
}

impl Picture {
    /// From the lowest to the highest one.
    pub fn at(&self, now: Duration) -> Vec<Drawn<'_>> {
        let mut drawn = Vec::new();
        place(
            &self.shapes,
            [0.; 2],
            1.,
            now.as_secs_f32() * 1000.,
            &mut drawn,
        );
        drawn
    }

    /// The text of an error is for the one who makes the script.
    pub fn read(answer: &str, images: &[String]) -> Result<Self, String> {
        let answer: Value =
            serde_json::from_str(answer).map_err(|_| "the answer is not JSON".to_owned())?;
        let answer = answer.as_object().ok_or("the answer is not an object")?;
        let mut left = MOST_SHAPES;
        Ok(Self {
            lyrics: match answer.get("lyrics") {
                Some(lyrics) => read_lyrics(lyrics.as_object().ok_or("lyrics is not an object")?)?,
                None => Lyrics::default(),
            },
            shapes: match answer.get("shapes") {
                Some(shapes) => read_shapes(shapes, images, &mut left, 0)?,
                None => Vec::new(),
            },
        })
    }
}

fn place<'a>(shapes: &'a [Shape], by: [f32; 2], alpha: f32, now: f32, drawn: &mut Vec<Drawn<'a>>) {
    for shape in shapes {
        let (mut by, mut alpha) = (by, alpha * shape.color.alpha);
        if let Some(moves) = &shape.moves {
            let part = moves.part(now);
            by[0] += moves.by[0] * part;
            by[1] += moves.by[1] * part;
            alpha *= 1. + (moves.alpha - 1.) * part;
        }
        if let Form::Group(shapes) = &shape.form {
            place(shapes, by, alpha, now, drawn);
        } else {
            let rgb = shape.color.rgb;
            drawn.push(Drawn {
                form: &shape.form,
                by,
                color: Color { rgb, alpha },
            });
        }
    }
}

type Object = Map<String, Value>;

fn read_lyrics(from: &Object) -> Result<Lyrics, String> {
    let color = |name| from.get(name).map(read_color).transpose();
    Ok(Lyrics {
        y: number(from, "y", 50., 15.0..=85.)?,
        size: number(from, "size", 1., 0.5..=1.)?,
        sung: color("sung")?,
        rest: color("rest")?,
    })
}

fn read_shapes(
    from: &Value,
    images: &[String],
    left: &mut usize,
    depth: usize,
) -> Result<Vec<Shape>, String> {
    let from = from.as_array().ok_or("shapes is not a list")?;
    if from.len() > *left {
        return Err(format!("there are more than {MOST_SHAPES} shapes"));
    }
    *left -= from.len();
    from.iter()
        .map(|shape| {
            let shape = shape.as_object().ok_or("a shape is not an object")?;
            read_shape(shape, images, left, depth)
        })
        .collect()
}

fn read_shape(
    from: &Object,
    images: &[String],
    left: &mut usize,
    depth: usize,
) -> Result<Shape, String> {
    let form = if let Some(at) = from.get("rect") {
        Form::Rect {
            at: numbers(at)?,
            round: number(from, "round", 0., 0.0..=100.)?,
        }
    } else if let Some(at) = from.get("circle") {
        let [x, y, radius] = numbers(at)?;
        Form::Circle { at: [x, y], radius }
    } else if let Some(points) = from.get("path") {
        let points = points.as_array().ok_or("a path is not a list")?;
        if !(3..=MOST_POINTS).contains(&points.len()) {
            return Err(format!("a path has 3 to {MOST_POINTS} points"));
        }
        Form::Path(points.iter().map(numbers).collect::<Result<_, _>>()?)
    } else if let Some(text) = from.get("text") {
        let text = text.as_str().ok_or("a text is not a text")?;
        if text.chars().count() > MOST_LETTERS || text.contains(char::is_control) {
            return Err(format!(
                "a text is one line of up to {MOST_LETTERS} letters"
            ));
        }
        Form::Text {
            at: numbers(from.get("at").ok_or("a text has no place")?)?,
            size: number(from, "size", 6., 1.0..=60.)?,
            text: text.to_owned(),
        }
    } else if let Some(name) = from.get("image") {
        let number = images.iter().position(|image| *name == **image);
        Form::Image {
            number: number.ok_or_else(|| format!("the package has no picture {name}"))?,
            at: numbers(from.get("at").ok_or("an image has no place")?)?,
        }
    } else if let Some(shapes) = from.get("group") {
        if depth == MOST_GROUPS {
            return Err(format!("groups are more than {MOST_GROUPS} deep"));
        }
        Form::Group(read_shapes(shapes, images, left, depth + 1)?)
    } else {
        return Err("a shape is of no kind that there is".to_owned());
    };
    Ok(Shape {
        form,
        color: Color {
            rgb: from.get("color").map_or(Ok([1.; 3]), read_color)?,
            alpha: number(from, "alpha", 1., 0.0..=1.)?,
        },
        moves: from.get("move").map(read_move).transpose()?,
    })
}

fn read_move(from: &Value) -> Result<Move, String> {
    let from = from.as_object().ok_or("a movement is not an object")?;
    Ok(Move {
        by: from.get("by").map_or(Ok([0.; 2]), numbers)?,
        alpha: number(from, "alpha", 1., 0.0..=1.)?,
        from: number(from, "from", 0., 0.0..=1e8)?,
        over: number(from, "over", 1000., 50.0..=1e7)?,
        again: match from.get("again") {
            None | Some(Value::Bool(false)) => Again::Once,
            Some(Value::Bool(true)) => Again::Always,
            Some(back) if back == "back" => Again::Back,
            Some(_) => return Err("again is true or \"back\"".to_owned()),
        },
    })
}

fn number(from: &Object, name: &str, usual: f32, room: RangeInclusive<f32>) -> Result<f32, String> {
    let Some(value) = from.get(name) else {
        return Ok(usual);
    };
    let value = value.as_f64().map(|value| value as f32);
    value.filter(|value| room.contains(value)).ok_or_else(|| {
        format!(
            "{name} is not a number from {} to {}",
            room.start(),
            room.end()
        )
    })
}

/// JSON has no number that is none, and what is infinite is `null` there.
fn numbers<const COUNT: usize>(from: &Value) -> Result<[f32; COUNT], String> {
    let wrong = || format!("a place has {COUNT} numbers up to {FAR}");
    let from = from.as_array().filter(|from| from.len() == COUNT);
    let mut numbers = [0.; COUNT];
    for (number, from) in numbers.iter_mut().zip(from.ok_or_else(wrong)?) {
        let value = from.as_f64().map(|value| value as f32);
        *number = value.filter(|value| value.abs() <= FAR).ok_or_else(wrong)?;
    }
    Ok(numbers)
}

fn read_color(from: &Value) -> Result<[f32; 3], String> {
    let digits = from
        .as_str()
        .and_then(|text| text.strip_prefix('#'))
        .filter(|digits| digits.len() == 6);
    let value = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok());
    let value = value.ok_or("a color is not like #1a2b3c")?;
    Ok([16, 8, 0].map(|shift| (value >> shift & 0xFF) as f32 / 255.))
}
