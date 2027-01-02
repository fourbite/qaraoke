//! Reads what a script answers. It is checked once, here, and trusted after that. The text of an error is for the one who
//! makes the script.

use std::sync::Arc;

use serde_json::{Map, Value};

use super::{
    lines::Wrong,
    picture::{Again, Form, Load, Lyrics, Move, Part, Picture, Point, Rgb, Shape},
    words::{self, FAR, Number},
};

pub const MOST_PARTS: usize = 16;
/// In a whole picture, with what stays from the one before.
pub const MOST: Load = Load {
    shapes: 500,
    points: 5_000,
    letters: 2_000,
};
pub const MOST_POINTS: usize = 100;
/// In one text, and in the name of a part.
pub const MOST_LETTERS: usize = 100;
pub const MOST_GROUPS: usize = 4;

type Object = Map<String, Value>;

impl Load {
    fn with(self, other: Self) -> Self {
        Self {
            shapes: self.shapes + other.shapes,
            points: self.points + other.points,
            letters: self.letters + other.letters,
        }
    }

    fn check(&self) -> Result<(), String> {
        for (count, most, what) in [
            (self.shapes, MOST.shapes, "shapes"),
            (self.points, MOST.points, "points in paths"),
            (self.letters, MOST.letters, "letters"),
        ] {
            if count > most {
                return Err(format!("there are more than {most} {what}"));
            }
        }
        Ok(())
    }
}

impl Picture {
    pub(super) fn load(&self) -> Load {
        let parts = self.parts.iter();
        parts.fold(Load::default(), |load, part| load.with(part.load))
    }

    /// Takes over from the picture before what the answer does not say. `images` has the names of the pictures in the
    /// package. The lyrics do not count when they `stay`.
    pub(super) fn read(
        answer: &Value,
        before: &Self,
        images: &[String],
        stay: bool,
    ) -> Result<Self, Wrong> {
        let answer = answer.as_object().ok_or("the answer is not an object")?;
        let lyrics = answer.get("lyrics").filter(|_| !stay);
        let lyrics = lyrics.map(|from| at_word("lyrics", from, read_lyrics(from)));
        let parts = answer.get("parts");
        let parts = parts.map(|parts| read_parts(parts, before, images));
        Ok(Self {
            lyrics: lyrics.unwrap_or(Ok(before.lyrics))?,
            parts: parts.unwrap_or_else(|| Ok(before.parts.clone()))?,
        })
    }
}

fn read_lyrics(from: &Value) -> Result<Lyrics, String> {
    let from = object(from, "lyrics")?;
    let color = |name| from.get(name).map(read_color).transpose();
    Ok(Lyrics {
        y: number(from, words::LYRICS_Y)?,
        size: number(from, words::LYRICS_SIZE)?,
        sung: color("sung")?,
        rest: color("rest")?,
    })
}

fn read_parts(from: &Value, before: &Picture, images: &[String]) -> Result<Vec<Arc<Part>>, Wrong> {
    let from = list(from, "parts")?;
    if from.len() > MOST_PARTS {
        return Err(format!("there are more than {MOST_PARTS} parts").into());
    }
    let mut parts: Vec<Arc<Part>> = Vec::with_capacity(from.len());
    let mut load = Load::default();
    for part in from {
        let part = read_part(object(part, "a part")?, before, images)?;
        if parts.iter().any(|other| other.name == part.name) {
            let text = format!("two parts are called {}", part.name);
            return Err(Wrong::from(text).near("name", &part.name.as_str().into()));
        }
        load = load.with(part.load);
        load.check()?;
        parts.push(part);
    }
    Ok(parts)
}

fn read_part(from: &Object, before: &Picture, images: &[String]) -> Result<Arc<Part>, Wrong> {
    let name = from.get("name").ok_or("a part has no name")?;
    let name = line(name, "the name of a part")?;
    let Some(shapes) = from.get("shapes") else {
        let kept = before.parts.iter().find(|part| part.name == name);
        let missing = || Wrong::from(format!("there is no part {name} from before"));
        let kept = kept.ok_or_else(|| missing().near("name", &name.into()))?;
        return Ok(kept.clone());
    };
    let mut reader = Reader {
        images,
        load: Load::default(),
    };
    let shapes = reader.shapes(shapes, 0);
    let shapes = shapes.map_err(|wrong| wrong.in_part(name))?;
    Ok(Arc::new(Part {
        name: name.to_owned(),
        shapes,
        load: reader.load,
    }))
}

struct Reader<'a> {
    images: &'a [String],
    load: Load,
}

