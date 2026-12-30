//! Which glyphs of a font have a size that fits, and how the others get empty.
//!
//! The system makes a picture for each glyph that it draws, as large as the glyph. Letters can turn into others when they
//! stand together, so a glyph that no letter has counts as much as one that a letter has.

#[cfg(test)]
mod tests;

use skrifa::{
    DrawMemory, Font, GlyphId, PathSink, ScalerFont, Tag,
    raw::{
        FontRead, FontRef, TableProvider,
        ps::{
            FontMatrix,
            cff::{
                CffFontRef,
                dict::{self, Entry, Operator, Token},
                index::Index,
                v1::Cff,
            },
        },
        tables::{glyf::Glyph, loca::LocaGlyph},
    },
};

use crate::patience::End;

/// How far a letter may reach, for one unit of text size: to the left, below, to the right and above. A larger one would
/// lie on the lines next to it.
const REACH: [f32; 4] = [-1., -0.75, 3., 1.5];
const WIDEST: f32 = 2.;
/// The same in units of the font. Numbers have 16 bits here and more in other programs, so a point that is far out could come
/// back from the other side for us only. What is drawn never takes a step that is long enough for that. A longer one can be
/// between two outlines, where nothing is drawn: it is not seen here, and does nothing in Core Text.
const FARTHEST: f32 = 16_000.;

/// What was found out about a glyph.
pub struct Shape {
    outline_fits: bool,
    width_fits: bool,
    has_lines: bool,
}

impl Shape {
    fn fits(&self) -> bool {
        self.outline_fits && self.width_fits
    }

    /// Whether a text can have it for this letter. One that nobody sees is only right for a space.
    pub fn is_for(&self, letter: char) -> bool {
        self.fits() && (self.has_lines || letter.is_whitespace())
    }
}

/// Makes each glyph empty that does not fit, and says how all of them were before. `None` when the font is broken, or
/// breaks by that: glyphs can be made of others, and a damaged font can have two in one place.
pub fn make_fit(file: &mut [u8], end: End) -> Option<Vec<Shape>> {
    let found = read(file, end)?;
    if found.iter().all(Shape::fits) {
        return Some(found);
    }
    empty(file, &found, end)?;
    let is_sound = read(file, end)?.iter().all(Shape::fits);
    is_sound.then_some(found)
}

/// Every glyph of the font, also one that no letter has, because letters can turn into others when they stand together.
/// `None` when one is broken.
fn read(file: &[u8], end: End) -> Option<Vec<Shape>> {
    let tables = FontRef::new(file).ok()?;
    let outlines = ScalerFont::unhinted(Font::new(file.to_vec(), 0)?, None);
    let count = outlines.font().num_glyphs();
    if !has_so_many(&tables, count)
        || !is_as_large_as_it_says(&tables, outlines.font().units_per_em(), end)
    {
        return None;
    }
    let glyphs = (0..count).map(GlyphId::new);
    glyphs
        .map(|glyph| (!end.is_over()).then(|| shape(&tables, &outlines, glyph))?)
        .collect()
}

/// Outlines of the other kind have a number of their own. The system also draws the ones after the last glyph of the font,
/// which nobody looks at here.
fn has_so_many(tables: &FontRef, count: u32) -> bool {
    let curves = tables.table_data(Tag::new(b"CFF "));
    curves.is_none_or(|curves| {
        let font = CffFontRef::new_cff(curves.as_bytes(), 0, None);
        font.is_ok_and(|font| font.charstrings().count() == count)
    })
}

/// Outlines of the other kind can have a matrix, so that they are as large as they like, whatever the units of the font are.
/// When it does more than those units say, programs do not agree on how large a letter gets.
fn is_as_large_as_it_says(tables: &FontRef, em: u16, end: End) -> bool {
    let curves = tables.table_data(Tag::new(b"CFF "));
    curves.is_none_or(|curves| has_plain_matrices(curves.as_bytes(), em, end) == Some(true))
}

fn has_plain_matrices(curves: &[u8], em: u16, end: End) -> Option<bool> {
    let font = CffFontRef::new_cff(curves, 0, Some(em.into())).ok()?;
    let mut lists = lists_of(curves)?;
    let is_read = lists.all(|list| !end.is_over() && reads_matrices(list));
    let is_plain = |part| !end.is_over() && is_plain(&font, part) == Some(true);
    Some(is_read && (0..font.num_subfonts()).all(is_plain))
}

fn is_plain(font: &CffFontRef, part: u16) -> Option<bool> {
    let size = font.transform(&font.subfont(part, &[]).ok()?, None);
    // One is 64 here. Some fonts round a little.
    let scale = size.scale.map_or(64., |scale| scale.to_f64());
    // untested: no scale is just as far from 64, because it is counted in parts of 65,536
    Some(size.matrix == FontMatrix::default() && (scale - 64.).abs() < 0.64)
}

/// Where matrices can be: what the font says about itself, and about each of its parts.
fn lists_of(curves: &[u8]) -> Option<impl Iterator<Item = &[u8]>> {
    let top = Cff::read(curves.into()).ok()?.top_dicts().get(0)?;
    let parts = dict::entries(top, None).find_map(|entry| match entry {
        Ok(Entry::FdArrayOffset(start)) => Some(start),
        _ => None,
    });
    let parts = parts.map_or(Some(Index::Empty), |start| {
        Index::new(curves.get(start..)?, false).ok()
    })?;
    let parts = (0..parts.count()).map_while(move |part| parts.get(part as usize));
    Some(std::iter::once(top).chain(parts))
}

