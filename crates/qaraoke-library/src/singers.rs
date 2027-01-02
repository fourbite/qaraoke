//! The names of the people who sing here.

use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashMap},
    ops::RangeInclusive,
};

use unicode_segmentation::UnicodeSegmentation as _;

use crate::index::fold;

/// How long a name is offered after it was used last, in seconds. About three months.
const OFFERED: i64 = 92 * 24 * 60 * 60;

/// The most letters in a name, and each mark on one counts too.
const LONGEST: usize = 100;

/// The signs that take no place, turn around the text behind them, or are letters that look like nothing. The one for the
/// colour of a picture is in [`COLOUR`]. `wish.rs` has the same list for names from phones, and its crate shares nothing
/// with this one.
const HIDDEN: [RangeInclusive<char>; 17] = [
    '\u{ad}'..='\u{ad}',
    '\u{34f}'..='\u{34f}',
    '\u{61c}'..='\u{61c}',
    '\u{115f}'..='\u{1160}',
    '\u{17b4}'..='\u{17b5}',
    '\u{180b}'..='\u{180f}',
    '\u{200b}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{2060}'..='\u{206f}',
    '\u{2800}'..='\u{2800}',
    '\u{3164}'..='\u{3164}',
    '\u{feff}'..='\u{feff}',
    '\u{ffa0}'..='\u{ffa0}',
    '\u{fff0}'..='\u{fffc}',
    '\u{1bca0}'..='\u{1bca3}',
    '\u{1d173}'..='\u{1d17a}',
    '\u{e0000}'..='\u{e0fff}',
];

/// The signs that only say how the picture in front of them looks. `wish.rs` has the same ones.
const COLOUR: RangeInclusive<char> = '\u{fe00}'..='\u{fe0f}';

/// Each name with the time when it was used last, in seconds since 1970.
#[derive(Default)]
pub(crate) struct Singers(HashMap<String, i64>);

impl Singers {
    pub fn new(names: HashMap<String, i64>) -> Self {
        Self(names)
    }

    /// The names with this text in them, the one that was used last first. A name that nobody used for
    /// months is there only when the text is all of it.
    pub fn find(&self, text: &str, now: i64) -> Vec<&str> {
        let text = known_as(text);
        let is_found = |name: &str, used_at: i64| {
            let name = known_as(name);
            name == text || (now - used_at <= OFFERED && name.contains(&text))
        };
        let found = self.0.iter().filter(|(name, at)| is_found(name, **at));
        let mut found: Vec<_> = found.map(|(name, at)| (Reverse(*at), &**name)).collect();
        found.sort_unstable();
        found.into_iter().map(|(_, name)| name).collect()
    }

    /// The name in this text as it is written here already or by one of `others`, or [`tidy`].
    /// `None` when the text has no name in it.
    pub fn spell<'a>(
        &'a self,
        text: &str,
        mut others: impl Iterator<Item = &'a str>,
    ) -> Option<String> {
        let wanted = known_as(text);
        if wanted.is_empty() {
            return None;
        }
        let known = self.written(&wanted);
        let known = known.or_else(|| others.find(|name| known_as(name) == wanted));
        Some(known.map_or_else(|| tidy(text), str::to_owned))
    }

    /// How the name that is [`known_as`] this is written here. An older version may have kept two ways to write one name. Then
    /// it is the same one each time.
    pub fn written(&self, known: &str) -> Option<&str> {
        let names = self.0.keys().map(String::as_str);
        names.filter(|name| known_as(name) == known).min()
    }

    pub fn use_name(&mut self, name: &str, at: i64) {
        self.0.insert(name.to_owned(), at);
    }

    pub fn forget(&mut self, name: &str) {
        self.0.remove(name);
    }
}

/// What people see of a name, in one line of a sensible length. Every name that is typed or comes in goes through this, so
/// that it is the same on every computer. Doing it again changes nothing.
pub(crate) fn tidy(name: &str) -> String {
    let seen: String = name.chars().filter(|c| !is_hidden(*c)).collect();
    // Without a picture in front, the sign for its colour looks like nothing too.
    let words = seen
        .split_whitespace()
        .map(|word| word.trim_start_matches(|c| COLOUR.contains(&c)))
        .filter(|word| !word.is_empty());
    let line = words.collect::<Vec<_>>().join(" ");
    line[..cut(&line)].trim_end().to_owned()
}

/// Where a name of a sensible length ends. A letter keeps all of its marks or goes, unless it alone is too long.
fn cut(line: &str) -> usize {
    let end = line.char_indices().nth(LONGEST);
    let end = end.map_or(line.len(), |(at, _)| at);
    let letters = line.grapheme_indices(true);
    let ends = letters.map(|(at, letter)| at + letter.len());
    ends.take_while(|at| *at <= end).last().unwrap_or(end)
}

