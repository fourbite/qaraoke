use fastrand::Rng;

use super::*;
use crate::theme;

impl std::fmt::Debug for Typeface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.family())
    }
}

fn ours() -> (FontRef<'static>, Letters) {
    let letters = Font::new(theme::FONT_FILE, 0)
        .unwrap()
        .charmap()
        .unicodes()
        .collect::<Vec<_>>();
    let letters = letters
        .into_iter()
        .filter_map(|(letter, glyph)| Some((char::from_u32(letter)?, glyph)));
    (FontRef::new(theme::FONT_FILE).unwrap(), letters.collect())
}

/// A font without Thai in which every small letter and digit is as wide as an `M`, so that it is told apart from ours.
pub(crate) fn boxes() -> Vec<u8> {
    let (font, mut letters) = ours();
    letters.retain(|letter, _| !THAI.contains(letter));
    let wide = letters[&'M'];
    for (letter, glyph) in &mut letters {
        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            *glyph = wide;
        }
    }
    written::write(&font, "Boxes", &letters).unwrap()
}

fn written_letters(typeface: &Typeface) -> Letters {
    let font = Font::new(typeface.file().to_vec(), 0).unwrap();
    let letters: Vec<_> = font.charmap().unicodes().collect();
    let letters = letters
        .into_iter()
        .filter_map(|(letter, glyph)| Some((char::from_u32(letter)?, glyph)));
    letters.collect()
}

/// The list of tables in a font: the name of each, and where its entry is.
fn entry(file: &[u8], tag: &[u8; 4]) -> usize {
    let count = u16::from_be_bytes([file[4], file[5]]);
    let entries = (0..usize::from(count)).map(|place| 12 + 16 * place);
    entries
        .into_iter()
        .find(|at| &file[*at..at + 4] == tag)
        .unwrap()
}

/// The font with one table under a name that nobody looks for.
fn without(tag: &[u8; 4]) -> Vec<u8> {
    let mut file = theme::FONT_FILE.to_vec();
    let at = entry(&file, tag);
    file[at..at + 4].copy_from_slice(b"zzzz");
    file
}

/// The font with other bytes at this place of a table.
fn with(mut file: Vec<u8>, tag: &[u8; 4], at: usize, bytes: &[u8]) -> Vec<u8> {
    let entry = entry(&file, tag);
    let start = u32::from_be_bytes(file[entry + 8..entry + 12].try_into().unwrap()) as usize;
    file[start + at..start + at + bytes.len()].copy_from_slice(bytes);
    file
}

#[test]
fn ours_is_the_same_when_it_is_written_again() {
    let typeface = Typeface::read(theme::FONT_FILE, "test").unwrap();
    assert_eq!(typeface.family(), "Qaraoke-test");
    let (_, mut letters) = ours();
    // Some letters of the font have no outline or place that fits.
    letters.retain(|letter, _| typeface.has(*letter));
    assert!(letters.len() > 300 && typeface.has('ก') && typeface.has('่'));
    assert_eq!(written_letters(&typeface), letters);

    let font = Font::new(typeface.file().to_vec(), 0).unwrap();
    let ours = Font::new(theme::FONT_FILE, 0).unwrap();
    assert_eq!(font.units_per_em(), ours.units_per_em());
    assert_eq!(font.metrics().hhea_line, ours.metrics().hhea_line);
    let names = format!(
        "{:?}",
        FontRef::new(typeface.file())
            .unwrap()
            .table_data(Tag::new(b"name"))
    );
    assert!(!names.is_empty());
}

#[test]
fn a_typeface_that_cannot_write_thai_leaves_it_to_ours() {
    let boxes = Typeface::read(&boxes(), "boxes").unwrap();
    assert!(boxes.has('a') && !boxes.has('ก'));
    // All letters are there, but no mark has a place.
    let without_places = Typeface::read(&without(b"GPOS"), "marks").unwrap();
    assert!(without_places.has('a'));
    assert!(
        !written_letters(&without_places)
            .keys()
            .any(|letter| THAI.contains(letter))
    );
    // One consonant is missing.
    let (font, mut letters) = ours();
    letters.remove(&'ฬ');
    let missing = written::write(&font, "Missing", &letters).unwrap();
    assert!(!Typeface::read(&missing, "missing").unwrap().has('ก'));
}

