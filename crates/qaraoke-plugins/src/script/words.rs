//! Every word that a script hears and says, with its limits. `reading.rs` reads by this list, and the types for an editor and
//! the page for an AI helper in `plugins/start-here` are written from it, so they all say the same:
//!
//! `cargo run -p qaraoke-plugins --example words` writes them again, and its test fails when they are old.

use serde_json::Value;

/// A group of words: an event, an object in an answer, or one kind of shape.
#[derive(Debug)]
pub struct Thing {
    pub name: &'static str,
    pub says: &'static str,
    pub words: &'static [Word],
}

#[derive(Debug)]
pub struct Word {
    pub name: &'static str,
    pub kind: Kind,
    /// Without it, the whole answer is not taken. An event always has all of its words.
    pub is_needed: bool,
    pub says: &'static str,
}

#[derive(Debug)]
pub enum Kind {
    /// Cut to its limits.
    Number(Number),
    /// Any number that the app tells.
    Told,
    Text,
    /// The answers to the questions of the package.
    Settings,
    /// A list of numbers, which are these.
    Place(&'static [&'static str]),
    /// A list of points.
    Path,
    Color,
    Again,
    One(&'static Thing),
    Shapes,
    Parts,
}

/// The limits of a number, and what it is when nobody says it.
#[derive(Clone, Copy, Debug)]
pub struct Number {
    pub name: &'static str,
    pub from: f32,
    pub to: f32,
    pub usual: f32,
}

// untested: the compiler runs it, and the tests read the list that it makes
const fn number(name: &'static str, from: f32, to: f32, usual: f32) -> Number {
    Number {
        name,
        from,
        to,
        usual,
    }
}

/// Far enough outside of every screen.
pub const FAR: f32 = 10_000.;
pub const LYRICS_Y: Number = number("y", 30., 85., 50.);
pub const LYRICS_SIZE: Number = number("size", 0.5, 1., 1.);
pub const ROUND: Number = number("round", 0., FAR, 0.);
pub const TEXT_SIZE: Number = number("size", 1., 20., 6.);
pub const ALPHA: Number = number("alpha", 0., 1., 1.);
pub const TURN: Number = number("turn", -FAR, FAR, 0.);
pub const GROW: Number = number("grow", 0., 20., 1.);
/// One that began before the song is on its way with the first beat.
pub const FROM: Number = number("from", -1e8, 1e8, 0.);
/// What is quicker than that is no movement for the eye.
pub const OVER: Number = number("over", 50., 1e7, 1000.);

// untested: the compiler runs it, and the tests read the list that it makes
const fn word(name: &'static str, kind: Kind, says: &'static str) -> Word {
    Word {
        name,
        kind,
        is_needed: false,
        says,
    }
}

// untested: the compiler runs it, and the tests read the list that it makes
const fn needed(name: &'static str, kind: Kind, says: &'static str) -> Word {
    Word {
        is_needed: true,
        ..word(name, kind, says)
    }
}

// untested: the compiler runs it, and the tests read the list that it makes
const fn limited(number: Number, says: &'static str) -> Word {
    word(number.name, Kind::Number(number), says)
}

const AT: Word = word(
    "at",
    Kind::Told,
    "When it happens, in milliseconds of the song.",
);

/// What a script hears, by what is in `what`.
pub const EVENTS: &[Thing] = &[
    Thing {
        name: "start",
        says: "A song begins, or its screen got another shape. Draw everything each time.",
        words: &[
            AT,
            word(
                "width",
                Kind::Told,
                "How wide the screen is. It is always 100 high, and 177.8 wide on a television.",
            ),
            word("title", Kind::Text, "The title of the song."),
            word(
                "number",
                Kind::Told,
                "How many songs there were before it since the app was started.",
            ),
            word("singer", Kind::Text, "Who sings, or an empty text."),
            word(
                "settings",
                Kind::Settings,
                "The answers to the questions in plugin.json, by their id.",
            ),
        ],
    },
    Thing {
        name: "line",
        says: "Another line of the lyrics is on.",
        words: &[
            AT,
            word("line", Kind::Told, "Its number. The first is 0."),
            word("text", Kind::Text, "Its words."),
        ],
    },
    Thing {
        name: "beat",
        says: "A beat of the music.",
        words: &[
            AT,
            word(
                "beat",
                Kind::Told,
                "Its place in the bar. The first is 0, and the next ones are 1, 2 and so on.",
            ),
            word("bar", Kind::Told, "The number of the bar. The first is 0."),
            word(
                "every",
                Kind::Told,
                "How long it is until the next beat, in milliseconds.",
            ),
        ],
    },
    Thing {
        name: "points",
        says: "A song has ended with a score. Only for remembering it: the next song begins with an empty picture.",
        words: &[
            AT,
            word("points", Kind::Told, "The score, from 0 to 100."),
            word(
                "number",
                Kind::Told,
                "The song that it is for, with the number that its start had.",
            ),
        ],
    },
];

