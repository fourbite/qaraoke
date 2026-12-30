//! The names of the people who sing here.

use std::{cmp::Reverse, collections::HashMap};

use crate::index::fold;

/// How long a name is offered after it was used last, in seconds. About three months.
const OFFERED: i64 = 92 * 24 * 60 * 60;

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
        let text = fold(text);
        let is_found = |name: &str, used_at: i64| {
            let name = fold(name);
            name == text || (now - used_at <= OFFERED && name.contains(&text))
        };
        let found = self.0.iter().filter(|(name, at)| is_found(name, **at));
        let mut found: Vec<_> = found.map(|(name, at)| (Reverse(*at), &**name)).collect();
        found.sort_unstable();
        found.into_iter().map(|(_, name)| name).collect()
    }

    /// The name in this text as it is written here already or by one of `others`, or without needless spaces.
    /// `None` when the text has no name in it.
    pub fn spell<'a>(
        &'a self,
        text: &str,
        others: impl Iterator<Item = &'a str>,
    ) -> Option<String> {
        let folded = fold(text);
        if folded.is_empty() {
            return None;
        }
        let mut known = self.0.keys().map(String::as_str).chain(others);
        let known = known.find(|name| fold(name) == folded).map(str::to_owned);
        Some(known.unwrap_or_else(|| tidy(text)))
    }

    pub fn use_name(&mut self, name: &str, at: i64) {
        self.0.insert(name.to_owned(), at);
    }

    pub fn forget(&mut self, name: &str) {
        self.0.remove(name);
    }
}

/// Without needless spaces.
fn tidy(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How names are written, for many of them at once. [`Singers::spell`] goes through all names for each one.
pub(crate) struct Spellings(HashMap<String, String>);

impl Spellings {
    pub fn new<'a>(names: impl Iterator<Item = &'a String>) -> Self {
        Self(names.map(|name| (fold(name), name.clone())).collect())
    }

    /// The name in this text as it was written first. `None` when the text has no name in it.
    pub fn spell(&mut self, text: &str) -> Option<String> {
        let folded = fold(text);
        if folded.is_empty() {
            return None;
        }
        let name = self.0.entry(folded).or_insert_with(|| tidy(text));
        Some(name.clone())
    }
}
