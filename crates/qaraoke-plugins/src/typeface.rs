//! Takes the typeface of a look. A font is as little to be trusted as a song, and GPUI hands it to the system.
//!
//! So the file is read once here, with each of its outlines, and written again with only what is needed: under a name of
//! its own, so that it takes the place of no other font, with the line height of ours, and without the letters that are
//! better left to ours.

mod written;

#[cfg(test)]
mod made;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    time::{Duration, Instant},
};

use skrifa::{
    DrawMemory, Font, GlyphId, PathSink, ScalerFont, Tag,
    raw::{
        FontRef, ReadError, TableProvider,
        tables::{
            glyf::Glyph,
            gpos::{Gpos, MarkBasePos, MarkMarkPos, PositionSubtables},
            layout::CoverageTable,
            loca::LocaGlyph,
        },
    },
};

/// The typeface cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

/// Each letter with its place in the font.
type Letters = BTreeMap<char, GlyphId>;

/// The font of the app takes a tenth of a second in a debug build. One that is made to be slow has to end too.
const PATIENCE: Duration = Duration::from_secs(10);

/// How far a letter may reach, for one unit of text size: to the left, below, to the right and above. A larger one would
/// lie on the lines next to it.
const REACH: [f32; 4] = [-1., -0.75, 3., 1.5];
const WIDEST: f32 = 2.;

/// More than any font has. A damaged one can name the same ones again and again.
const MOST_LETTERS: usize = 200_000;
/// The parts that name places for marks, and the tables in each. Ours has fewer than ten of both.
const MOST_PLACES: usize = 50;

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
        let start = Instant::now();
        let family = format!("Qaraoke-{name}");
        // What is checked is what the system gets. Another program may read other tables of the file that came.
        let reduced = reduced(file, &family, beside)?;
        let tables = FontRef::new(&reduced).ok()?;
        let mut letters =
            sound_letters(&tables, &Font::new(reduced.clone(), 0)?, start + patience)?;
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

/// The letters that have a size which fits between others. `None` when an outline is broken, also one that no letter has,
/// because letters can turn into others when they stand together.
fn sound_letters(tables: &FontRef, font: &Font, end: Instant) -> Option<Letters> {
    let mut fitting = Vec::new();
    for glyph in 0..font.num_glyphs() {
        // untested: no test is there at exactly this moment
        if Instant::now() > end {
            return None;
        }
        fitting.push(fits(tables, font, GlyphId::new(glyph))?);
    }
    let fits = |glyph: GlyphId| fitting.get(glyph.to_u32() as usize) == Some(&true);
    let mut letters = letters_of(font);
    letters.retain(|_, glyph| fits(*glyph));
    Some(letters)
}

/// Whether this outline has a size that fits. `None` when it is broken.
fn fits(tables: &FontRef, font: &Font, glyph: GlyphId) -> Option<bool> {
    let outlines = ScalerFont::unhinted(font.clone(), None);
    let mut ends = Ends::NONE;
    // A space has one too, with nothing in it.
    let outline = outlines.outline(glyph)?;
    outline.draw(DrawMemory::Scratch, &mut ends).ok()?;
    if !ends.has_any && says_more(tables, glyph) {
        return None;
    }
    let em = f32::from(font.units_per_em());
    let width = outlines.linear_glyph_metrics().h_advance(glyph);
    Some(ends.fit(em) && (0. ..=WIDEST * em).contains(&width))
}

/// Whether a letter has lines, whatever could be read of them. A damaged one comes out empty.
fn says_more(tables: &FontRef, glyph: GlyphId) -> bool {
    let (Ok(places), Ok(outlines)) = (tables.loca(None), tables.glyf()) else {
        return false;
    };
    match places.get(glyph, &outlines) {
        Some(LocaGlyph::Glyph(Glyph::Simple(outline))) => outline.number_of_contours() > 0,
        _ => false,
    }
}

/// How far an outline reaches.
struct Ends {
    /// Left, down, right and up.
    ends: [f32; 4],
    has_any: bool,
}

impl Ends {
    const NONE: Self = Self {
        ends: [0.; 4],
        has_any: false,
    };

    fn reach(&mut self, points: &[(f32, f32)]) {
        self.has_any = true;
        for (x, y) in points {
            let [left, down, right, up] = self.ends;
            self.ends = [left.min(*x), down.min(*y), right.max(*x), up.max(*y)];
        }
    }

    fn fit(&self, em: f32) -> bool {
        let [left, down, right, up] = self.ends.map(|end| end / em);
        let [most_left, most_down, most_right, most_up] = REACH;
        left >= most_left && down >= most_down && right <= most_right && up <= most_up
    }
}

/// The points beside a curve are further out than the curve, or as far.
impl PathSink for Ends {
    fn move_to(&mut self, x: f32, y: f32) {
        self.reach(&[(x, y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.reach(&[(x, y)]);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.reach(&[(x1, y1), (x, y)]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.reach(&[(x1, y1), (x2, y2), (x, y)]);
    }

    fn close(&mut self) {}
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
    for record in records.filter(|record| wanted.contains(&record.feature_tag())) {
        let feature = record.feature(features.offset_data())?;
        lookups.extend(
            feature
                .lookup_list_indices()
                .iter()
                .map(|lookup| lookup.get()),
        );
    }
    Ok(lookups)
}
