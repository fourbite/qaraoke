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
    let kinds: [(_, fn(usize) -> Kind); 2] = [(b"GSUB", change), (b"GPOS", place)];
    kinds.into_iter().all(|(tag, kind_of)| {
        let table = font.table_data(Tag::new(tag));
        table.is_none_or(|table| count(table.as_bytes(), kind_of, MOST_RULES).is_some())
    })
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

    /// What is on for each language of each script: features, and their lookups. A list that is not there has the place 0.
    fn languages(&mut self) -> Option<()> {
        let (scripts, features) = (self.word(4)?, self.word(6)?);
        if scripts == 0 || features == 0 {
            return Some(());
        }
        for script in 0..self.word(scripts)? {
            let script = scripts + self.word(scripts + 6 + 6 * script)?;
            self.language(script, script, features)?;
            for language in 0..self.word(script + 2)? {
                self.language(script, script + 8 + 6 * language, features)?;
            }
        }
        Some(())
    }

    /// `named` is where the place of the language is. A script can be without the usual one.
    fn language(&mut self, script: usize, named: usize, features: usize) -> Option<()> {
        self.spend(1)?;
        let language = match self.word(named)? {
            0 => return Some(()),
            place => script + place,
        };
        // One feature that is always on has a place of its own, and mostly there is none.
        let always = self.word(language + 2)?;
        if always != 0xFFFF {
            self.feature(features, always)?;
        }
        for feature in 0..self.word(language + 4)? {
            self.feature(features, self.word(language + 6 + 2 * feature)?)?;
        }
        Some(())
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
        for part in 0..self.word(at + 4)? {
            self.spend(1)?;
            let part = at + self.word(at + 6 + 2 * part)?;
            self.part(part, kind, depth)?;
        }
        Some(())
    }

    fn part(&mut self, at: usize, kind: Kind, depth: usize) -> Option<()> {
        match (kind, self.word(at)?) {
            (Kind::Elsewhere, _) => {
                let place = (self.word(at + 4)? << 16) + self.word(at + 6)?;
                let kind = match (self.kind_of)(self.word(at + 2)?) {
                    Kind::Elsewhere => return None,
                    kind => kind,
                };
                self.part(at + place, kind, depth)
            }
            // The third format of both is a single rule. It names its first letter as well.
            (Kind::After, 3) => self.after(at + 2, 0, depth),
            (Kind::Around, 3) => self.around(at + 2, 0, depth),
            (Kind::Ligatures | Kind::After | Kind::Around, 1) => self.sets(at, 4, kind, depth),
            (Kind::After, 2) => self.sets(at, 6, kind, depth),
            (Kind::Around, 2) => self.sets(at, 10, kind, depth),
            _ => Some(()),
        }
    }

    /// The rules for each first letter, or for each kind of one.
    fn sets(&mut self, part: usize, list: usize, kind: Kind, depth: usize) -> Option<()> {
        for set in 0..self.word(part + list)? {
            self.spend(1)?;
            let set = match self.word(part + list + 2 + 2 * set)? {
                0 => continue,
                place => part + place,
            };
            for rule in 0..self.word(set)? {
                self.spend(1)?;
                let rule = set + self.word(set + 2 + 2 * rule)?;
                match kind {
                    Kind::After => self.after(rule, 1, depth)?,
                    Kind::Around => self.around(rule, 1, depth)?,
                    _ => {}
                }
            }
        }
        Some(())
    }

    /// A rule: how many letters, how many lookups, the letters without the first `known` ones, and the lookups.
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
        for name in 0..count {
            self.lookup(self.word(list + 2 + 4 * name)?, depth + 1)?;
        }
        Some(())
    }
}