pub const PICTURE: Thing = Thing {
    name: "Picture",
    says: "What hear gives back. What it leaves out stays as it was.",
    words: &[
        word(
            "parts",
            Kind::Parts,
            "All parts, in the order in which they are drawn, the lowest first. One that is not in the list goes away.",
        ),
        word(
            "lyrics",
            Kind::One(&LYRICS),
            "Where the lyrics are. Only with place stage, and only in the answer to start and to line.",
        ),
    ],
};

pub const LYRICS: Thing = Thing {
    name: "Lyrics",
    says: "Where the app draws the words of the song, and in which colors.",
    words: &[
        limited(LYRICS_Y, "The middle of the line that is sung."),
        limited(LYRICS_SIZE, "For one unit of the usual size."),
        word("sung", Kind::Color, "The part that is sung already."),
        word("rest", Kind::Color, "The part that comes."),
    ],
};

pub const PART: Thing = Thing {
    name: "Part",
    says: "Shapes that are drawn again together.",
    words: &[
        needed("name", Kind::Text, "Another one for each part."),
        word(
            "shapes",
            Kind::Shapes,
            "The lowest first. Without it, the part keeps the shapes that it has, which costs nothing.",
        ),
    ],
};

/// The six kinds of shapes. The first word of each says which one it is.
pub const SHAPES: &[Thing] = &[
    Thing {
        name: "Rect",
        says: "A rectangle.",
        words: &[
            needed(
                "rect",
                Kind::Place(&["x", "y", "width", "height"]),
                "The corner at the top left, and its size.",
            ),
            limited(
                ROUND,
                "The radius of its corners, up to half of the shorter side.",
            ),
        ],
    },
    Thing {
        name: "Circle",
        says: "A circle.",
        words: &[needed(
            "circle",
            Kind::Place(&["x", "y", "radius"]),
            "Its middle and its radius.",
        )],
    },
    Thing {
        name: "Path",
        says: "A filled shape with corners.",
        words: &[needed(
            "path",
            Kind::Path,
            "3 to 100 points. Its sides may touch, but not cross.",
        )],
    },
    Thing {
        name: "Text",
        says: "One line of text. It never turns.",
        words: &[
            needed(
                "text",
                Kind::Text,
                "Up to 100 letters, without picture letters such as the face of a cat.",
            ),
            needed("at", Kind::Place(&["x", "y"]), "Its middle."),
            limited(TEXT_SIZE, "Its height."),
        ],
    },
    Thing {
        name: "Image",
        says: "A picture of the package. It never turns.",
        words: &[
            needed(
                "image",
                Kind::Text,
                "The name of the file: a JPEG, PNG or WebP.",
            ),
            needed(
                "at",
                Kind::Place(&["x", "y", "width", "height"]),
                "The corner at the top left, and its size.",
            ),
        ],
    },
    Thing {
        name: "Group",
        says: "Shapes that move together.",
        words: &[needed(
            "group",
            Kind::Shapes,
            "The lowest first. Groups are up to four deep.",
        )],
    },
];

/// What every shape can have as well.
pub const SHAPE: Thing = Thing {
    name: "Every",
    says: "What every shape can have as well.",
    words: &[
        word(
            "color",
            Kind::Color,
            "White without it. An image and a group have none.",
        ),
        limited(ALPHA, "How much of it covers what is below it."),
        word("move", Kind::One(&MOVE), "How it moves by itself."),
    ],
};

pub const MOVE: Thing = Thing {
    name: "Move",
    says: "Where a shape goes, and for how long. The app moves it, without another answer.",
    words: &[
        word(
            "by",
            Kind::Place(&["x", "y"]),
            "So far to the right and down.",
        ),
        limited(TURN, "So many degrees with the clock, around its middle."),
        limited(GROW, "So many times as large, from its middle."),
        limited(ALPHA, "Its alpha goes to this part of what it is."),
        limited(
            FROM,
            "When it begins, in milliseconds of the song, such as event.at.",
        ),
        limited(OVER, "How long one way takes, in milliseconds."),
        word(
            "again",
            Kind::Again,
            "true goes on again and again from the start, and \"back\" goes there and back.",
        ),
    ],
};

/// A word that no version so far knows. It is left out and breaks nothing, but mostly it is a mistake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unknown {
    pub word: String,
    /// The one that may be meant.
    pub near: Option<&'static str>,
}

/// The words of an answer that are not on the list, each once.
pub fn unknown(answer: &Value) -> Vec<Unknown> {
    let mut found = Vec::new();
    look_at(answer, &[&PICTURE], &mut found);
    found
}