/// The same for every way to write a name, and empty when nobody sees anything in it.
pub(crate) fn known_as(name: &str) -> String {
    fold(&tidy(name))
}

/// Whether nobody can see this sign. A space of any kind is not one of these.
fn is_hidden(c: char) -> bool {
    let is_listed = HIDDEN.iter().any(|signs| signs.contains(&c));
    !c.is_whitespace() && (c.is_control() || is_listed)
}

/// How names are written, for many of them at once. [`Singers::spell`] goes through all names for each one.
pub(crate) struct Spellings(HashMap<String, String>);

impl Spellings {
    pub fn new<'a>(names: impl Iterator<Item = &'a String>) -> Self {
        // Of two ways to write one name the first one counts, as in [`Singers::spell`].
        let names: BTreeSet<_> = names.collect();
        let names = names.into_iter().rev();
        Self(names.map(|name| (known_as(name), name.clone())).collect())
    }

    /// The name in this text as it was written first. `None` when the text has no name in it.
    pub fn spell(&mut self, text: &str) -> Option<String> {
        let known = known_as(text);
        if known.is_empty() {
            return None;
        }
        let name = self.0.entry(known).or_insert_with(|| tidy(text));
        Some(name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_two_ways_to_write_a_name_it_is_always_the_same_one() {
        // A map has its names in another order each time.
        for _ in 0..50 {
            let ways = ["Mali", "Mali\u{202e}", "\u{2066}Mali"].map(str::to_owned);
            let singers = Singers::new(ways.clone().map(|name| (name, 0)).into());
            let spelled = singers.spell("mali", ["MALI"].into_iter());
            assert_eq!(spelled.as_deref(), Some("Mali"));
            let mut spellings = Spellings::new(singers.0.keys());
            assert_eq!(spellings.spell("mali").as_deref(), Some("Mali"));
        }
    }

    #[test]
    fn a_name_is_without_every_sign_that_nobody_can_see() {
        for hidden in "\0\u{7f}\u{ad}\u{34f}\u{61c}\u{115f}\u{1160}\u{17b4}\u{17b5}\u{180b}\u{180f}\u{200b}\u{200f}\u{202a}\u{202e}\u{2060}\u{206f}\u{2800}\u{3164}\u{feff}\u{ffa0}\u{fff0}\u{fffc}\u{1bca0}\u{1bca3}\u{1d173}\u{1d17a}\u{e0000}\u{e0fff}".chars()
        {
            assert_eq!(tidy(&format!("{hidden}A{hidden}b")), "Ab", "{hidden:?}");
            assert_eq!(known_as(&hidden.to_string()), "", "{hidden:?}");
        }
        for space in "\t\n\r\u{85}\u{a0}\u{2028}\u{2029}\u{3000}".chars() {
            assert_eq!(
                tidy(&format!("{space}A{space}{space}b")),
                "A b",
                "{space:?}"
            );
        }
        for seen in ["ก๋วยเตี๋ยว น้ำ", "\u{2764}\u{fe0f}", "P'Aek"] {
            assert_eq!(tidy(seen), seen);
        }
    }

    #[test]
    fn a_colour_sign_needs_a_picture_in_front_of_it() {
        let many = "\u{fe0f}".repeat(200);
        for (text, seen) in [
            ("\u{fe00}", ""),
            ("\u{fe0e}", ""),
            ("\u{fe0f}", ""),
            (" \u{fe0f}\u{fe0f} \u{fe00} ", ""),
            ("\u{200b}\u{fe0f}", ""),
            ("\u{fe0f}A \u{fe0f} b", "A b"),
            (&format!("{many}A"), "A"),
            ("\u{fdff}", "\u{fdff}"),
            ("\u{fe10}", "\u{fe10}"),
            ("\u{2764}\u{fe0f}", "\u{2764}\u{fe0f}"),
            ("Bo \u{2764}\u{fe0e} b", "Bo \u{2764}\u{fe0e} b"),
        ] {
            assert_eq!(tidy(text), seen, "{text:?}");
        }
    }

    #[test]
    fn a_long_name_ends_in_a_whole_letter_with_its_marks() {
        let marks = "\u{301}".repeat(200);
        for (letters, end, kept) in [
            (98, "ก้ข", "ก้"),
            (99, "ก้", ""),
            (98, "น้ำ", ""),
            (99, "bc", "b"),
            // No sensible name has this, and it is still one.
            (0, &format!("e{marks}"), &format!("e{}", &marks[..99 * 2])),
        ] {
            let letters = "a".repeat(letters);
            let short = tidy(&format!("{letters}{end}"));
            assert_eq!(short, format!("{letters}{kept}"));
            assert_eq!(tidy(&short), short);
        }
    }
}
