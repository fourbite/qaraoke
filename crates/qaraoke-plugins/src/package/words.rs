//! The fields of `plugin.json` and of the file of a look. What reads them takes their limits from here, and the page for an
//! AI helper in `plugins/start-here` has them too.

use serde_json::Value;

use crate::script::words::{Unknown, nearest};

#[derive(Debug)]
pub struct Field {
    pub name: &'static str,
    /// For a text, how many characters it can have.
    pub most: Option<usize>,
    pub is_needed: bool,
    pub says: &'static str,
}

// untested: the compiler runs it, and the tests read the list that it makes
const fn text(name: &'static str, most: usize, says: &'static str) -> Field {
    Field {
        name,
        most: Some(most),
        is_needed: true,
        says,
    }
}

// untested: the compiler runs it, and the tests read the list that it makes
const fn other(name: &'static str, is_needed: bool, says: &'static str) -> Field {
    Field {
        name,
        most: None,
        is_needed,
        says,
    }
}

pub const MANIFEST: &[Field] = &[
    other("api", true, "Always 1."),
    text(
        "id",
        40,
        "Its name for computers: 3 to 40 small letters, digits and hyphens.",
    ),
    text(
        "name",
        40,
        "What it is called. One text, or one for each language: {\"th\": \"…\", \"en\": \"…\"}.",
    ),
    text("about", 200, "What it does, in the same way."),
    text("version", 20, "Which one it is, such as \"1\"."),
    text("by", 40, "Who makes it."),
    text(
        "license",
        40,
        "What others may do with it, such as \"CC0-1.0\".",
    ),
    Field {
        is_needed: false,
        ..text("page", 200, "Where to read more.")
    },
    other(
        "look",
        false,
        "The name of the file with the look, such as \"look.json\".",
    ),
    other(
        "script",
        false,
        "The name of the file with the script, such as \"script.js\". One of the two has to be there.",
    ),
    other(
        "place",
        false,
        "Where the script draws: \"stage\", \"background\" or \"top\". Without it, \"top\".",
    ),
    other(
        "settings",
        false,
        "Up to 8 questions for the person who uses it.",
    ),
    other(
        "uses",
        false,
        "What it needs a yes for. So far there are {\"microphone\": true} and {\"phones\": true}.",
    ),
];

pub const LOOK: &[Field] = &[
    other(
        "colors",
        false,
        "A color for each of background, surface, text, muted, accent and danger, and a list of four for fireworks.",
    ),
    other(
        "typeface",
        false,
        "The name of a .ttf or .otf file with Latin letters. Thai needs the table GPOS in it.",
    ),
    other("background", false, "The name of a JPEG, PNG or WebP file."),
    other(
        "sounds",
        false,
        "The names of .wav files of up to 10 seconds for start, end and countdown.",
    ),
    other(
        "words",
        false,
        "Another sentence of up to 60 characters for next_song, idle, summary and new_year.",
    ),
];

pub fn most_in(field: &str) -> usize {
    let field = MANIFEST.iter().find(|one| one.name == field);
    field.and_then(|field| field.most).unwrap_or_default()
}

/// The fields of an object that are not in a list.
pub fn unknown(object: &Value, fields: &[Field]) -> Vec<Unknown> {
    let names = || fields.iter().map(|field| field.name);
    let all = object
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, _)| name);
    let unknown = all.filter(|name| names().all(|known| known != **name));
    let unknown = unknown.map(|name| Unknown {
        word: name.clone(),
        near: nearest(name, names()),
    });
    unknown.collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_field_that_nobody_reads_is_found() {
        let object = json!({"api": 1, "licence": "CC0-1.0", "author": "me", "name": "a"});
        let found = unknown(&object, MANIFEST);
        // With all crates in one build, an object keeps the order of its text.
        let mut found: Vec<_> = found.iter().map(|one| (&*one.word, one.near)).collect();
        found.sort_unstable();
        assert_eq!(found, [("author", None), ("licence", Some("license"))]);
        assert_eq!(unknown(&json!(1), LOOK), []);
        assert_eq!(
            (most_in("about"), most_in("look"), most_in("x")),
            (200, 0, 0)
        );
    }
}
