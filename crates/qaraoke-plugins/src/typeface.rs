//! Takes the typeface of a look. A font is as little to be trusted as a song, and GPUI hands it to the system.
//!
//! So the file is read once here, with each of its outlines, and written again with only what is needed: under a name of
//! its own, so that it takes the place of no other font, with the line height of ours, and without the letters that are
//! better left to ours.

mod shapes;
mod written;

#[cfg(test)]
mod made;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    time::Duration,
};

use skrifa::{
    Font, GlyphId, Tag,
    raw::{
        FontRef, ReadError, TableProvider,
        tables::{
            gpos::{Gpos, MarkBasePos, MarkMarkPos, PositionSubtables},
            layout::CoverageTable,
        },
    },
};

use crate::patience::{End, PATIENCE};
use shapes::Shape;

/// The typeface cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

/// Each letter with its place in the font.
type Letters = BTreeMap<char, GlyphId>;

/// More than any font has. A damaged one can name the same ones again and again.
const MOST_LETTERS: usize = 200_000;
/// The parts that name places for marks, and the tables in each. Ours has fewer than ten of both.
const MOST_PLACES: usize = 50;
/// How often the features for marks may name such a part, all of them together. Ours do it fewer than ten times.
const MOST_NAMED: usize = 10_000;

const THAI: std::ops::RangeInclusive<char> = '\u{e00}'..='\u{e7f}';
const CONSONANTS: std::ops::RangeInclusive<char> = 'ก'..='ฮ';
/// Marks that stand on a consonant or below it.
const VOWELS: [char; 11] = [
    '\u{e31}', '\u{e34}', '\u{e35}', '\u{e36}', '\u{e37}', '\u{e38}', '\u{e39}', '\u{e3a}',
    '\u{e47}', '\u{e4d}', '\u{e4e}',
];
/// The ones that can have one of the next above them.
const UPPER_VOWELS: [char; 6] = [
    '\u{e31}', '\u{e34}', '\u{e35}', '\u{e36}', '\u{e37}', '\u{e4d}',
];
const TONES: [char; 5] = ['\u{e48}', '\u{e49}', '\u{e4a}', '\u{e4b}', '\u{e4c}'];
/// The other letters of Thai, without signs that are hardly used.
const BESIDE: [char; 10] = ['ะ', 'า', 'ำ', 'เ', 'แ', 'โ', 'ใ', 'ไ', 'ๅ', 'ๆ'];

/// A font that is safe to hand to the system.
pub struct Typeface {
    family: String,
    file: Vec<u8>,
    letters: Letters,
}

impl Typeface {
    /// `name` has to be another one for each file. It has letters, digits and hyphens, at most 40. `beside` is the font that
    /// has the letters which this one leaves out. Both get the same line height.
    pub fn read(file: &[u8], name: &str, beside: &[u8]) -> Result<Self, Unreadable> {
        Self::read_within(file, name, beside, PATIENCE).ok_or(Unreadable)
    }

    fn read_within(file: &[u8], name: &str, beside: &[u8], patience: Duration) -> Option<Self> {
        let end = End::after(patience);
        let family = format!("Qaraoke-{name}");
        // What is checked is what the system gets. Another program may read other tables of the file that came.
        let mut reduced = reduced(file, &family, beside)?;
        let found = shapes::read(&reduced, end)?;
        if !found.iter().all(Shape::fits) {
            shapes::empty(&mut reduced, &found)?;
            // Glyphs can be made of others, and a damaged font can have two in one place.
            if !shapes::read(&reduced, end)?.iter().all(Shape::fits) {
                return None;
            }
        }
        let tables = FontRef::new(&reduced).ok()?;
        let mut letters = letters_of(&Font::new(reduced.clone(), 0)?);
        letters.retain(|letter, glyph| {
            let shape = found.get(glyph.to_u32() as usize);
            shape.is_some_and(|shape| shape.fits() && (shape.has_lines || letter.is_whitespace()))
        });
        if !has_thai(&tables, &letters) {
            letters.retain(|letter, _| !THAI.contains(letter));
        }
        if !has_needed(&letters) {
            return None;
        }
        // Only the list of the letters is another one now.
        let file = written::write(&tables, &family, &letters, beside)?;
        Some(Self {
            family,
            file,
            letters,
        })
    }

    pub fn family(&self) -> &str {
        &self.family
    }

    pub fn file(&self) -> &[u8] {
        &self.file
    }

    /// Whether this letter is from here, and not from ours.
    pub fn has(&self, letter: char) -> bool {
        self.letters.contains_key(&letter)
    }

    /// The text in pieces, each with whether its letters are from here.
    pub fn pieces<'t>(&self, text: &'t str) -> Vec<(bool, &'t str)> {
        let mut pieces = Vec::new();
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            let is_here = self.has(first);
            let end = rest.find(|letter| self.has(letter) != is_here);
            let (piece, after) = rest.split_at(end.unwrap_or(rest.len()));
            pieces.push((is_here, piece));
            rest = after;
        }
        pieces
    }
}

impl fmt::Debug for Typeface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.family)
    }
}

/// Two with the same name are from the same file.
impl PartialEq for Typeface {
    fn eq(&self, other: &Self) -> bool {
        self.family == other.family
    }
}

