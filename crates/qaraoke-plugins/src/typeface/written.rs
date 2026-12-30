//! Writes a font file with the tables that are needed to show it, after the OpenType specification 1.9.1. What says its
//! name, its size of a line and which letters it has is new. The rest is as it was.

use skrifa::{Font, GlyphId, Tag, raw::FontRef};

use super::Letters;

/// The outlines, with what they need, and how letters change and move next to each other. Everything else stays behind:
/// programs for small sizes, pictures in letters, other weights.
const KEPT: [&[u8; 4]; 9] = [
    b"maxp", b"hmtx", b"glyf", b"loca", b"CFF ", b"GDEF", b"GPOS", b"GSUB", b"head",
];

type Tables = Vec<([u8; 4], Vec<u8>)>;

/// The line gets the height that it has with the font `beside` it.
pub fn write(font: &FontRef, name: &str, letters: &Letters, beside: &[u8]) -> Option<Vec<u8>> {
    let (kind, mut tables) = kept(font)?;
    let (_, head) = tables.iter_mut().find(|(tag, _)| tag == b"head")?;
    let em = make_regular(head)?;
    let line = Line::beside(beside, em)?;
    let widths = font.table_data(Tag::new(b"hhea"))?;
    let widths = widths.as_bytes().get(34..36)?;
    tables.extend([
        (*b"hhea", hhea(&line, widths)),
        (*b"OS/2", os_2(&line, em, letters)),
        (*b"cmap", cmap(letters)),
        (*b"name", names(name)),
        (*b"post", post(em)),
    ]);
    tables.sort_by_key(|(tag, _)| *tag);
    Some(sfnt(kind, &tables))
}

/// The tables that stay, and how a file with them starts.
fn kept(font: &FontRef) -> Option<(&'static [u8; 4], Tables)> {
    let table = |tag: &[u8; 4]| Some((*tag, font.table_data(Tag::new(tag))?.as_bytes().to_vec()));
    let mut tables: Tables = KEPT.into_iter().filter_map(table).collect();
    for (tag, table) in &mut tables {
        if [*b"GPOS", *b"GSUB"].contains(tag) {
            // The first version. The next one can put other features in the place of these, for weights that are not kept.
            table.get_mut(2..4)?.fill(0);
        }
    }
    // Tables that share their bytes are how a small font becomes a huge one.
    let size: usize = tables.iter().map(|(_, table)| table.len()).sum();
    if size > font.data().len() {
        return None;
    }
    let has = |all: &[&[u8; 4]]| {
        let has = |tag: &[u8; 4]| tables.iter().any(|(known, _)| known == tag);
        all.iter().all(|tag| has(tag))
    };
    // With both kinds of outlines, each system could draw another one.
    let kind = match (has(&[b"glyf", b"loca"]), has(&[b"CFF "])) {
        (true, false) => b"\0\x01\0\0",
        (false, true) => b"OTTO",
        _ => return None,
    };
    has(&[b"maxp", b"hmtx"]).then_some((kind, tables))
}

/// Says in the head that the font is neither bold nor slanted, and gives its units for one size of text. Other numbers than
/// these are not allowed, and each program would take another one in their place.
fn make_regular(head: &mut [u8]) -> Option<u16> {
    let em = u16::from_be_bytes(head.get(18..20)?.try_into().ok()?);
    // Nobody checks the checksum of the whole file.
    head.get_mut(8..12)?.fill(0);
    head.get_mut(44..46)?.fill(0);
    (16..=16_384).contains(&em).then_some(em)
}

/// How far a line reaches above and below the foot of its letters, as with the font beside it. So a text of both stays in place, and a
/// font that says something else does not push it out of sight.
struct Line {
    above: i16,
    below: i16,
}

impl Line {
    fn beside(font: &[u8], em: u16) -> Option<Self> {
        let ours = Font::new(font.to_vec(), 0)?;
        let part = f32::from(em) / f32::from(ours.units_per_em());
        let scaled = |units: f32| (units * part).round() as i16;
        let line = ours.metrics().hhea_line?;
        Some(Self {
            above: scaled(line.ascender.to_f32()),
            below: scaled(line.descender.to_f32().abs()),
        })
    }
}

fn hhea(line: &Line, widths: &[u8]) -> Vec<u8> {
    let mut table = b"\0\x01\0\0".to_vec();
    for value in [line.above, -line.below, 0, i16::MAX, 0, 0, 0, 1] {
        table.extend(value.to_be_bytes());
    }
    // Slanted by nothing, five places that are not used, and the kind of the widths.
    table.resize(34, 0);
    table.extend(widths);
    table
}

fn os_2(line: &Line, em: u16, letters: &Letters) -> Vec<u8> {
    const REGULAR_WITH_THIS_LINE: u16 = 0b1100_0000;
    let part = |part: f32| (f32::from(em) * part) as u16;
    // Letters that take more than 16 bits are only counted as the last one.
    let short =
        |letter: Option<&char>| letter.map_or(0, |it| u16::try_from(*it).unwrap_or(u16::MAX));
    let mut table = Vec::new();
    let mut add =
        |values: &[u16]| table.extend(values.iter().flat_map(|value| value.to_be_bytes()));
    // Version 4, the usual width of a letter, weight 400, not narrow, and free to use.
    add(&[4, part(0.5), 400, 5, 0]);
    // Small letters above and below, and the line through a text.
    add(&[
        part(0.6),
        part(0.6),
        0,
        part(0.1),
        part(0.6),
        part(0.6),
        0,
        part(0.4),
    ]);
    add(&[part(0.05), part(0.3), 0]);
    // The family it looks like, which letters it says that it has, and who made it: nothing is known.
    add(&[0; 5 + 8 + 2]);
    add(&[
        REGULAR_WITH_THIS_LINE,
        short(letters.keys().next()),
        short(letters.keys().last()),
    ]);
    let (above, below) = (line.above, line.below);
    add(&[above as u16, -below as u16, 0, above as u16, below as u16]);
    // Which old lists of letters it has, the heights of `x` and `H`, the letter for a missing one, and the space.
    add(&[0, 0, 0, 0, part(0.5), part(0.7), 0, 32, 8]);
    table
}

