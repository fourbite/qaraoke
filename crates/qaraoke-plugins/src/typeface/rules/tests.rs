use super::*;
use crate::typeface::{
    Unreadable,
    made::OURS,
    tests::{place_of, read, with},
};

fn words(words: &[usize]) -> Vec<u8> {
    let words = words.iter().map(|word| *word as u16);
    words.flat_map(u16::to_be_bytes).collect()
}

/// A list of places, from its own start, and what is there. With `front` before it.
fn list(front: &[usize], items: &[Vec<u8>]) -> Vec<u8> {
    let mut at = 2 * (front.len() + 1 + items.len());
    let mut places = vec![items.len()];
    for item in items {
        places.push(at);
        at += item.len();
    }
    [words(front), words(&places), items.concat()].concat()
}

fn lookup(kind: usize, parts: &[Vec<u8>]) -> Vec<u8> {
    list(&[kind, 0], parts)
}

/// Only lookups, and no language.
fn table(lookups: &[Vec<u8>]) -> Vec<u8> {
    [words(&[1, 0, 0, 0, 10]), list(&[], lookups)].concat()
}

fn changes(lookups: &[Vec<u8>]) -> Option<usize> {
    count(&table(lookups), change, 1000)
}

/// One rule in one set, in the given format. `front` is what stands between the format and the sets.
fn one_rule(format: usize, front: &[usize], rule: &[usize]) -> Vec<u8> {
    let set = list(&[], &[words(rule)]);
    list(&[&[format][..], front].concat(), &[set])
}

#[test]
fn each_name_counts() {
    // A lookup and its parts, whatever is in them.
    assert_eq!(changes(&[]), Some(0));
    assert_eq!(changes(&[lookup(1, &[])]), Some(1));
    let simple = || words(&[1, 0, 0]);
    assert_eq!(changes(&[lookup(1, &[simple(), simple()])]), Some(3));
    // Two sets with two and one rules, and one that is not there.
    let set = |rules| list(&[], &vec![words(&[7, 1]); rules]);
    let mut sets = list(&[1, 0], &[set(2), set(1), vec![]]);
    let sets_at = 4 + 2 * 3;
    sets[sets_at..sets_at + 2].fill(0);
    assert_eq!(changes(&[lookup(4, &[sets])]), Some(1 + 1 + 3 + 3));
}

/// The lookup that a rule names counts once more, with all that is in it.
#[test]
fn what_a_rule_names_counts_again() {
    // It counts 1, and its one part does too.
    let simple = lookup(1, &[words(&[1, 0, 0])]);
    let alone = 2;
    let after: [(usize, Vec<u8>); 3] = [
        (2, one_rule(1, &[0], &[3, 2, 9, 9, 0, 1, 0, 1])),
        (2, one_rule(2, &[0, 0], &[1, 2, 0, 1, 0, 1])),
        (0, words(&[3, 2, 2, 9, 9, 0, 1, 0, 1])),
    ];
    let around: [(usize, Vec<u8>); 3] = [
        (2, one_rule(1, &[0], &[2, 9, 9, 2, 9, 1, 9, 2, 0, 1, 0, 1])),
        (2, one_rule(2, &[0; 4], &[0, 1, 0, 2, 0, 1, 0, 1])),
        (0, words(&[3, 1, 9, 2, 9, 9, 3, 9, 9, 9, 2, 0, 1, 0, 1])),
    ];
    for (kind, parts) in [(5, after), (6, around)] {
        for (sets, part) in parts {
            let parts = std::slice::from_ref(&part);
            let expected = Some(2 + sets + 2 * alone + alone);
            let lookups = [lookup(kind, parts), simple.clone()];
            assert_eq!(changes(&lookups), expected, "{kind} {part:?}");
            // The other table has the same with other numbers.
            let lookups = [lookup(kind + 2, parts), simple.clone()];
            assert_eq!(count(&table(&lookups), place, 1000), expected);
            // Behind a place with 32 bits.
            let far = |kind| [words(&[1, kind, 0, 8]), part.clone()].concat();
            let lookups = [lookup(7, &[far(kind)]), simple.clone()];
            assert_eq!(changes(&lookups), expected);
            let lookups = [lookup(9, &[far(kind + 2)]), simple.clone()];
            assert_eq!(count(&table(&lookups), place, 1000), expected);
        }
    }
    // Such a place cannot lead to another one.
    let twice = [words(&[1, 7, 0, 8]), words(&[1, 1, 0, 8])].concat();
    assert_eq!(changes(&[lookup(7, &[twice])]), None);
    // More than 16 bits.
    let mut far = words(&[1, 4, 1, 0]);
    far.resize(65_536, 0);
    far.extend(one_rule(1, &[0], &[7, 1]));
    assert_eq!(changes(&[lookup(7, &[far])]), Some(4));
}

