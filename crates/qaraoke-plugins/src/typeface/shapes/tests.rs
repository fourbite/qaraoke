use super::*;
use crate::typeface::{
    Typeface,
    made::{OURS, curves, curves_with, ours},
    tests::{place_of, read as read_typeface, with},
};

#[test]
fn a_glyph_reaches_so_far_at_most() {
    let em = 100.;
    let fits = |ends| {
        Ends {
            ends,
            has_any: true,
        }
        .fit(em)
    };
    assert!(fits([-100., -75., 300., 150.]));
    for ends in [
        [-101., 0., 0., 0.],
        [0., -76., 0., 0.],
        [0., 0., 301., 0.],
        [0., 0., 0., 151.],
    ] {
        assert!(!fits(ends), "{ends:?}");
    }
}

#[test]
fn every_point_of_an_outline_counts() {
    let ends = |draw: fn(&mut Ends)| {
        let mut ends = Ends::NONE;
        draw(&mut ends);
        assert!(ends.has_any);
        ends.ends
    };
    assert_eq!(ends(|it| it.move_to(-1., 2.)), [-1., 0., 0., 2.]);
    assert_eq!(ends(|it| it.line_to(3., -4.)), [0., -4., 3., 0.]);
    assert_eq!(ends(|it| it.quad_to(-1., 2., 3., -4.)), [-1., -4., 3., 2.]);
    assert_eq!(
        ends(|it| it.curve_to(-1., 0., 0., 5., 3., -4.)),
        [-1., -4., 3., 5.]
    );
}

const NO_BOX: [i16; 4] = [0; 4];

fn words(words: &[i16]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_be_bytes()).collect()
}

/// A square with its middle on the foot of the letters, so far to each side. The box is what it says about itself.
fn square(side: i16, says: [i16; 4]) -> Vec<u8> {
    let (head, corners) = ([1], [3, 0]);
    // Four points on the line, each with 16 bits for the way from the one before.
    let ways = [-side, 2 * side, 0, -2 * side, -side, 0, 2 * side, 0];
    [
        words(&head),
        words(&says),
        words(&corners),
        vec![1; 4],
        words(&ways),
    ]
    .concat()
}

/// Two glyphs of our font that no letter has, and that have room for the ones above.
fn free_glyphs() -> [GlyphId; 2] {
    let (font, letters) = ours();
    let (places, outlines) = (font.loca(None).unwrap(), font.glyf().unwrap());
    let is_free = |glyph: &GlyphId| {
        let at = |more| places.get_raw((glyph.to_u32() + more) as usize).unwrap();
        let is_used = letters.values().any(|used| used == glyph);
        let is_simple = matches!(
            places.get(*glyph, &outlines),
            Some(LocaGlyph::Glyph(Glyph::Simple(_)))
        );
        !is_used && is_simple && at(1) - at(0) >= 40
    };
    let mut free = (1..).map(GlyphId::new).filter(is_free);
    [free.next().unwrap(), free.next().unwrap()]
}

fn with_glyph(file: Vec<u8>, glyph: GlyphId, outline: &[u8]) -> Vec<u8> {
    let places = ours().0.loca(None).unwrap();
    let at = places.get_raw(glyph.to_u32() as usize).unwrap();
    with(file, b"glyf", at as usize, outline)
}

/// All glyphs that the system gets, whether a letter has them or not.
fn shapes_of(typeface: &Typeface) -> Vec<Shape> {
    let end = End::after(std::time::Duration::from_secs(60));
    read(typeface.file(), end).unwrap()
}

/// `GSUB` can put such a glyph in the place of a letter that fits, and a picture of it would take all of the memory.
#[test]
fn a_glyph_that_no_letter_has_fits_too() {
    let [free, _] = free_glyphs();
    let of = |outline: &[u8]| {
        let file = with_glyph(OURS.to_vec(), free, outline);
        let shapes = shapes_of(&read_typeface(&file, "free").unwrap());
        assert!(shapes.iter().all(Shape::fits));
        shapes[free.to_u32() as usize].has_lines
    };
    assert!(of(&square(700, [-700, -700, 700, 700])));
    assert!(!of(&square(16_000, NO_BOX)));
    // The system believes the box, also when the lines are small.
    assert!(!of(&square(300, [-300, -300, 32_767, 32_767])));
    assert!(!of(&square(300, [-300, -32_767, 300, 300])));
    // The same for one that is made of others.
    let made_of = [words(&[-1, 0, 0, 0, 32_767, 0x0002]), words(&[0, 0])].concat();
    assert!(!of(&made_of));
}

