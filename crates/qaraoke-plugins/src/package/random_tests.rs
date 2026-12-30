//! Broken packages made at random. An error is fine, a panic, a hang or too much memory is not.

use super::{
    Package,
    tests::{MANIFEST_TEXT, packed, whole, zip},
};
use crate::random_tests::{damage, run};

#[test]
fn random_zips_never_panic() {
    let (cases, good) = run(|mut random| {
        let mut zip = zip(&whole());
        damage(&mut zip, &mut random);
        Package::from_zip(&zip).is_ok()
    });
    assert!(good > cases / 20, "only {good} packages in {cases} cases");
}

/// What is said is damaged before it is packed, so that the zip is always right.
#[test]
fn random_texts_never_panic() {
    let (cases, good) = run(|mut random| {
        let mut files = whole();
        let file = random.usize(..2);
        damage(&mut files[file].content, &mut random);
        Package::from_zip(&zip(&files)).is_ok()
    });
    assert!(good > cases / 20, "only {good} packages in {cases} cases");
}

#[test]
fn a_package_that_is_cut_off_is_refused() {
    let whole = zip(&whole());
    for length in 0..whole.len() {
        assert!(Package::from_zip(&whole[..length]).is_err(), "{length}");
    }
}

#[test]
fn a_text_with_lists_in_lists_is_refused() {
    let deep = format!(r#"{{"api": {}"#, "[".repeat(50_000));
    for text in [
        deep.as_str(),
        &MANIFEST_TEXT.replace('1', &"[".repeat(9000)),
    ] {
        let zip = zip(&[packed("plugin.json", text.as_bytes())]);
        assert!(Package::from_zip(&zip).is_err());
    }
}
