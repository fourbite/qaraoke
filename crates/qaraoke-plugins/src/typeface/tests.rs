use skrifa::raw::{FontData, FontRead};

use super::made::{OURS, boxes, curves, ours};
use super::*;

pub(super) fn read(file: &[u8], name: &str) -> Result<Typeface, Unreadable> {
    Typeface::read(file, name, OURS)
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
pub(super) fn entry(file: &[u8], tag: &[u8; 4]) -> usize {
    let count = u16::from_be_bytes([file[4], file[5]]);
    let entries = (0..usize::from(count)).map(|place| 12 + 16 * place);
    entries
        .into_iter()
        .find(|at| &file[*at..at + 4] == tag)
        .unwrap()
}

/// The font with one table under a name that nobody looks for.
fn without(tag: &[u8; 4]) -> Vec<u8> {
    let mut file = OURS.to_vec();
    let at = entry(&file, tag);
    file[at..at + 4].copy_from_slice(b"zzzz");
    file
}

pub(super) fn place_of(file: &[u8], tag: &[u8; 4]) -> usize {
    let entry = entry(file, tag);
    u32::from_be_bytes(file[entry + 8..entry + 12].try_into().unwrap()) as usize
}

/// The font with other bytes at this place of a table.
pub(super) fn with(mut file: Vec<u8>, tag: &[u8; 4], at: usize, bytes: &[u8]) -> Vec<u8> {
    let start = place_of(&file, tag);
    file[start + at..start + at + bytes.len()].copy_from_slice(bytes);
    file
}

#[test]
fn ours_is_the_same_when_it_is_written_again() {
    let typeface = read(OURS, "test").unwrap();
    assert_eq!(typeface.family(), "Qaraoke-test");
    let (_, mut letters) = ours();
    // Some letters of the font have no outline or place that fits.
    letters.retain(|letter, _| typeface.has(*letter));
    assert!(letters.len() > 300 && typeface.has('ก') && typeface.has('่'));
    assert_eq!(written_letters(&typeface), letters);

    let font = Font::new(typeface.file().to_vec(), 0).unwrap();
    let ours = Font::new(OURS, 0).unwrap();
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
    let boxes = read(&boxes(), "boxes").unwrap();
    assert!(boxes.has('a') && !boxes.has('ก'));
    // All letters are there, but no mark has a place.
    let without_places = read(&without(b"GPOS"), "marks").unwrap();
    assert!(without_places.has('a'));
    assert!(
        !written_letters(&without_places)
            .keys()
            .any(|letter| THAI.contains(letter))
    );
    // Marks have a place on letters only, or on other marks only.
    for kind in [b"mkmk", b"mark"] {
        let mut file = OURS.to_vec();
        let start = place_of(&file, b"GPOS");
        let names = file[start..].windows(4).take(2000).enumerate();
        let names: Vec<_> = names
            .filter(|(_, name)| name == kind)
            .map(|(at, _)| start + at)
            .collect();
        assert!(!names.is_empty());
        for at in names {
            file[at..at + 4].copy_from_slice(b"zzzz");
        }
        assert!(!read(&file, "half").unwrap().has('ก'), "{kind:?}");
    }
    // One consonant is a letter on which no mark has a place.
    let (font, mut letters) = ours();
    letters.insert('ฬ', letters[&'M']);
    let odd = written::write(&font, "Odd", &letters, OURS).unwrap();
    assert!(!read(&odd, "odd").unwrap().has('ก'));
    // One consonant is missing.
    let (font, mut letters) = ours();
    letters.remove(&'ฬ');
    let missing = written::write(&font, "Missing", &letters, OURS).unwrap();
    assert!(!read(&missing, "missing").unwrap().has('ก'));
}

#[test]
fn a_typeface_without_the_letters_that_are_needed_is_refused() {
    for needed in ['m', ' ', '7', 'Q'] {
        let (font, mut letters) = ours();
        letters.remove(&needed);
        let file = written::write(&font, "Few", &letters, OURS).unwrap();
        assert_eq!(read(&file, "few"), Err(Unreadable), "{needed:?}");
    }
}

#[test]
fn a_broken_typeface_is_refused() {
    for file in [&b""[..], b"OTTO", b"not a font at all", &OURS[..1000]] {
        assert_eq!(read(file, "broken"), Err(Unreadable));
    }
    for tag in [
        b"head", b"hhea", b"maxp", b"hmtx", b"glyf", b"loca", b"cmap",
    ] {
        let result = read(&without(tag), "broken");
        assert_eq!(
            result,
            Err(Unreadable),
            "without {}",
            String::from_utf8_lossy(tag)
        );
    }
    // Without any lines it is empty and fine.
    let empty = with(OURS.to_vec(), b"glyf", 0, &[0, 0]);
    assert!(read(&empty, "empty").is_ok());
    // An outline that says it has thousands of parts more than there is room for.
    let broken = with(OURS.to_vec(), b"glyf", 0, &[0x7F, 0xFF]);
    assert_eq!(read(&broken, "broken"), Err(Unreadable));
}

/// A second kind of outlines, which one system could draw while another one was checked.
#[test]
fn only_the_outlines_that_were_checked_get_to_the_system() {
    let renamed = |from: &[u8; 4], to: &[u8; 4]| {
        let mut file = OURS.to_vec();
        let at = entry(&file, from);
        file[at..at + 4].copy_from_slice(to);
        file
    };
    // The table of the style is not needed, so its place can have the other name.
    assert_eq!(read(&renamed(b"OS/2", b"CFF "), "both"), Err(Unreadable));
    let typeface = read(&renamed(b"OS/2", b"VARC"), "more").unwrap();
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
    let small = with(OURS.to_vec(), b"head", 18, &100_u16.to_be_bytes());
    assert_eq!(read(&small, "large"), Err(Unreadable));
}

#[test]
fn a_letter_that_takes_too_much_of_a_line_is_left_to_ours() {
    let glyph = ours().1[&'*'].to_u32() as usize;
    for (width, has) in [(1500_u16, true), (2000, true), (2001, false)] {
        let font = with(OURS.to_vec(), b"hmtx", 4 * glyph, &width.to_be_bytes());
        assert_eq!(read(&font, "wide").unwrap().has('*'), has, "{width}");
    }
}

#[test]
fn a_text_is_in_pieces_of_letters_from_here_and_from_ours() {
    let typeface = read(&boxes(), "pieces").unwrap();
    let pieces = [(true, "ab"), (false, "ที่"), (true, "c")];
    assert_eq!(typeface.pieces("abที่c"), pieces);
    assert_eq!(typeface.pieces("ที่"), [(false, "ที่")]);
    assert_eq!(typeface.pieces(""), []);
}

/// The older list ends with a run for the last number of 16 bits, so a letter there is only in the newer one.
#[test]
fn the_older_list_has_one_end() {
    let letters = |letters: &str| -> Letters {
        let letters = letters.chars();
        letters.map(|letter| (letter, GlyphId::new(7))).collect()
    };
    // Twice the number of runs, and what a program needs to look for one by halves.
    for (text, expected) in [("a\u{ffff}", [4, 4, 1, 0]), ("acegik", [14, 8, 2, 6])] {
        let cmap = written::cmap(&letters(text));
        let word = |at| u16::from_be_bytes([cmap[at], cmap[at + 1]]);
        assert_eq!([26, 28, 30, 32].map(word), expected, "{text:?}");
    }
}

#[test]
fn a_typeface_that_takes_too_long_is_refused() {
    assert!(Typeface::read_within(OURS, "slow", OURS, Duration::ZERO).is_none());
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
        let file = written::write(&font, "Many", &letters, OURS).unwrap();
        let written = Font::new(file.clone(), 0).unwrap();
        assert_eq!(letters_of(&written), letters);
        let list = FontRef::new(&file)
            .unwrap()
            .table_data(Tag::new(b"cmap"))
            .unwrap();
        assert_eq!(list.as_bytes()[2..4], u16::to_be_bytes(kinds));
    }
}