#[test]
fn a_glyph_that_no_letter_has_is_not_too_wide() {
    let [free, _] = free_glyphs();
    let at = 4 * free.to_u32() as usize;
    for (width, expected) in [(2000_u16, 2000_u16), (2001, 0), (65_535, 0)] {
        let file = with(OURS.to_vec(), b"hmtx", at, &width.to_be_bytes());
        let typeface = read_typeface(&file, "wide").unwrap();
        let widths = place_of(typeface.file(), b"hmtx");
        assert_eq!(typeface.file()[widths + at..][..2], expected.to_be_bytes());
        // Its lines are as they were.
        assert!(shapes_of(&typeface)[free.to_u32() as usize].has_lines);
    }
}

/// The last width is for all glyphs that have none of their own.
#[test]
fn the_width_for_all_others_is_found() {
    let font = with(OURS.to_vec(), b"hhea", 34, &2_u16.to_be_bytes());
    let font = FontRef::new(&font).unwrap();
    let widths = font.table_data(Tag::new(b"hmtx")).unwrap();
    for (glyph, at) in [(0, 0), (1, 4), (2, 4), (300, 4)] {
        let width = width_of(&font, GlyphId::new(glyph)).unwrap();
        assert_eq!(width, &widths.as_bytes()[at..], "{glyph}");
    }
}

#[test]
fn no_glyph_is_so_far_out_that_its_numbers_start_again() {
    let fits = |end: f32| {
        [0, 1, 2, 3].map(|side| {
            let mut ends = Ends::NONE;
            ends.ends[side] = end;
            ends.fit(16_384.)
        })
    };
    assert_eq!(fits(16_000.), [true; 4]);
    assert_eq!(fits(16_001.), [false; 4]);
    assert_eq!(fits(-16_001.), [false; 4]);
}

#[test]
fn outlines_of_another_size_than_the_font_says_are_refused() {
    // The start of the names of `curves`, up to the end of its box. A matrix takes as many bytes.
    let known = [&[28, 1, 0x87, 2, 28, 1, 0x87, 3][..], &[28, 0, 0]].concat();
    let at = curves()
        .windows(known.len())
        .position(|bytes| bytes == known)
        .unwrap();
    let with_matrix = |across: [u8; 3], slant: [u8; 3], up: [u8; 3]| {
        let ways = [&across[..], &[139], &slant, &up, &[139, 139, 12, 7]].concat();
        let rest = [&[28, 1, 0x87, 2][..], &ways, &[139, 12, 1]].concat();
        let mut font = curves();
        font[at..at + 21].copy_from_slice(&rest);
        read_typeface(&font, "matrix").is_ok()
    };
    // As numbers in decimal digits: 1E-3 and so on, and 0 in three bytes.
    let small = |digit: u8| [0x1E, 0x1C, digit << 4 | 0xF];
    let none = [28, 0, 0];
    assert!(with_matrix(small(3), none, small(3)));
    for wrong in [1, 6] {
        assert!(!with_matrix(small(wrong), none, small(wrong)), "{wrong}");
        assert!(!with_matrix(small(wrong), none, small(3)), "{wrong}");
    }
    assert!(!with_matrix(small(3), small(3), small(3)));
}

/// Large fonts have their outlines in parts, and each part can have a matrix.
#[test]
fn every_part_has_the_size_that_the_font_says() {
    let list = |items: &[Vec<u8>]| {
        let mut list = vec![0, items.len() as u8, 1, 1];
        let ends = items.iter().scan(1, |end, item| {
            *end += item.len() as u8;
            Some(*end)
        });
        list.extend(ends);
        [list, items.concat()].concat()
    };
    let is_plain = |matrices: &[Vec<u8>], patience| {
        // Each has a private part of no size.
        let part = |matrix: &Vec<u8>| [&[139, 139, 18][..], matrix].concat();
        let parts: Vec<_> = matrices.iter().map(part).collect();
        // It is in parts, and says where the one outline and the parts are.
        let top = [139, 139, 139, 12, 30, 28, 0, 33, 17, 28, 0, 39, 12, 36];
        let font = [
            vec![1, 0, 4, 2],
            list(&[b"A".to_vec()]),
            list(&[top.to_vec()]),
            vec![0; 4],
            list(&[vec![14]]),
            list(&parts),
        ];
        has_plain_matrices(&font.concat(), 1000, End::after(patience))
    };
    let minute = std::time::Duration::from_secs(60);
    // 1E-3 and so on for across and up, and nothing for the others.
    let matrix = |across: u8, up: u8| {
        let number = |digit: u8| [0x1E, 0x1C, digit << 4 | 0xF];
        let ways = [&number(across)[..], &[139, 139], &number(up)].concat();
        [ways, vec![139, 139, 12, 7]].concat()
    };
    let plain = || matrix(3, 3);
    for good in [vec![vec![]], vec![plain()], vec![vec![], plain()]] {
        assert_eq!(is_plain(&good, minute), Some(true), "{good:?}");
    }
    // The last one cannot be read, so its part looks like one without a matrix.
    for wrong in [matrix(1, 1), matrix(6, 6), matrix(1, 3)] {
        assert_eq!(is_plain(&[plain(), wrong], minute), Some(false));
    }
    let no_time = std::time::Duration::ZERO;
    assert_eq!(is_plain(&[plain()], no_time), Some(false));
}