/// The file with only what is needed, and all of its letters.
fn reduced(file: &[u8], family: &str, beside: &[u8]) -> Option<Vec<u8>> {
    let given = FontRef::new(file).ok()?;
    let all = letters_of(&Font::new(file.to_vec(), 0)?);
    written::write(&given, family, &all, beside)
}

/// GPUI takes a font of the system without a word when there is no `m`, and measures with the space. A look without digits
/// could not count to midnight.
fn has_needed(letters: &Letters) -> bool {
    let needed = (' '..='~').filter(|it| it.is_ascii_alphanumeric() || *it == ' ');
    needed
        .into_iter()
        .all(|letter| letters.contains_key(&letter))
}

/// Every letter that the font says it has.
fn letters_of(font: &Font) -> Letters {
    let letters = font.charmap();
    let letters = letters.unicodes().take(MOST_LETTERS);
    letters
        .filter_map(|(letter, glyph)| Some((char::from_u32(letter)?, glyph)))
        .collect()
}

/// Whether Thai can be written with it: all letters are there, and every mark has a place on what it stands on. Without
/// that, marks lie on each other or beside their letter.
fn has_thai(font: &FontRef, letters: &Letters) -> bool {
    let all = CONSONANTS.chain(VOWELS).chain(TONES).chain(BESIDE);
    if !all.clone().all(|letter| letters.contains_key(&letter)) {
        return false;
    }
    let Ok(places) = MarkPlaces::read(font) else {
        return false;
    };
    let is_placed = |on: &[_], mark, base| {
        let (mark, base) = (letters[&mark], letters[&base]);
        let covers = |(marks, bases): &(CoverageTable, CoverageTable)| {
            marks.get(mark).is_some() && bases.get(base).is_some()
        };
        on.iter().any(covers)
    };
    let on_letters = VOWELS.into_iter().chain(TONES).all(|mark| {
        CONSONANTS
            .into_iter()
            .all(|base| is_placed(&places.on_letters, mark, base))
    });
    on_letters
        && TONES.into_iter().all(|mark| {
            UPPER_VOWELS
                .into_iter()
                .all(|below| is_placed(&places.on_marks, mark, below))
        })
}

/// For each table with places of marks: the marks, and what they can stand on.
#[derive(Default)]
struct MarkPlaces<'a> {
    on_letters: Vec<(CoverageTable<'a>, CoverageTable<'a>)>,
    on_marks: Vec<(CoverageTable<'a>, CoverageTable<'a>)>,
}

impl<'a> MarkPlaces<'a> {
    fn read(font: &FontRef<'a>) -> Result<Self, ReadError> {
        let gpos = font.gpos()?;
        let lookups = gpos.lookup_list()?;
        let mut places = Self::default();
        for lookup in lookups_for_marks(&gpos)?.into_iter().take(MOST_PLACES) {
            places.add(lookups.lookups().get(lookup.into())?.subtables()?)?;
        }
        Ok(places)
    }

    fn add(&mut self, tables: PositionSubtables<'a>) -> Result<(), ReadError> {
        match tables {
            PositionSubtables::MarkToBase(tables) => self.add_on_letters(tables.iter()),
            PositionSubtables::MarkToMark(tables) => self.add_on_marks(tables.iter()),
            _ => Ok(()), // untested: no font that we have names another kind for marks
        }
    }

    // The second format of both tables is for fonts with far more letters.

    fn add_on_letters(
        &mut self,
        tables: impl Iterator<Item = Result<MarkBasePos<'a>, ReadError>>,
    ) -> Result<(), ReadError> {
        for table in tables.take(MOST_PLACES) {
            let MarkBasePos::Format1(table) = table? else {
                continue; // untested: no font that we have is of that kind
            };
            let both = (table.mark_coverage()?, table.base_coverage()?);
            self.on_letters.push(both);
        }
        Ok(())
    }

    fn add_on_marks(
        &mut self,
        tables: impl Iterator<Item = Result<MarkMarkPos<'a>, ReadError>>,
    ) -> Result<(), ReadError> {
        for table in tables.take(MOST_PLACES) {
            let MarkMarkPos::Format1(table) = table? else {
                continue; // untested: no font that we have is of that kind
            };
            let both = (table.mark1_coverage()?, table.mark2_coverage()?);
            self.on_marks.push(both);
        }
        Ok(())
    }
}

/// The parts of the table with places that are for marks, each once, however many features name it.
fn lookups_for_marks(gpos: &Gpos) -> Result<BTreeSet<u16>, ReadError> {
    let features = gpos.feature_list()?;
    let records = features.feature_records().iter();
    // Only these two are always on.
    let wanted = [Tag::new(b"mark"), Tag::new(b"mkmk")];
    let mut lookups = BTreeSet::new();
    let mut left = MOST_NAMED;
    for record in records.filter(|record| wanted.contains(&record.feature_tag())) {
        let feature = record.feature(features.offset_data())?;
        let named = feature.lookup_list_indices().iter().take(left);
        left -= named.len();
        lookups.extend(named.map(|lookup| lookup.get()));
    }
    Ok(lookups)
}
