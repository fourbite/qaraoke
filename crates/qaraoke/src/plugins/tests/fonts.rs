//! The typeface of a look in the hands of the system.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use fastrand::Rng;
use qaraoke_plugins::Typeface;
use skrifa::GlyphId;

use crate::{off_screen::OffScreenApp, theme};

type Letters = BTreeMap<char, GlyphId>;

#[path = "../../../../qaraoke-plugins/src/typeface/made.rs"]
mod made;
#[path = "../../../../qaraoke-plugins/src/typeface/written.rs"]
mod written;

pub use made::{boxes, curves};

pub fn read(file: &[u8], name: &str) -> Typeface {
    Typeface::read(file, name, theme::FONT_FILE).unwrap()
}

#[test]
fn the_other_kind_of_font_goes_the_same_way() {
    let app = OffScreenApp::new();
    let typeface = read(&curves(), "curves");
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

/// Damaged fonts that are taken go to the system, as in the app. None may end the process.
#[test]
fn random_typefaces_end_nothing() {
    let app = OffScreenApp::new();
    let start = Instant::now();
    let (mut taken, mut case) = (0, 0);
    while start.elapsed() < Duration::from_secs(2) {
        let mut random = Rng::with_seed(case);
        let mut file = boxes();
        for _ in 0..random.usize(1..4) {
            let at = random.usize(..file.len());
            file[at] = random.u8(..);
        }
        case += 1;
        let Ok(typeface) = Typeface::read(&file, &format!("random-{case}"), theme::FONT_FILE)
        else {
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
