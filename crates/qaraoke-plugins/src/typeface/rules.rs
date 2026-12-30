//! How much there is to try for a text with the rules of a font, `GSUB` for how letters change and `GPOS` for how they move.
//!
//! Everything in these tables is named by its place, and one place can be named again and again. So a font of a few KB can
//! have billions of rules, and the system goes through them before it draws a word. They are counted here in the way it
//! goes: what has two names counts twice, with all that it names itself.

#[cfg(test)]
mod tests;

use skrifa::{Tag, raw::FontRef};

/// The most that a font may have in one of the two tables.
const MOST_RULES: usize = 500_000;
/// How many rules may lead to each other in a row. One that leads to itself would never end.
const DEEPEST: usize = 10;

/// Whether a text is shown soon with this font. A table with a place outside of it is not taken either.
pub fn are_few(font: &FontRef) -> bool {
    let has_few = |tag, kind_of| {
        let table = font.table_data(Tag::new(tag));
        table.is_none_or(|table| count(table.as_bytes(), kind_of, MOST_RULES).is_some())
    };
    has_few(b"GSUB", change) && has_few(b"GPOS", place)
}

/// What is tried one after the other in a part of a table.
#[derive(Clone, Copy)]
enum Kind {
    /// Nothing, there is one answer for each letter.
    Simple,
    /// The letters that become one.
    Ligatures,
    /// The letters after this one, and what to do with them.
    After,
    /// The same with the letters before it.
    Around,
    /// Says the kind itself, and where the part is.
    Elsewhere,
}

impl Kind {
    /// Where the list of the sets of rules is, in a part of this format.
    fn sets(self, format: usize) -> Option<usize> {
        match (self, format) {
            (Self::Ligatures | Self::After | Self::Around, 1) => Some(4),
            (Self::After, 2) => Some(6),
            (Self::Around, 2) => Some(10),
            _ => None,
        }
    }
}

fn change(kind: usize) -> Kind {
    match kind {
        4 => Kind::Ligatures,
        5 => Kind::After,
        6 => Kind::Around,
        7 => Kind::Elsewhere,
        _ => Kind::Simple,
    }
}

fn place(kind: usize) -> Kind {
    match kind {
        7 => Kind::After,
        8 => Kind::Around,
        9 => Kind::Elsewhere,
        _ => Kind::Simple,
    }
}

/// How many names there are. `None` when there are more than `most`, or when the table is broken.
fn count(table: &[u8], kind_of: fn(usize) -> Kind, most: usize) -> Option<usize> {
    let mut names = Names {
        table,
        kind_of,
        lookups: word(table, 8)?,
        left: most,
    };
    names.languages()?;
    names.all_lookups()?;
    Some(most - names.left)
}

fn word(table: &[u8], at: usize) -> Option<usize> {
    let word = table.get(at..at + 2)?;
    Some(u16::from_be_bytes(word.try_into().ok()?).into())
}

/// Goes through a table, name by name.
struct Names<'a> {
    table: &'a [u8],
    kind_of: fn(usize) -> Kind,
    /// Where the list of all lookups is.
    lookups: usize,
    /// How many more names there may be.
    left: usize,
}