#[test]
fn the_other_kind_of_font_goes_the_same_way() {
    let typeface = read(&curves(), "curves").unwrap();
    assert!(typeface.file().starts_with(b"OTTO"));
    assert!(typeface.has('m') && !typeface.has('ก'));
    assert_eq!(format!("{typeface:?}"), "Qaraoke-curves");
    assert_eq!(typeface, read(&curves(), "curves").unwrap());
    assert_ne!(typeface, read(&boxes(), "boxes").unwrap());
}

#[test]
fn random_typefaces_never_panic() {
    let (cases, good) = crate::random_tests::run(|mut random| {
        let mut file = whole_font();
        for _ in 0..random.usize(1..4) {
            let at = random.usize(..file.len());
            file[at] = random.u8(..);
        }
        read(&file, "random").is_ok()
    });
    assert!(good > 0, "none of {cases} is taken");
}

fn whole_font() -> Vec<u8> {
    static WHOLE: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(boxes);
    WHOLE.clone()
}

/// Two units for each one that the font beside it has, and three letters of which two follow each other.
#[test]
fn each_new_table_says_what_the_specification_wants() {
    let large = with(OURS.to_vec(), b"head", 18, &2000_u16.to_be_bytes());
    let letters =
        [('a', 5), ('b', 6), ('z', 9)].map(|(letter, glyph)| (letter, GlyphId::new(glyph)));
    let file = written::write(
        &FontRef::new(&large).unwrap(),
        "Name",
        &letters.into(),
        OURS,
    )
    .unwrap();
    let font = FontRef::new(&file).unwrap();
    let bytes = |tag: &[u8; 4]| font.table_data(Tag::new(tag)).unwrap().as_bytes().to_vec();
    let word = |table: &[u8], at: usize| i16::from_be_bytes([table[at], table[at + 1]]);

    let line = Font::new(OURS, 0).unwrap().metrics().hhea_line.unwrap();
    let (above, below) = (
        line.ascender.to_f32() as i16 * 2,
        line.descender.to_f32() as i16 * 2,
    );
    assert!(below < 0);
    let hhea = bytes(b"hhea");
    assert_eq!(
        (hhea.len(), word(&hhea, 4), word(&hhea, 6), word(&hhea, 8)),
        (36, above, below, 0)
    );

    let os_2 = bytes(b"OS/2");
    assert_eq!(os_2.len(), 96);
    // Its version, the width of a letter, the weight, and that it is regular and has this line.
    assert_eq!(
        [0, 2, 4, 6, 8, 62].map(|at| word(&os_2, at)),
        [4, 1000, 400, 5, 0, 0xC0]
    );
    assert_eq!([64, 66].map(|at| word(&os_2, at)), ['a' as i16, 'z' as i16]);
    assert_eq!(
        [68, 70, 72, 74, 76].map(|at| word(&os_2, at)),
        [above, below, 0, above, -below]
    );
    // The height of `x` and of `H`, and the space.
    assert_eq!(
        [86, 88, 90, 92, 94].map(|at| word(&os_2, at)),
        [1000, 1400, 0, 32, 8]
    );

    let post = bytes(b"post");
    assert_eq!(
        (post.len(), &post[..8]),
        (32, &[0, 3, 0, 0, 0, 0, 0, 0][..])
    );
    assert_eq!((word(&post, 8), word(&post, 10)), (-200, 100));

    let names = font.name().unwrap();
    let names: Vec<_> = names
        .name_record()
        .iter()
        .map(|record| {
            let text = record.string(names.string_data()).unwrap().to_string();
            (record.name_id().to_u16(), text)
        })
        .collect();
    let expected = [
        (1, "Name"),
        (2, "Regular"),
        (3, "Name"),
        (4, "Name"),
        (5, "Version 1.0"),
        (6, "Name"),
    ];
    assert_eq!(names, expected.map(|(kind, text)| (kind, text.to_owned())));

    // Both lists: how long they are, and one run for `a` and `b`, one for `z`, and one for the end.
    let cmap = bytes(b"cmap");
    let short = &cmap[20..];
    assert_eq!(
        [0, 2, 4, 6, 8, 10, 12].map(|at| word(short, at)),
        [4, 40, 0, 6, 4, 1, 2]
    );
    let long = &cmap[60..];
    let numbers: Vec<_> = long[4..]
        .chunks(4)
        .map(|it| u32::from_be_bytes(it.try_into().unwrap()))
        .collect();
    assert_eq!(
        (word(long, 0), numbers),
        (12, vec![40, 0, 2, 97, 98, 5, 122, 122, 9])
    );

    // How many tables there are, and what a program needs to look for one by halves.
    let count = i16::from_be_bytes([file[4], file[5]]);
    assert_eq!(
        [4, 6, 8, 10].map(|at| word(&file, at)),
        [count, 128, 3, 16 * (count - 8)]
    );
    for entry in file[12..].chunks(16).take(count as usize) {
        let [sum, start, length] =
            [4, 8, 12].map(|at| u32::from_be_bytes(entry[at..at + 4].try_into().unwrap()));
        let table = &file[start as usize..][..length as usize];
        let words = table.chunks(4).map(|word| {
            let shift = 8 * (4 - word.len());
            word.iter()
                .fold(0_u32, |sum, byte| sum << 8 | u32::from(*byte))
                << shift
        });
        assert_eq!(
            words.fold(0_u32, u32::wrapping_add),
            sum,
            "{:?}",
            &entry[..4]
        );
        assert_eq!(start % 4, 0);
    }
}

