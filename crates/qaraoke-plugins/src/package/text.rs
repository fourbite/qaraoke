//! Texts of a package, which other people see.

use serde_json::Value;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// In characters, for a sentence that takes the place of one of the app.
pub const MOST_IN_WORDS: usize = 60;

/// Above and below one letter. Thai needs two and Burmese five, and dozens of them would cover the lines next to it.
const MOST_MARKS: usize = 5;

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
    let fits = fits && !text.contains(one_too_many());
    fits.then(|| text.to_owned())
}

/// A name out of a package that did not fit, so that the app can say it: without what [`line`] refuses, and not longer than
/// a sentence.
pub fn shown(name: &str) -> String {
    allowed(name).take(MOST_IN_WORDS).collect()
}

/// The letters of a text without those that [`line`] refuses.
pub(super) fn allowed(text: &str) -> impl Iterator<Item = char> {
    let letters = text.chars().filter(|letter| !is_hidden(*letter));
    let mut is_too_much = one_too_many();
    letters.filter(move |letter| !is_too_much(*letter))
}

/// Goes through a text, and finds each mark that has too many others below it.
fn one_too_many() -> impl FnMut(char) -> bool {
    let mut marks = 0;
    move |letter| {
        let is_mark = matches!(
            letter.general_category(),
            GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark
        );
        marks = if is_mark { marks + 1 } else { 0 };
        marks > MOST_MARKS
    }
}

/// What ends a line, turns the direction of the text or takes no place. With these, a text can look like another one.
pub fn is_hidden(letter: char) -> bool {
    letter.is_control()
        || matches!(letter,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffc}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_has_up_to_five_marks() {
        // The two Burmese words have four and five on one letter.
        for good in ["ที่นี่ ปลั๊กอิน", "လျှို့ဝှက်", "လွှို့", "e\u{301}\u{302}\u{303}e\u{301}"]
        {
            assert_eq!(line(good, 40).as_deref(), Some(good));
            assert_eq!(shown(good), good);
        }
        for mark in ["\u{e48}", "\u{301}", "\u{20dd}"] {
            let [most, more] = [5, 6].map(|count| format!("ก{}ข", mark.repeat(count)));
            assert!(line(&most, 40).is_some());
            assert_eq!(line(&more, 40), None);
            assert_eq!(shown(&more), most);
        }
    }
}