impl Reader<'_> {
    /// Counts before it reads on, so that a long list costs nothing.
    fn count(&mut self, load: Load) -> Result<(), String> {
        self.load = self.load.with(load);
        self.load.check()
    }

    fn shapes(&mut self, from: &Value, depth: usize) -> Result<Vec<Shape>, Wrong> {
        let from = list(from, "shapes")?;
        self.count(Load {
            shapes: from.len(),
            ..Load::default()
        })?;
        let shapes = from.iter().enumerate().map(|(number, shape)| {
            let read = object(shape, "a shape").map_err(Wrong::from);
            let read = read.and_then(|shape| self.shape(shape, depth));
            read.map_err(|wrong| wrong.in_shape(number))
        });
        shapes.collect()
    }

    fn shape(&mut self, from: &Object, depth: usize) -> Result<Shape, Wrong> {
        let color = from.get("color");
        let color = color.map(|color| at_word("color", color, read_color(color)));
        let moves = from.get("move");
        let moves = moves.map(|moves| at_word("move", moves, read_move(moves)));
        Ok(Shape {
            form: self.form(from, depth)?,
            color: color.unwrap_or(Ok([1.; 3]))?,
            alpha: number(from, words::ALPHA)
                .map_err(|text| Wrong::from(text).near(words::ALPHA.name, &Value::Null))?,
            moves: moves.transpose()?,
        })
    }

    fn form(&mut self, from: &Object, depth: usize) -> Result<Form, Wrong> {
        let (kind, value) = kind_of(from)?;
        let form = match kind {
            "rect" => read_rect(value, from),
            "circle" => read_circle(value),
            "path" => self.path(value),
            "text" => self.text(value, from),
            "image" => self.image(value, from),
            _ => return self.group(value, depth),
        };
        at_word(kind, value, form)
    }

    fn group(&mut self, shapes: &Value, depth: usize) -> Result<Form, Wrong> {
        if depth == MOST_GROUPS {
            return Err(format!("groups are more than {MOST_GROUPS} deep").into());
        }
        self.shapes(shapes, depth + 1).map(Form::Group)
    }

    fn path(&mut self, points: &Value) -> Result<Form, String> {
        let points = list(points, "a path")?;
        if !(3..=MOST_POINTS).contains(&points.len()) {
            return Err(format!("a path has 3 to {MOST_POINTS} points"));
        }
        self.count(Load {
            points: points.len(),
            ..Load::default()
        })?;
        let points = points.iter().map(numbers).collect::<Result<Vec<_>, _>>()?;
        if crosses_itself(&points) {
            return Err("two sides of a path cross each other".to_owned());
        }
        Ok(Form::Path(points))
    }

    fn text(&mut self, text: &Value, from: &Object) -> Result<Form, String> {
        let text = line(text, "a text")?;
        self.count(Load {
            letters: text.chars().count(),
            ..Load::default()
        })?;
        Ok(Form::Text {
            at: numbers(from.get("at").ok_or("a text has no place")?)?,
            size: number(from, words::TEXT_SIZE)?,
            text: text.to_owned(),
        })
    }

    fn image(&self, name: &Value, from: &Object) -> Result<Form, String> {
        let number = self.images.iter().position(|image| *name == **image);
        Ok(Form::Image {
            number: number.ok_or_else(|| format!("the package has no picture {name}"))?,
            at: area(from.get("at").ok_or("an image has no place")?)?,
        })
    }
}

/// With the word at which something is wrong, when `read` is an error.
fn at_word<T>(word: &'static str, value: &Value, read: Result<T, String>) -> Result<T, Wrong> {
    read.map_err(|text| Wrong::from(text).near(word, value))
}

/// What a shape is, with what says where.
fn kind_of(from: &Object) -> Result<(&'static str, &Value), Wrong> {
    let kinds = || words::SHAPES.iter().map(|shape| shape.words[0].name);
    let mut found = kinds().filter_map(|kind| Some((kind, from.get(kind)?)));
    match (found.next(), found.next()) {
        (Some(kind), None) => Ok(kind),
        _ => {
            let all: Vec<_> = kinds().collect();
            let wrong = Wrong::from(format!("a shape is one of {}", all.join(", ")));
            Err(match from.iter().next() {
                Some((word, value)) => wrong.near(word, value),
                None => wrong,
            })
        }
    }
}

fn read_rect(at: &Value, from: &Object) -> Result<Form, String> {
    let at = area(at)?;
    // GPUI draws nothing at all when a corner is rounder than that.
    let most = at[2].min(at[3]) / 2.;
    Ok(Form::Rect {
        at,
        round: number(from, words::ROUND)?.min(most),
    })
}