/// Looks through an object that can have the words of these things.
fn look_at(object: &Value, things: &[&'static Thing], found: &mut Vec<Unknown>) {
    for (name, value) in object.as_object().into_iter().flatten() {
        let mut words = things.iter().flat_map(|thing| thing.words);
        match words.find(|word| word.name == name) {
            Some(word) => look_into(&word.kind, value, found),
            None => {
                let new = Unknown {
                    word: name.clone(),
                    near: nearest(name, names_of(things)),
                };
                if !found.contains(&new) {
                    found.push(new);
                }
            }
        }
    }
}

fn look_into(kind: &Kind, value: &Value, found: &mut Vec<Unknown>) {
    let things: Vec<&'static Thing> = match kind {
        Kind::One(thing) => return look_at(value, &[thing], found),
        Kind::Parts => vec![&PART],
        Kind::Shapes => SHAPES.iter().chain([&SHAPE]).collect(),
        _ => return,
    };
    for one in value.as_array().into_iter().flatten() {
        look_at(one, &things, found);
    }
}

/// How many letters may be wrong in a word that is still taken for another one.
const MOST_WRONG: usize = 2;

fn names_of(things: &[&'static Thing]) -> impl Iterator<Item = &'static str> {
    let words = things.iter().flat_map(|thing| thing.words);
    words.map(|word| word.name)
}

/// The one of these names that is likely meant.
pub(crate) fn nearest(
    name: &str,
    names: impl Iterator<Item = &'static str>,
) -> Option<&'static str> {
    let far = names.map(|known| (letters_apart(&name.to_lowercase(), known), known));
    let (wrong, near) = far.min_by_key(|(wrong, _)| *wrong)?;
    // Two letters make another word out of a very short one.
    (wrong <= MOST_WRONG && wrong < near.len().min(name.len())).then_some(near)
}

/// How many letters have to be changed, added or taken away to make one word out of the other.
fn letters_apart(one: &str, other: &str) -> usize {
    let other: Vec<_> = other.chars().collect();
    let mut row: Vec<_> = (0..=other.len()).collect();
    for letter in one.chars() {
        let mut before = row[0];
        row[0] += 1;
        for (at, wanted) in other.iter().enumerate() {
            let changed = before + usize::from(letter != *wanted);
            before = row[at + 1];
            row[at + 1] = changed.min(before + 1).min(row[at] + 1);
        }
    }
    row[other.len()]
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn unknown_in(answer: &Value) -> Vec<(String, Option<&'static str>)> {
        let all = unknown(answer).into_iter();
        all.map(|one| (one.word, one.near)).collect()
    }

    #[test]
    fn a_word_that_nobody_knows_is_found_with_the_one_that_is_meant() {
        let answer = json!({
            "part": [], "lyrics": {"Y": 40, "colour": "#ffffff"},
            "parts": [{"name": "a", "shape": [], "shapes": [
                {"circle": [1, 2, 3], "colour": "#ffffff", "move": {"trun": 3, "again": true}},
                {"group": [{"rect": [1, 2, 3, 4], "opacity": 1, "colour": "#ffffff"}]},
            ]}],
        });
        let near = |word: &str, near| (word.to_owned(), near);
        let mut found = unknown_in(&answer);
        found.sort();
        let expected = [
            near("Y", Some("y")),
            near("colour", None),
            near("colour", Some("color")),
            near("opacity", None),
            near("part", Some("parts")),
            near("shape", Some("shapes")),
            near("trun", Some("turn")),
        ];
        assert_eq!(found, expected);
        let shape = json!({"parts": [{"shapes": [{"colour": 1, "sized": 1, "a": 1}]}]});
        let expected = [
            near("a", None),
            near("colour", Some("color")),
            near("sized", Some("size")),
        ];
        let mut found = unknown_in(&shape);
        found.sort();
        assert_eq!(found, expected);
    }

    #[test]
    fn what_is_known_or_no_object_is_no_word() {
        let shape =
            json!({"text": "a", "at": [0, 0], "size": 3, "alpha": 1, "move": {"by": [1, 1]}});
        let known = json!({"parts": [{"name": "a", "shapes": [shape, 7]}, 1], "lyrics": {"y": 40}});
        for answer in [known, json!(7), json!({"parts": 1, "lyrics": []})] {
            assert_eq!(unknown(&answer), [], "{answer}");
        }
    }

    #[test]
    fn letters_apart_are_counted() {
        for (one, other, count) in [
            ("", "", 0),
            ("", "abc", 3),
            ("abc", "", 3),
            ("color", "color", 0),
            ("colour", "color", 1),
            ("colr", "color", 1),
            ("colar", "color", 1),
            ("trun", "turn", 2),
            ("kitten", "sitting", 3),
        ] {
            assert_eq!(letters_apart(one, other), count, "{one}, {other}");
        }
    }
}
