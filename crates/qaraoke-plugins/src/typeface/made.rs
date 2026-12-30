//! Fonts for the tests, also those of the app, which takes this file as its own.

use skrifa::{Font, GlyphId, Tag, raw::FontRef};

use super::{Letters, written};

/// The font of the app.
pub const OURS: &[u8] = include_bytes!("../../../qaraoke/assets/fonts/NotoSansThai-Regular.ttf");

pub fn ours() -> (FontRef<'static>, Letters) {
    let letters = Font::new(OURS, 0)
        .unwrap()
        .charmap()
        .unicodes()
        .collect::<Vec<_>>();
    let letters = letters
        .into_iter()
        .filter_map(|(letter, glyph)| Some((char::from_u32(letter)?, glyph)));
    (FontRef::new(OURS).unwrap(), letters.collect())
}

/// A font without Thai in which every small letter and digit is as wide as an `M`, so that it is told apart from ours.
pub fn boxes() -> Vec<u8> {
    let (font, mut letters) = ours();
    letters.retain(|letter, _| !('\u{e00}'..='\u{e7f}').contains(letter));
    let wide = letters[&'M'];
    for (letter, glyph) in &mut letters {
        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            *glyph = wide;
        }
    }
    written::write(&font, "Boxes", &letters, OURS).unwrap()
}

/// A font of the other kind, a `.otf`, with a box for every letter.
pub fn curves() -> Vec<u8> {
    curves_with(&[], &[], 0)
}

/// The same with more that it says about itself, and with more outlines, of which so many are counted as glyphs.
pub fn curves_with(says: &[u8], more: &[&[u8]], counted: u16) -> Vec<u8> {
    let number = |number: i16| [&[28][..], &number.to_be_bytes()].concat();
    let place = |place: usize| [&[29][..], &(place as u32).to_be_bytes()].concat();
    // How many there are, the size of a place, the end of each, and what they are.
    let list = |items: &[&[u8]]| {
        let mut list = (items.len() as u16).to_be_bytes().to_vec();
        if !items.is_empty() {
            list.push(4);
            let ends = items.iter().scan(1, |end, item| {
                *end += item.len() as u32;
                Some(*end)
            });
            list.extend([1].into_iter().chain(ends).flat_map(u32::to_be_bytes));
        }
        [list, items.concat()].concat()
    };
    let right_and_up = [number(100), number(0), vec![21]].concat();
    let sides = [(400, 6), (700, 7), (-400, 6)].map(|(to, way)| [number(to), vec![way]].concat());
    let letter = [right_and_up, sides.concat(), vec![14]].concat();
    let outlines = list(&[&[&[14][..], &[14], &letter], more].concat());
    let charset = [0, 0, 1, 0, 2];
    // The usual width, and what widths are counted from.
    let private = [139, 20, 139, 21, 139, 11];
    // Its names, its ends, and where everything is: the letters are the first two of the standard ones.
    let start = |charset_at: usize| {
        let private_at = charset_at + charset.len();
        let ends = [number(0), number(0), number(500), number(700), vec![5]].concat();
        let names = [number(391), vec![2], number(391), vec![3]].concat();
        let places = [
            place(charset_at),
            vec![15],
            place(private_at + private.len()),
            vec![17],
            number(private.len() as i16),
            place(private_at),
            vec![18],
        ];
        let top = [says, &names, &ends, &places.concat()].concat();
        [
            &[1, 0, 4, 2][..],
            &list(&[b"Curves"]),
            &list(&[&top]),
            &list(&[b"Curves"]),
            &list(&[]),
        ]
        .concat()
    };
    let curves = [&start(start(0).len())[..], &charset, &private, &outlines].concat();

    let ours = ours().0;
    let head = ours
        .table_data(Tag::new(b"head"))
        .unwrap()
        .as_bytes()
        .to_vec();
    let mut line = ours
        .table_data(Tag::new(b"hhea"))
        .unwrap()
        .as_bytes()
        .to_vec();
    line[34..36].copy_from_slice(&3_u16.to_be_bytes());
    let widths = [600_u16, 0, 300, 0, 600, 100].map(u16::to_be_bytes);
    // The others are as wide as the last one, and only say where they start.
    let widths = [widths.concat(), vec![0; 2 * usize::from(counted)]].concat();
    let letters =
        (' '..='~').map(|letter| (letter, GlyphId::new(if letter == ' ' { 1 } else { 2 })));
    let count = [&[0, 0, 0x50, 0][..], &(3 + counted).to_be_bytes()].concat();
    let tables = [
        (*b"CFF ", curves),
        (*b"cmap", written::cmap(&letters.collect())),
        (*b"head", head),
        (*b"hhea", line),
        (*b"hmtx", widths),
        (*b"maxp", count),
    ];
    written::sfnt(b"OTTO", &tables)
}