#[test]
fn a_typeface_without_the_letters_that_are_needed_is_refused() {
    for needed in ['m', ' ', '7', 'Q'] {
        let (font, mut letters) = ours();
        letters.remove(&needed);
        let file = written::write(&font, "Few", &letters).unwrap();
        assert_eq!(Typeface::read(&file, "few"), Err(Unreadable), "{needed:?}");
    }
}

#[test]
fn a_broken_typeface_is_refused() {
    for file in [
        &b""[..],
        b"OTTO",
        b"not a font at all",
        &theme::FONT_FILE[..1000],
    ] {
        assert_eq!(Typeface::read(file, "broken"), Err(Unreadable));
    }
    for tag in [
        b"head", b"hhea", b"maxp", b"hmtx", b"glyf", b"loca", b"cmap",
    ] {
        let result = Typeface::read(&without(tag), "broken");
        assert_eq!(
            result,
            Err(Unreadable),
            "without {}",
            String::from_utf8_lossy(tag)
        );
    }
    // An outline that says it has thousands of parts more than there is room for.
    let broken = with(theme::FONT_FILE.to_vec(), b"glyf", 0, &[0x7F, 0xFF]);
    assert_eq!(Typeface::read(&broken, "broken"), Err(Unreadable));
}

/// A second kind of outlines, which one system could draw while another one was checked.
#[test]
fn only_the_outlines_that_were_checked_get_to_the_system() {
    let renamed = |from: &[u8; 4], to: &[u8; 4]| {
        let mut file = theme::FONT_FILE.to_vec();
        let at = entry(&file, from);
        file[at..at + 4].copy_from_slice(to);
        file
    };
    // The table of the style is not needed, so its place can have the other name.
    assert_eq!(
        Typeface::read(&renamed(b"OS/2", b"CFF "), "both"),
        Err(Unreadable)
    );
    let typeface = Typeface::read(&renamed(b"OS/2", b"VARC"), "more").unwrap();
    let count = u16::from_be_bytes([typeface.file()[4], typeface.file()[5]]);
    let known = [
        b"GDEF", b"GPOS", b"GSUB", b"OS/2", b"cmap", b"glyf", b"head", b"hhea", b"hmtx", b"loca",
        b"maxp", b"name", b"post",
    ];
    let tables = (0..usize::from(count)).map(|place| &typeface.file()[12 + 16 * place..][..4]);
    assert_eq!(tables.collect::<Vec<_>>(), known);
}

