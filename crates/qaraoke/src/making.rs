//! For somebody who makes a package: what is wrong with it, a check without a window, and the file to give to others.
//! `trying.rs` shows it while it is made. docs/plugins.md says how that looks from outside.

mod check;
#[cfg(test)]
mod tests;
mod trying;

use std::{
    io,
    path::{Path, PathBuf},
};

use qaraoke_plugins::{Place, Unfit, script::Mistake};
use serde_json::Value;

pub use check::check;
#[cfg(test)]
pub(crate) use trying::LONGEST_WAIT;
pub use trying::{Try, Trying};

use crate::{
    language::Language,
    plugins::{Made, Refusal},
    saving,
    words::{self, Text},
};

/// Something that is wrong: what, where, and how to put it right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub what: Text<String>,
    pub place: Option<Text<String>>,
    pub help: Option<Text>,
}

impl Found {
    /// Why this folder is not taken.
    pub fn in_package(refusal: &Refusal, folder: &Path) -> Self {
        let mut what = words::what_is_wrong(refusal);
        let place = place_of(refusal, folder);
        if let Some(error) = place.as_ref().and_then(|place| place.error.as_ref()) {
            what.thai += &format!(": {error}");
            what.english += &format!(": {error}");
        }
        let place = place.map(|place| {
            let line = place.line.into_iter().collect::<Vec<_>>();
            words::place_of_mistake(&place.file, &line, None)
        });
        Self {
            what,
            place,
            help: words::help_with(refusal),
        }
    }

    pub fn in_script(mistake: &Mistake, folder: &Path) -> Self {
        let script = script_of(folder);
        let place = words::place_of_mistake(&script, &mistake.lines, mistake.shape.as_ref());
        Self {
            what: words::what_went_wrong(&mistake.miss),
            place: Some(place),
            help: Some(words::help_with_script(&mistake.miss)),
        }
    }

    /// Each on a line of its own, for a terminal.
    pub fn lines(&self, language: Language) -> String {
        let mut lines = vec![self.what.of(language).as_str()];
        lines.extend(self.place.iter().map(|place| place.of(language).as_str()));
        lines.extend(self.help.iter().map(|help| *help.of(language)));
        lines.join("\n  ")
    }
}

fn place_of(refusal: &Refusal, folder: &Path) -> Option<Place> {
    let in_look = |part: &str| Some(Place::in_file_of(folder, "look", part));
    match refusal {
        Refusal::Package(unfit) => unfit.place(folder),
        // These are the names in the file of the look.
        Refusal::TooClose([one, _]) => in_look(&format!("{one:?}").to_lowercase()),
        Refusal::Typeface => in_look("typeface"),
        Refusal::Background(_) => in_look("background"),
        Refusal::Sound(name) => in_look(name),
        Refusal::Words(name) => in_look(name),
        Refusal::Picture(name, _) => Some(Place {
            file: name.clone(),
            ..Place::default()
        }),
        _ => None,
    }
}

/// The name that `plugin.json` has for the script.
fn script_of(folder: &Path) -> String {
    let manifest = std::fs::read(folder.join("plugin.json")).unwrap_or_default();
    let manifest: Value = serde_json::from_slice(&manifest).unwrap_or_default();
    manifest["script"].as_str().unwrap_or("script").to_owned()
}

/// Writes the package in this folder beside it, with its `id` as the name, and says where it is.
pub fn pack(folder: &Path, language: Language) -> Result<String, String> {
    let made = Made::read(folder);
    let made = made.map_err(|refusal| Found::in_package(&refusal, folder).lines(language))?;
    let written = write_beside(folder, &made);
    let file = written.map_err(|_| (*words::NOT_WRITTEN.of(language)).to_owned())?;
    let said = words::packed(&file.display().to_string());
    Ok(said.of(language).clone())
}

/// Inside of the folder, it would be a part of the next one.
fn write_beside(folder: &Path, made: &Made) -> io::Result<PathBuf> {
    let folder = std::path::absolute(folder)?.canonicalize()?;
    let around = folder.parent().ok_or(io::ErrorKind::NotFound)?;
    let name = format!("{}.qaraoke", made.packed.package.about().id);
    // Without what Windows writes in front of a whole path.
    let file = PathBuf::from(around.display().to_string().trim_start_matches(r"\\?\")).join(name);
    saving::write(&file, &made.packed.file)?;
    Ok(file)
}