#[test]
fn there_are_so_many_names_at_most() {
    let table = table(&[lookup(1, &vec![words(&[1, 0, 0]); 9])]);
    assert_eq!(count(&table, change, 10), Some(10));
    assert_eq!(count(&table, change, 9), None);
}

/// Each lookup names the next one. The system did not come back from one that names itself.
#[test]
fn rules_lead_to_each_other_so_often_at_most() {
    let names = |lookup_named: usize| lookup(5, &[words(&[3, 0, 1, 0, lookup_named])]);
    let row = |length: usize| -> Vec<Vec<u8>> {
        let row = (1..=length).map(names);
        row.chain([lookup(1, &[])]).collect()
    };
    // Each one counts 2 for itself and its part, and the last one 1.
    let all = |length: usize| (0..=length).map(|it| 2 * it + 1).sum::<usize>();
    assert_eq!(changes(&row(10)), Some(all(10)));
    assert_eq!(changes(&row(11)), None);
    assert_eq!(changes(&[names(0)]), None);
}

#[test]
fn what_is_on_for_a_language_counts() {
    // Two features, with three lookups and with one.
    let features = [
        words(&[2]),
        [words(&[0, 0]), words(&[14])].concat(),
        [words(&[0, 0]), words(&[24])].concat(),
        words(&[0, 3, 0, 0, 0]),
        words(&[0, 1, 0]),
    ]
    .concat();
    // One script with the usual language or none, and one more.
    let of = |usual: usize, always: usize| {
        let usual = if usual == 0 { 0 } else { 10 };
        let script = [
            words(&[usual, 1, 0, 0, 20]),
            words(&[0, always, 2, 0, 1]),
            words(&[0, 0xFFFF, 1, 1]),
        ];
        let scripts = [words(&[1, 0, 0, 8]), script.concat()].concat();
        let head = words(&[1, 0, 10, 10 + scripts.len(), 0]);
        count(&[head, scripts, features.clone()].concat(), change, 1000)
    };
    let second = 1 + (1 + 1);
    assert_eq!(of(0, 0xFFFF), Some(1 + second));
    assert_eq!(of(1, 0xFFFF), Some(1 + (1 + 3) + (1 + 1) + second));
    // The one that is always on has a place of its own.
    assert_eq!(of(1, 0), Some(1 + 2 * (1 + 3) + (1 + 1) + second));
    // Without the one list, the other one is nothing.
    for missing in [4, 6] {
        let mut table = words(&[1, 0, 60_000, 60_000, 0]);
        table[missing..missing + 2].fill(0);
        assert_eq!(count(&table, change, 1000), Some(0));
    }
}

#[test]
fn a_table_that_ends_too_early_is_refused() {
    let table = table(&[lookup(4, &[one_rule(1, &[0], &[7, 1])])]);
    // The rule itself is not looked at.
    let whole = table.len() - 4;
    assert_eq!(count(&table[..whole], change, 1000), Some(4));
    for end in 0..whole {
        assert_eq!(count(&table[..end], change, 1000), None, "{end}");
    }
}

/// With two more of these lookups, the system did not finish three letters in half a minute.
#[test]
fn a_font_with_too_many_rules_is_refused() {
    // Ten lookups that name the next one ten times each, and a last one.
    let ten = |next: usize| {
        let names = [0, next].repeat(10);
        lookup(5, &[words(&[&[3, 0, 10][..], &names].concat())])
    };
    let lookups: Vec<_> = (1..=6).map(ten).chain([lookup(1, &[])]).collect();
    for tag in [b"GSUB", b"GPOS"] {
        let few = with(OURS.to_vec(), tag, 0, &table(&[]));
        assert!(read(&few, "few").is_ok());
        let kinds = if tag == b"GPOS" { 2 } else { 0 };
        let mut many = lookups.clone();
        for lookup in &mut many[..6] {
            lookup[1] += kinds;
        }
        let many = with(OURS.to_vec(), tag, 0, &table(&many));
        assert_eq!(read(&many, "many"), Err(Unreadable));
    }
}

/// Such a part can put other features in the place of the ones that were counted.
#[test]
fn features_for_other_weights_are_gone() {
    for tag in [b"GSUB", b"GPOS"] {
        let font = with(OURS.to_vec(), tag, 2, &[0, 1]);
        let typeface = read(&font, "weights").unwrap();
        let at = place_of(typeface.file(), tag);
        assert_eq!(typeface.file()[at..at + 4], [0, 1, 0, 0]);
    }
}