impl Names<'_> {
    fn word(&self, at: usize) -> Option<usize> {
        word(self.table, at)
    }

    fn spend(&mut self, names: usize) -> Option<()> {
        self.left = self.left.checked_sub(names)?;
        Some(())
    }

    /// A list of places: how many there are, and then each of them, every `step` bytes at the end of an entry. They count from
    /// `start`. One that is not there is 0.
    fn places(&mut self, start: usize, list: usize, step: usize) -> Option<Vec<usize>> {
        let count = self.word(start + list)?;
        self.spend(count)?;
        let place = |entry| self.word(start + list + step * (entry + 1));
        let places = (0..count).map(place).collect::<Option<Vec<_>>>()?;
        let places = places.into_iter().filter(|place| *place != 0);
        Some(places.map(|place| start + place).collect())
    }

    /// What is on for each language of each script: features, and their lookups.
    fn languages(&mut self) -> Option<()> {
        let (scripts, features) = (self.word(4)?, self.word(6)?);
        if scripts == 0 || features == 0 {
            return Some(());
        }
        let scripts = self.places(scripts, 0, 6)?;
        scripts
            .into_iter()
            .try_for_each(|script| self.script(script, features))
    }

    fn script(&mut self, script: usize, features: usize) -> Option<()> {
        // The usual language has its place in front of the others.
        let usual = self.word(script)?;
        if usual != 0 {
            self.language(script + usual, features)?;
        }
        let others = self.places(script, 2, 6)?;
        others
            .into_iter()
            .try_for_each(|language| self.language(language, features))
    }

    fn language(&mut self, language: usize, features: usize) -> Option<()> {
        // One feature that is always on has a place of its own, and mostly there is none.
        let always = self.word(language + 2)?;
        if always != 0xFFFF {
            self.feature(features, always)?;
        }
        (0..self.word(language + 4)?).try_for_each(|name| {
            let feature = self.word(language + 6 + 2 * name)?;
            self.feature(features, feature)
        })
    }

    fn feature(&mut self, features: usize, feature: usize) -> Option<()> {
        let feature = features + self.word(features + 6 + 6 * feature)?;
        self.spend(1 + self.word(feature + 2)?)
    }

    /// Goes through the lookups as if every one of them were on.
    fn all_lookups(&mut self) -> Option<()> {
        if self.lookups == 0 {
            return Some(());
        }
        (0..self.word(self.lookups)?).try_for_each(|lookup| self.lookup(lookup, 0))
    }

    fn lookup(&mut self, lookup: usize, depth: usize) -> Option<()> {
        self.spend(1)?;
        if depth > DEEPEST {
            return None;
        }
        let at = self.lookups + self.word(self.lookups + 2 + 2 * lookup)?;
        let kind = (self.kind_of)(self.word(at)?);
        let parts = self.places(at, 4, 2)?;
        parts
            .into_iter()
            .try_for_each(|part| self.part(part, kind, depth))
    }

    fn part(&mut self, at: usize, kind: Kind, depth: usize) -> Option<()> {
        if matches!(kind, Kind::Elsewhere) {
            return self.elsewhere(at, depth);
        }
        let format = self.word(at)?;
        // The third format is a single rule. It names its first letter as well.
        if format == 3 {
            return self.rule(at + 2, kind, 0, depth);
        }
        kind.sets(format)
            .map_or(Some(()), |list| self.sets(at, list, kind, depth))
    }

    fn elsewhere(&mut self, at: usize, depth: usize) -> Option<()> {
        let place = (self.word(at + 4)? << 16) + self.word(at + 6)?;
        let kind = (self.kind_of)(self.word(at + 2)?);
        if matches!(kind, Kind::Elsewhere) {
            return None;
        }
        self.part(at + place, kind, depth)
    }

    /// The rules for each first letter, or for each kind of one.
    fn sets(&mut self, part: usize, list: usize, kind: Kind, depth: usize) -> Option<()> {
        for set in self.places(part, list, 2)? {
            for rule in self.places(set, 0, 2)? {
                self.rule(rule, kind, 1, depth)?;
            }
        }
        Some(())
    }

    /// The lookups that a rule names. It leaves out the first `known` ones of its letters.
    fn rule(&mut self, at: usize, kind: Kind, known: usize, depth: usize) -> Option<()> {
        match kind {
            Kind::After => self.after(at, known, depth),
            Kind::Around => self.around(at, known, depth),
            _ => Some(()),
        }
    }

    /// How many letters, how many lookups, the letters, and the lookups.
    fn after(&mut self, at: usize, known: usize, depth: usize) -> Option<()> {
        let letters = self.word(at)?.saturating_sub(known);
        self.named(self.word(at + 2)?, at + 4 + 2 * letters, depth)
    }

    /// The letters before, the ones from here on, the ones behind them, and the lookups. Each list has its length in front.
    fn around(&mut self, at: usize, known: usize, depth: usize) -> Option<()> {
        let mut end = at;
        for known in [0, known, 0] {
            end += 2 + 2 * self.word(end)?.saturating_sub(known);
        }
        self.named(self.word(end)?, end + 2, depth)
    }

    /// The lookups of a rule, each with the letter it is for in front.
    fn named(&mut self, count: usize, list: usize, depth: usize) -> Option<()> {
        (0..count).try_for_each(|name| self.lookup(self.word(list + 2 + 4 * name)?, depth + 1))
    }
}