/// Each program would take another number in the place of one that is not allowed.
#[test]
fn the_units_of_a_font_are_from_16_to_16384() {
    let (_, letters) = ours();
    for (em, is_taken) in [(15, false), (16, true), (16_384, true), (16_385, false)] {
        let file = with(OURS.to_vec(), b"head", 18, &u16::to_be_bytes(em));
        let font = FontRef::new(&file).unwrap();
        let written = written::write(&font, "Units", &letters, OURS);
        assert_eq!(written.is_some(), is_taken, "{em}");
    }
}

/// So a small file cannot become a huge font.
#[test]
fn tables_that_share_their_bytes_are_refused() {
    let kept = [
        b"maxp", b"hmtx", b"glyf", b"loca", b"GDEF", b"GPOS", b"GSUB", b"head",
    ];
    let length_at = |tag| entry(OURS, tag) + 12;
    let length = |tag| u32::from_be_bytes(OURS[length_at(tag)..][..4].try_into().unwrap());
    let room = OURS.len() as u32 - kept.map(length).iter().sum::<u32>();
    // The one that has the most behind it.
    let first = kept.into_iter().min_by_key(|tag| place_of(OURS, tag));
    let first = first.unwrap();
    for (more, is_taken) in [(room, true), (room + 1, false)] {
        let mut file = OURS.to_vec();
        let longer = length(first) + more;
        file[length_at(first)..][..4].copy_from_slice(&longer.to_be_bytes());
        assert_eq!(read(&file, "shared").is_ok(), is_taken, "{more}");
    }
}

