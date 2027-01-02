//! `qaraoke --check`: all that is known about a package without a window.

use std::{fmt::Write, path::Path};

use qaraoke_plugins::{
    DrawsOn, gray_of,
    script::{self, Checked, Clock, Limit, Measured, Song, Used, words::Unknown},
};

use super::{Found, script_in};
use crate::{
    demo,
    language::Language,
    plugins::{MOST_PICTURES, MOST_PIXELS, Made},
    scripts, theme, words,
};

/// Plays the demo song to the package in this folder, and says how far it is from each limit. An error when something does not
/// fit.
pub fn check(folder: &Path, clock: &Clock, language: Language) -> Result<String, String> {
    check_with(&test_song(), folder, clock, language)
}

/// The same with another song. Tests have a short one.
pub(super) fn check_with(
    song: &Song,
    folder: &Path,
    clock: &Clock,
    language: Language,
) -> Result<String, String> {
    let made = Made::read(folder);
    let made = made.map_err(|refusal| Found::in_package(&refusal, folder).lines(language))?;
    let mut report = Report {
        text: String::new(),
        language,
        fits: true,
    };
    report.add_about(&made);
    report.add_used(&made.packed.used);
    report.add_unknown(&made.packed.unknown);
    if let Some(script) = &made.script {
        report.add_used(&used_by_images(script));
        report.add_script(song, script, folder, clock);
    }
    report.end()
}

fn used_by_images(script: &scripts::Ready) -> [Used; 2] {
    let pixels = script.images.iter().map(|images| {
        let size = images.drawn.first().map(|image| image.size(0));
        size.map_or(0, |size| i64::from(size.width.0) * i64::from(size.height.0))
    });
    let pixels: i64 = pixels.sum();
    [
        Used::new(
            Limit::Images,
            script.images.len() as f32,
            MOST_PICTURES as f32,
        ),
        Used::new(Limit::Pixels, pixels as f32 / 1e6, MOST_PIXELS as f32 / 1e6),
    ]
}

/// Nobody sees a place that is darkened by less.
const SEEN: f32 = 0.05;

struct Report {
    text: String,
    language: Language,
    fits: bool,
}

impl Report {
    fn add_line(&mut self, line: &str) {
        let _ = writeln!(self.text, "{line}");
    }

    fn add_about(&mut self, made: &Made) {
        let about = made.packed.package.about();
        let name = words::line(&about.name);
        let name = name.of(self.language);
        self.add_line(&format!("{name} {}, {}", about.version, about.by));
    }

    /// The numbers stand first, because nobody knows how wide a terminal writes Thai.
    fn add_used(&mut self, all: &[Used]) {
        for one in all {
            let mark = if one.fits() { ' ' } else { '!' };
            let part = one.used / one.most * 100.;
            let what = words::limit(one.limit);
            let what = what.of(self.language);
            let [used, most] = [one.used, one.most].map(short);
            self.add_line(&format!(
                "{mark} {used:>7} / {most:<6} {part:>4.0}%  {what}"
            ));
            self.fits &= one.fits();
        }
    }

    fn add_unknown(&mut self, all: &[Unknown]) {
        for unknown in all {
            let said = words::nobody_knows(unknown);
            self.add_line(said.of(self.language));
        }
    }

    fn add_script(&mut self, song: &Song, script: &scripts::Ready, folder: &Path, clock: &Clock) {
        let bearable = theme::brightest_behind_text();
        let images = script.images.iter().map(|images| images.looked_at.clone());
        let checked = Checked {
            source: script.source.clone(),
            images: images.collect(),
            has_lyrics: script.on == DrawsOn::Stage,
            settings: script.settings.clone(),
            bearable,
            below: [gray_of(bearable); 3],
        };
        match script::check(&checked, song, clock) {
            Ok(measured) => self.add_measured(&measured),
            Err(failed) => {
                let found = Found::in_script(&failed.mistake, &script_in(folder));
                self.add_line(&found.lines(self.language));
                if let Some(event) = failed.at {
                    let moment = words::moment_of_mistake(event.at, &event.what);
                    self.add_line(&format!("  {}", moment.of(self.language)));
                }
                self.fits = false;
            }
        }
    }

    fn add_measured(&mut self, measured: &Measured) {
        self.add_used(&measured.used);
        self.add_unknown(&measured.unknown);
        if measured.shade >= SEEN {
            let darkened = words::darkened(measured.shade);
            self.add_line(darkened.of(self.language));
        }
        if !measured.held.is_empty() {
            let flashes = words::flashes(&measured.held);
            self.add_line(flashes.of(self.language));
            self.fits = false;
        }
    }

    fn end(mut self) -> Result<String, String> {
        let end = if self.fits {
            words::ALL_FITS
        } else {
            words::DOES_NOT_FIT
        };
        self.text += end.of(self.language);
        if self.fits {
            Ok(self.text)
        } else {
            Err(self.text)
        }
    }
}

/// With a point only where it says something.
pub(super) fn short(number: f32) -> String {
    match number {
        0.0..10. if number.fract() > 0. => format!("{number:.1}"),
        _ => format!("{number:.0}"),
    }
}

/// The song that comes with the app, so that everybody checks with the same one.
fn test_song() -> Song {
    let song = demo::song();
    Song {
        title: song.title,
        lyrics: song.lyrics,
        music: song.music,
    }
}