#[test]
fn a_glyph_of_the_other_kind_gets_empty_too() {
    let mut font = curves();
    let shapes = [true, true, false].map(|outline_fits| Shape {
        outline_fits,
        width_fits: true,
        has_lines: true,
    });
    let has_lines = |font: &[u8]| {
        let end = End::after(std::time::Duration::from_secs(60));
        read(font, end).unwrap()[2].has_lines
    };
    assert!(has_lines(&font));
    empty(
        &mut font,
        &shapes,
        End::after(std::time::Duration::from_secs(60)),
    )
    .unwrap();
    assert!(!has_lines(&font));
}

/// So far to the right that it does not fit: a step to the start, one line, and the end.
const LONG: &[u8] = &[139, 139, 21, 28, 0x4E, 0x20, 6, 14];

/// `GSUB` can name an outline after the last glyph, and the system draws it.
#[test]
fn a_font_with_more_or_fewer_outlines_than_glyphs_is_refused() {
    for (outlines, glyphs, is_taken) in [(1, 1, true), (1, 0, false), (1, 2, false), (0, 0, true)] {
        let font = curves_with(&[], &[LONG].repeat(outlines), glyphs);
        let result = read_typeface(&font, "count");
        assert_eq!(result.is_ok(), is_taken, "{outlines} {glyphs}");
    }
}

/// To open the outlines again for each glyph would take a minute here.
#[test]
fn many_large_glyphs_get_empty_in_no_time() {
    // The ends of the font, again and again.
    let says = [139, 139, 139, 139, 5].repeat(40_000);
    let count = 10_000;
    let mut font = curves_with(&says, &[LONG].repeat(count.into()), count);
    let shape = |glyph| Shape {
        outline_fits: glyph < 3,
        width_fits: true,
        has_lines: true,
    };
    let shapes: Vec<_> = (0..count + 3).map(shape).collect();
    let mut empty_within = |patience| empty(&mut font, &shapes, End::after(patience));
    assert!(empty_within(crate::patience::PATIENCE).is_some());
    assert!(empty_within(std::time::Duration::ZERO).is_none());
}

/// Here a small one hangs on a point of a large one, which is gone then.
#[test]
fn a_font_that_breaks_without_a_large_glyph_is_refused() {
    let [large, made] = free_glyphs();
    let (font, letters) = ours();
    let small = letters[&'.'];
    let Some(Glyph::Simple(dot)) = glyph_of(&font, small) else {
        panic!("the dot is made of others");
    };
    // Both have fewer points than that without the four of the large one, also with the four that every glyph has.
    let point = dot.num_points() as u8 + 5;
    let part = |flags: i16, glyph: GlyphId, places: [u8; 2]| {
        [words(&[flags, glyph.to_u32() as i16]), places.to_vec()].concat()
    };
    // The large one as a 64th of its size, and then the small one, whose first point is on that one.
    let parts = [
        part(0x2A, large, [0, 0]),
        words(&[256]),
        part(0, small, [point, 0]),
    ];
    let outline = [words(&[-1, 0, 0, 0, 0]), parts.concat()].concat();
    let file = |side| {
        let file = with_glyph(OURS.to_vec(), large, &square(side, NO_BOX));
        with_glyph(file, made, &outline)
    };
    assert!(read_typeface(&file(700), "hanging").is_ok());
    assert!(read_typeface(&file(16_000), "hanging").is_err());
}