/// Without names for the letters.
fn post(em: u16) -> Vec<u8> {
    let mut table = b"\0\x03\0\0\0\0\0\0".to_vec();
    table.extend((-(em as i32) / 10).to_be_bytes().into_iter().skip(2));
    table.extend((em / 20).to_be_bytes());
    table.resize(32, 0);
    table
}

/// The family, regular, one for this file, all of it, a version, and the one that systems look for.
fn names(name: &str) -> Vec<u8> {
    let texts = [
        (1, name),
        (2, "Regular"),
        (3, name),
        (4, name),
        (5, "Version 1.0"),
        (6, name),
    ];
    let mut records = Vec::new();
    let mut storage: Vec<u8> = Vec::new();
    for (kind, text) in texts {
        let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        // Windows, with 16 bits for a letter, in English.
        for value in [3, 1, 0x409, kind, text.len() as u16, storage.len() as u16] {
            records.extend(value.to_be_bytes());
        }
        storage.extend(text);
    }
    let head = [0, texts.len() as u16, 6 + records.len() as u16];
    let head = head.into_iter().flat_map(u16::to_be_bytes);
    head.chain(records).chain(storage).collect()
}

/// Letters that follow each other, with glyphs that do too.
struct Run {
    first: u32,
    last: u32,
    glyph: u32,
}

fn runs(letters: impl Iterator<Item = (char, GlyphId)>) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (letter, glyph) in letters {
        let (letter, glyph) = (u32::from(letter), glyph.to_u32());
        match runs.last_mut() {
            Some(run) if run.last + 1 == letter && run.glyph + letter - run.first == glyph => {
                run.last = letter;
            }
            _ => runs.push(Run {
                first: letter,
                last: letter,
                glyph,
            }),
        }
    }
    runs
}

/// The same letters twice: all of them, and the ones with 16 bits for programs that know only those.
pub fn cmap(letters: &Letters) -> Vec<u8> {
    let short = short_letters(letters);
    let long = long_letters(letters);
    let kinds = if short.is_some() { 2 } else { 1 };
    let start = 4 + 8 * u32::from(kinds);
    let mut table = [0, kinds].map(u16::to_be_bytes).concat();
    let mut place = |encoding: u16, start: u32| {
        table.extend([3, encoding].map(u16::to_be_bytes).concat());
        table.extend(start.to_be_bytes());
    };
    let short = short.unwrap_or_default();
    if kinds == 2 {
        place(1, start);
    }
    place(10, start + short.len() as u32);
    [table, short, long].concat()
}

/// Format 4. `None` when there are more runs than it can have.
fn short_letters(letters: &Letters) -> Option<Vec<u8>> {
    let short = letters
        .iter()
        .filter(|(letter, _)| u32::from(**letter) < 0xFFFF);
    let mut runs = runs(short.map(|(letter, glyph)| (*letter, *glyph)));
    // The end, which every one has to have.
    runs.push(Run {
        first: 0xFFFF,
        last: 0xFFFF,
        glyph: 0,
    });
    let count = runs.len() as u16;
    let length = u16::try_from(16 + 8 * runs.len()).ok()?;
    let half = 1_u16 << count.ilog2();
    let mut table: Vec<u16> = vec![4, length, 0, 2 * count, 2 * half, half.ilog2() as u16];
    table.push(2 * (count - half));
    table.extend(runs.iter().map(|run| run.last as u16));
    table.push(0);
    table.extend(runs.iter().map(|run| run.first as u16));
    table.extend(
        runs.iter()
            .map(|run| (run.glyph as u16).wrapping_sub(run.first as u16)),
    );
    table.resize(table.len() + runs.len(), 0);
    Some(table.into_iter().flat_map(u16::to_be_bytes).collect())
}

/// Format 12.
fn long_letters(letters: &Letters) -> Vec<u8> {
    let runs = runs(letters.iter().map(|(letter, glyph)| (*letter, *glyph)));
    let mut table = [12_u16, 0].map(u16::to_be_bytes).concat();
    let count = runs.len() as u32;
    let runs = runs.iter().flat_map(|run| [run.first, run.last, run.glyph]);
    let values = [16 + 12 * count, 0, count].into_iter().chain(runs);
    table.extend(values.flat_map(u32::to_be_bytes));
    table
}

/// Puts the tables into one file, with the list of them in front.
pub fn sfnt(kind: &[u8; 4], tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let count = tables.len() as u16;
    let half = 1_u16 << count.ilog2();
    let search = [count, 16 * half, half.ilog2() as u16, 16 * (count - half)];
    let mut file = [&kind[..], &search.map(u16::to_be_bytes).concat()].concat();
    let mut start = file.len() + 16 * tables.len();
    for (tag, table) in tables {
        file.extend(tag);
        let place = [checksum(table), start as u32, table.len() as u32];
        file.extend(place.map(u32::to_be_bytes).concat());
        start += table.len().next_multiple_of(4);
    }
    for (_, table) in tables {
        file.extend(table);
        file.resize(file.len().next_multiple_of(4), 0);
    }
    file
}

fn checksum(table: &[u8]) -> u32 {
    let words = table.chunks(4).map(|bytes| {
        let mut word = [0; 4];
        word[..bytes.len()].copy_from_slice(bytes);
        u32::from_be_bytes(word)
    });
    words.fold(0, u32::wrapping_add)
}
