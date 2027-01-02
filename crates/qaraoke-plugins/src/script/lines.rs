//! Where in a script a mistake is, for the one who makes it.

use serde_json::Value;

use super::Miss;
use crate::package::shown;

/// What a script did wrong, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub miss: Miss,
    /// Which shape of which part an answer was not taken for, such as `shapes[3].group[0]` and `lamps`.
    pub shape: Option<(String, String)>,
    /// From 1. An answer that is not taken can come from any of these, and nothing says more than that. Empty when nobody
    /// knows.
    pub lines: Vec<u32>,
}

/// More lines than these help nobody.
const MOST_LINES: usize = 3;

impl Mistake {
    /// One without a place.
    pub fn new(miss: Miss) -> Self {
        Self {
            miss,
            shape: None,
            lines: Vec::new(),
        }
    }
}

/// Why an answer is not taken.
#[derive(Debug)]
pub struct Wrong {
    pub text: String,
    /// The part, and the way through its shapes.
    part: String,
    shape: String,
    /// The word at which it is, and the texts and the numbers that were there.
    near: Option<(String, Vec<String>)>,
}

impl From<String> for Wrong {
    fn from(text: String) -> Self {
        Self {
            text,
            part: String::new(),
            shape: String::new(),
            near: None,
        }
    }
}

impl From<&str> for Wrong {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl Wrong {
    pub fn near(mut self, word: &str, value: &Value) -> Self {
        let mut values = Vec::new();
        add_values(value, &mut values);
        self.near = Some((word.to_owned(), values));
        self
    }

    /// From the innermost to the outermost list.
    pub fn in_shape(mut self, number: usize) -> Self {
        self.shape = if self.shape.is_empty() {
            format!("[{number}]")
        } else {
            format!("[{number}].group{}", self.shape)
        };
        self
    }

    pub fn in_part(mut self, name: &str) -> Self {
        name.clone_into(&mut self.part);
        self
    }

    pub fn into_mistake(self, script: &str) -> Mistake {
        let near = self.near.as_ref();
        let lines = near.map(|(word, values)| lines_with(script, word, values));
        let shape = format!("shapes{}", self.shape);
        Mistake {
            miss: Miss::Wrong(shown(&self.text)),
            shape: (!self.shape.is_empty()).then(|| (shape, shown(&self.part))),
            lines: lines.unwrap_or_default(),
        }
    }
}

fn add_values(value: &Value, values: &mut Vec<String>) {
    match value {
        Value::String(text) => values.push(text.clone()),
        // A whole number comes with a point from the engine, and stands without one in the script.
        Value::Number(number) => values.extend(number.as_f64().map(|number| number.to_string())),
        Value::Array(list) => list.iter().for_each(|value| add_values(value, values)),
        Value::Object(object) => object.values().for_each(|value| add_values(value, values)),
        Value::Null | Value::Bool(_) => {}
    }
}

/// The lines with this word that have the most of these values.
fn lines_with(script: &str, word: &str, values: &[String]) -> Vec<u32> {
    let count = |line: &str| {
        let words = line.split(|letter: char| !letter.is_alphanumeric() && letter != '_');
        let has_word = words.clone().any(|one| one == word);
        let is_there = |value: &&String| match value.parse::<f64>() {
            Ok(_) => numbers(line).any(|number| number == **value),
            Err(_) => !value.is_empty() && line.contains(value.as_str()),
        };
        has_word.then(|| values.iter().filter(is_there).count())
    };
    let counts = (1..).zip(script.lines().map(count));
    let counts: Vec<(u32, usize)> = counts
        .filter_map(|(line, count)| Some((line, count?)))
        .collect();
    let most = counts.iter().map(|(_, count)| *count).max();
    let lines = counts.iter().filter(|(_, count)| Some(*count) == most);
    let lines: Vec<_> = lines.map(|(line, _)| *line).collect();
    if lines.len() > MOST_LINES {
        Vec::new()
    } else {
        lines
    }
}

fn numbers(line: &str) -> impl Iterator<Item = &str> {
    line.split(|letter: char| !letter.is_ascii_digit() && !matches!(letter, '.' | '-'))
}

/// The line that an error of the engine names first: `at hear (script:3:5)`, or `at script:3:5` for one in the grammar.
pub fn line_in(stack: &str) -> Option<u32> {
    let (_, place) = stack.split_once("script:")?;
    let mut numbers = place.split(|letter: char| !letter.is_ascii_digit());
    numbers.next().unwrap_or_default().parse().ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SCRIPT: &str = "const RED = '#ff00';
function hear() {
    const a = { circle: [20, 30, 5], color: RED };
    const b = { circle: [20, 30], color: '#00ff00' };
    const c = { circle: [20, 3], color: '#00ff0' };
    return { parts: [{ name: 'a', shapes: [a, b, c] }] };
}";

    fn lines(word: &str, value: &Value) -> Vec<u32> {
        let wrong = Wrong::from("no").near(word, value);
        wrong.into_mistake(SCRIPT).lines
    }

    #[test]
    fn the_line_has_the_word_and_the_most_of_its_values() {
        assert_eq!(lines("color", &json!("#00ff0")), [4, 5]);
        assert_eq!(lines("circle", &json!([20.0, 3.0])), [5]);
        assert_eq!(lines("circle", &json!([20.0, 30.0, null])), [3, 4]);
        // Nobody wrote this colour next to the word.
        assert_eq!(lines("color", &json!("#ff00")), [3, 4, 5]);
        // It is a part of other words only.
        assert_eq!(lines("col", &json!("#ff00")), [0; 0]);
        assert_eq!(lines("text", &json!(true)), [0; 0]);
        let many = "color\n".repeat(4);
        let wrong = || Wrong::from("no").near("color", &json!(""));
        assert_eq!(wrong().into_mistake(&many).lines, [0; 0]);
        assert_eq!(wrong().into_mistake(&many[6..]).lines, [1, 2, 3]);
        assert_eq!(Wrong::from("no").into_mistake(SCRIPT).lines, [0; 0]);
    }

    #[test]
    fn values_come_from_everywhere_below_the_word() {
        let script = "move: { by: [3, -4.5] }\nmove: { by: [3], again: 'always' }";
        let wrong = |value| Wrong::from("no").near("move", &value).into_mistake(script);
        let again = json!({"by": [3.0], "again": "always"});
        assert_eq!(wrong(again).lines, [2]);
        assert_eq!(wrong(json!({"by": [3.0, -4.5]})).lines, [1]);
    }

    #[test]
    fn a_shape_says_where_it_is() {
        let wrong = Wrong::from("no").in_shape(2).in_shape(0).in_part("lamps");
        let shape = wrong.into_mistake("").shape;
        let expected = ("shapes[0].group[2]".to_owned(), "lamps".to_owned());
        assert_eq!(shape, Some(expected));
        assert_eq!(Wrong::from("no").into_mistake("").shape, None);
    }

    #[test]
    fn an_error_names_its_line() {
        for (stack, line) in [
            (
                "    at draw (script:12:5)\n    at hear (script:30:1)\n",
                Some(12),
            ),
            ("    at map (native)\n    at hear (script:3:1)\n", Some(3)),
            ("    at script:7:15\n", Some(7)),
            ("    at script\n", None),
            ("script:\n", None),
            ("", None),
        ] {
            assert_eq!(line_in(stack), line, "{stack}");
        }
    }
}