/// 10,000 features with thousands of names each would take half a minute.
#[test]
fn features_name_so_many_parts_at_most() {
    let words =
        |words: &[u16]| -> Vec<u8> { words.iter().flat_map(|word| word.to_be_bytes()).collect() };
    let named = 6000;
    let feature = |first: u16| {
        let names: Vec<_> = (first..first + named).collect();
        words(&[&[0, named][..], &names].concat())
    };
    // Its version, where its three lists are, and the list of features with where each of them is.
    let head = words(&[1, 0, 0, 10, 0]);
    let second = 14 + 4 + 2 * named;
    let list = [
        words(&[2]),
        b"mark".to_vec(),
        words(&[14]),
        b"mkmk".to_vec(),
        words(&[second]),
    ];
    let table = [head, list.concat(), feature(0), feature(named)].concat();
    let gpos = Gpos::read(FontData::new(&table)).unwrap();
    let lookups = lookups_for_marks(&gpos).unwrap();
    assert!(lookups.into_iter().eq(0..MOST_NAMED as u16));
}

/// Nobody would see that a letter is there.
#[test]
fn a_letter_without_lines_is_left_to_ours() {
    let (font, mut letters) = ours();
    letters.insert('*', letters[&' ']);
    let file = written::write(&font, "Unseen", &letters, OURS).unwrap();
    let typeface = read(&file, "unseen").unwrap();
    assert!(!typeface.has('*') && typeface.has(' ') && typeface.has('+'));
}
