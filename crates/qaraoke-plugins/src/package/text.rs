//! Texts of a package, which other people see.

use serde_json::Value;

/// In characters, for a sentence that takes the place of one of the app.
pub const MOST_IN_WORDS: usize = 60;

/// A text in both languages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub thai: String,
    pub english: String,
}

impl Line {
    /// Takes one text for both, or one for each.
    pub(super) fn read(value: &Value, most: usize) -> Option<Self> {
        let text = |value: &Value| line(value.as_str()?, most);
        let (thai, english) = match value {
            Value::String(_) => (value, value),
            _ => (&value["th"], &value["en"]),
        };
        Some(Self {
            thai: text(thai)?,
            english: text(english)?,
        })
    }
}

/// The text without spaces around it, when it is one line of up to so many characters that hides nothing.
pub fn line(text: &str, most: usize) -> Option<String> {
    let text = text.trim();
    let fits = !text.is_empty() && text.chars().count() <= most && !text.contains(is_hidden);
    fits.then(|| text.to_owned())
}

/// What ends a line, turns the direction of the text or takes no place. With these, a text can look like another one.
fn is_hidden(letter: char) -> bool {
    letter.is_control()
        || matches!(letter,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}