/// A matrix that cannot be read is skipped here without a word, and other programs could still use it.
fn reads_matrices(part: &[u8]) -> bool {
    let named = dict::tokens(part).filter(|it| *it == Ok(Token::Operator(Operator::FontMatrix)));
    let read = dict::entries(part, None).filter(|it| matches!(it, Ok(Entry::FontMatrix(_))));
    named.count() == read.count()
}

/// `None` when the outline is broken.
fn shape(tables: &FontRef, outlines: &ScalerFont, glyph: GlyphId) -> Option<Shape> {
    let mut ends = Ends::NONE;
    // A space has one too, with nothing in it.
    let outline = outlines.outline(glyph)?;
    outline.draw(DrawMemory::Scratch, &mut ends).ok()?;
    let has_lines = ends.has_any;
    if let Some(head) = head_of(tables, glyph) {
        // A damaged one comes out empty, whatever it says.
        if !has_lines && head.contours > 0 {
            return None;
        }
        // The system makes room for what the glyph says about itself, and not for its lines.
        ends.reach(&head.corners);
    }
    let em = f32::from(outlines.font().units_per_em());
    let width = outlines.linear_glyph_metrics().h_advance(glyph);
    Some(Shape {
        outline_fits: ends.fit(em),
        width_fits: (0. ..=WIDEST * em).contains(&width),
        has_lines,
    })
}

/// What a glyph with outlines of the first kind says about itself.
struct Head {
    contours: i16,
    /// The lower left and the upper right one of a box around it.
    corners: [(f32, f32); 2],
}

/// `None` for one without anything, and for the other kind of outlines.
fn head_of(font: &FontRef, glyph: GlyphId) -> Option<Head> {
    let glyph = glyph_of(font, glyph)?;
    let corner = |x: i16, y: i16| (x.into(), y.into());
    Some(Head {
        contours: glyph.number_of_contours(),
        corners: [
            corner(glyph.x_min(), glyph.y_min()),
            corner(glyph.x_max(), glyph.y_max()),
        ],
    })
}

fn glyph_of<'a>(font: &FontRef<'a>, glyph: GlyphId) -> Option<Glyph<'a>> {
    match font.loca(None).ok()?.get(glyph, &font.glyf().ok()?)? {
        LocaGlyph::Glyph(glyph) => Some(glyph),
        LocaGlyph::Empty => None,
    }
}

/// Takes the lines and the width away from each glyph where they do not fit. No letter has such a glyph, but `GSUB` can
/// still put it in the place of one.
fn empty(file: &mut [u8], shapes: &[Shape], end: End) -> Option<()> {
    let font = FontRef::new(file).ok()?;
    // Opened once, because that takes long when it says much about itself.
    let curves = font.table_data(Tag::new(b"CFF "));
    let curves = curves.and_then(|curves| CffFontRef::new_cff(curves.as_bytes(), 0, None).ok());
    let glyphs = (0..).map(GlyphId::new).zip(shapes);
    let lines = glyphs.clone().filter(|(_, shape)| !shape.outline_fits);
    let lines = lines.map(|(glyph, _)| lines_of(&font, curves.as_ref(), glyph));
    let widths = glyphs.filter(|(_, shape)| !shape.width_fits);
    let widths = widths.map(|(glyph, _)| Some((width_of(&font, glyph)?, &[0; 2][..])));
    let place = |change: Option<(&[u8], &'static [u8])>| {
        let (bytes, new) = change.filter(|_| !end.is_over())?;
        Some((file.element_offset(bytes.first()?)?, new))
    };
    let changes: Vec<_> = lines.chain(widths).map(place).collect::<Option<_>>()?;
    for (at, new) in changes {
        file.get_mut(at..at + new.len())?.copy_from_slice(new);
    }
    Some(())
}

/// The start of an outline, and what makes it one without lines: no contours in a box of no size, or an end at once.
fn lines_of<'a>(
    font: &FontRef<'a>,
    curves: Option<&CffFontRef<'a>>,
    glyph: GlyphId,
) -> Option<(&'a [u8], &'static [u8])> {
    if let Some(glyph) = glyph_of(font, glyph) {
        return Some((glyph.offset_data().as_bytes(), &[0; 10]));
    }
    let outlines = curves?.charstrings();
    Some((outlines.get(glyph.to_u32() as usize)?, &[14]))
}

/// The bytes with the width. The last ones are for all glyphs after them too.
fn width_of<'a>(font: &FontRef<'a>, glyph: GlyphId) -> Option<&'a [u8]> {
    let last = font.hhea().ok()?.number_of_h_metrics().checked_sub(1)?;
    let widths = font.table_data(Tag::new(b"hmtx"))?.as_bytes();
    widths.get(4 * glyph.to_u32().min(last.into()) as usize..)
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
        let is_near = self.ends.iter().all(|end| end.abs() <= FARTHEST);
        is_near && left >= most_left && down >= most_down && right <= most_right && up <= most_up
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