#[test]
fn letters_of_another_size_are_left_to_ours() {
    // As many units as the font has for one size of text: with a tenth of them, everything is ten times as large.
    let small = with(
        theme::FONT_FILE.to_vec(),
        b"head",
        18,
        &100_u16.to_be_bytes(),
    );
    assert_eq!(Typeface::read(&small, "large"), Err(Unreadable));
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
fn a_typeface_that_takes_too_long_is_refused() {
    assert!(Typeface::read_within(theme::FONT_FILE, "slow", Duration::ZERO).is_none());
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

/// Damaged fonts that are taken go to the system, as in the app. None may end the process.
#[test]
fn random_typefaces_end_nothing() {
    let app = crate::off_screen::OffScreenApp::new();
    let start = Instant::now();
    let (mut taken, mut case) = (0, 0);
    while start.elapsed() < Duration::from_secs(4) {
        let mut random = Rng::with_seed(case);
        let mut file = boxes();
        for _ in 0..random.usize(1..4) {
            let at = random.usize(..file.len());
            file[at] = random.u8(..);
        }
        case += 1;
        let Ok(typeface) = Typeface::read(&file, &format!("random-{case}")) else {
            continue;
        };
        taken += 1;
        let font = theme::font_of(&typeface);
        app.read(|cx| {
            let fonts = cx.text_system();
            if fonts
                .add_fonts(vec![typeface.file().to_vec().into()])
                .is_ok()
            {
                let id = fonts.resolve_font(&font);
                for letter in "Wam7 ก".chars() {
                    let _ = fonts.advance(id, gpui::px(40.), letter);
                    let _ = fonts.typographic_bounds(id, gpui::px(40.), letter);
                }
            }
        });
    }
    assert!(taken > 0, "none of {case} is taken");
}

/// A font can have more runs of letters than the older list can name. Then only the newer one is there.
#[test]
fn many_letters_apart_are_all_in_the_list() {
    let (font, _) = ours();
    let letters = |last: u32| -> Letters {
        let apart = (0x20..last).step_by(2).filter_map(char::from_u32);
        apart.map(|letter| (letter, GlyphId::new(7))).collect()
    };
    for (last, kinds) in [(0x3000, 2), (0x9000, 1)] {
        let letters = letters(last);
        let file = written::write(&font, "Many", &letters).unwrap();
        let written = Font::new(file.clone(), 0).unwrap();
        assert_eq!(letters_of(&written), letters);
        let list = FontRef::new(&file)
            .unwrap()
            .table_data(Tag::new(b"cmap"))
            .unwrap();
        assert_eq!(list.as_bytes()[2..4], u16::to_be_bytes(kinds));
    }
}

/// A font of the other kind, a `.otf`, with a box for every letter.
pub(crate) fn curves() -> Vec<u8> {
    let number = |number: i16| [&[28][..], &number.to_be_bytes()].concat();
    // How many there are, the size of a place, the end of each, and what they are.
    let list = |items: &[&[u8]]| {
        let mut list = (items.len() as u16).to_be_bytes().to_vec();
        if !items.is_empty() {
            list.push(1);
            let ends = items.iter().scan(1, |end, item| {
                *end += item.len() as u8;
                Some(*end)
            });
            list.extend([1].into_iter().chain(ends));
        }
        [list, items.concat()].concat()
    };
    let right_and_up = [number(100), number(0), vec![21]].concat();
    let sides = [(400, 6), (700, 7), (-400, 6)].map(|(to, way)| [number(to), vec![way]].concat());
    let letter = [right_and_up, sides.concat(), vec![14]].concat();
    let outlines = list(&[&[14], &[14], &letter]);
    // Its names, its ends, and where everything is: the letters are the first two of the standard ones.
    let start = |charset: i16| {
        let (outlines, private) = (
            charset + 5,
            charset + 5 + list(&[&[14], &[14], &letter]).len() as i16,
        );
        let ends = [number(0), number(0), number(500), number(700), vec![5]].concat();
        let names = [number(391), vec![2], number(391), vec![3]].concat();
        let places = [
            number(charset),
            vec![15],
            number(outlines),
            vec![17],
            number(6),
            number(private),
            vec![18],
        ];
        let top = [names, ends, places.concat()].concat();
        [
            &[1, 0, 4, 2][..],
            &list(&[b"Curves"]),
            &list(&[&top]),
            &list(&[b"Curves"]),
            &list(&[]),
        ]
        .concat()
    };
    let charset = [0, 0, 1, 0, 2];
    // The usual width, and what widths are counted from.
    let private = [139, 20, 139, 21, 139, 11];
    let curves = [
        &start(start(0).len() as i16)[..],
        &charset,
        &outlines,
        &private,
    ]
    .concat();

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
    let widths = [600_u16, 0, 300, 0, 600, 100]
        .map(u16::to_be_bytes)
        .concat();
    let letters =
        (' '..='~').map(|letter| (letter, GlyphId::new(if letter == ' ' { 1 } else { 2 })));
    let count = [&[0, 0, 0x50, 0][..], &[0, 3]].concat();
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

#[test]
fn the_other_kind_of_font_goes_the_same_way() {
    let app = crate::off_screen::OffScreenApp::new();
    let typeface = Typeface::read(&curves(), "curves").unwrap();
    assert!(typeface.file().starts_with(b"OTTO"));
    assert!(typeface.has('m') && !typeface.has('ก'));
    let font = theme::font_of(&typeface);
    app.read(|cx| {
        let fonts = cx.text_system();
        fonts
            .add_fonts(vec![typeface.file().to_vec().into()])
            .unwrap();
        let id = fonts.resolve_font(&font);
        assert_eq!(fonts.get_font_for_id(id), Some(font));
        let width = fonts.advance(id, gpui::px(100.), 'i').unwrap().width;
        // Windows takes this small font and reads nothing of it. Noto Sans as a `.otf` works there.
        let expected = if cfg!(windows) { 0. } else { 60. };
        assert!(
            (width - gpui::px(expected)).abs() < gpui::px(0.01),
            "{width}"
        );
    });
}