/// Whether two sides cross. They may touch. The guard against flashes would have to look for every such place in each frame.
fn crosses_itself(points: &[Point]) -> bool {
    let side = |at: usize| {
        let ends = [points[at], points[(at + 1) % points.len()]];
        ends.map(|point| point.map(f64::from))
    };
    // On which side of a line a point is.
    let turn = |[a, b]: [[f64; 2]; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let is_between = |line, [a, b]: [[f64; 2]; 2]| turn(line, a) * turn(line, b) < 0.;
    (0..points.len()).any(|one| {
        let one_side = side(one);
        // untested: looking at a side twice only takes time
        (one + 1..points.len()).any(|other| {
            let other_side = side(other);
            is_between(one_side, other_side) && is_between(other_side, one_side)
        })
    })
}

fn read_circle(from: &Value) -> Result<Form, String> {
    let [x, y, radius] = numbers(from)?;
    Ok(Form::Circle {
        at: [x, y],
        radius: radius.max(0.),
    })
}

fn read_move(from: &Value) -> Result<Move, String> {
    let from = object(from, "a movement")?;
    Ok(Move {
        by: from.get("by").map_or(Ok([0.; 2]), numbers)?,
        alpha: number(from, words::ALPHA)?,
        turn: number(from, words::TURN)?,
        grow: number(from, words::GROW)?,
        from: number(from, words::FROM)?,
        over: number(from, words::OVER)?,
        again: read_again(from.get("again"))?,
    })
}

fn read_again(from: Option<&Value>) -> Result<Again, String> {
    match from {
        None | Some(Value::Bool(false)) => Ok(Again::Once),
        Some(Value::Bool(true)) => Ok(Again::Always),
        Some(back) if back == "back" => Ok(Again::Back),
        Some(_) => Err("again is true or \"back\"".to_owned()),
    }
}

pub(super) fn object<'a>(from: &'a Value, what: &str) -> Result<&'a Object, String> {
    from.as_object().ok_or(format!("{what} is not an object"))
}

pub(super) fn list<'a>(from: &'a Value, what: &str) -> Result<&'a [Value], String> {
    let list = from.as_array().ok_or(format!("{what} is not a list"))?;
    Ok(list)
}

pub(super) fn line<'a>(from: &'a Value, what: &str) -> Result<&'a str, String> {
    let is_line =
        |text: &&str| text.chars().count() <= MOST_LETTERS && !text.contains(char::is_control);
    let wrong = || format!("{what} is not one line of up to {MOST_LETTERS} letters");
    from.as_str().filter(is_line).ok_or_else(wrong)
}

/// A number that goes too far is cut to the limit, so that a small mistake in reckoning does not cost the whole answer.
fn number(object: &Object, word: Number) -> Result<f32, String> {
    let Some(value) = object.get(word.name) else {
        return Ok(word.usual);
    };
    let value = value.as_f64();
    let value = value.ok_or_else(|| format!("{} is not a number", word.name))?;
    Ok(cut_to(value, word.from, word.to))
}

fn cut_to(value: f64, from: f32, to: f32) -> f32 {
    value.clamp(f64::from(from), f64::from(to)) as f32
}

/// The same for a place. A number that is none, or is infinite, came as `null`.
fn numbers<const COUNT: usize>(from: &Value) -> Result<[f32; COUNT], String> {
    let wrong = || format!("a place has {COUNT} numbers");
    let from = from.as_array().filter(|from| from.len() == COUNT);
    let mut numbers = [0.; COUNT];
    for (number, from) in numbers.iter_mut().zip(from.ok_or_else(wrong)?) {
        *number = cut_to(from.as_f64().ok_or_else(wrong)?, -FAR, FAR);
    }
    Ok(numbers)
}

fn area(from: &Value) -> Result<[f32; 4], String> {
    let [x, y, width, height] = numbers(from)?;
    Ok([x, y, width.max(0.), height.max(0.)])
}

fn read_color(from: &Value) -> Result<Rgb, String> {
    let digits = from.as_str().and_then(|text| text.strip_prefix('#'));
    let is_digits =
        |digits: &&str| digits.len() == 6 && digits.bytes().all(|it| it.is_ascii_hexdigit());
    let value = digits
        .filter(is_digits)
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or("a color is not like #1a2b3c")?;
    let [_, rgb @ ..] = value.to_be_bytes();
    Ok(rgb.map(|value| f32::from(value) / 255.))
}
