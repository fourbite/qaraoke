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

use qaraoke_plugins::{Place, named_in_manifest, script::Mistake, shown};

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

    /// `script` is the name of its file.
    pub fn in_script(mistake: &Mistake, script: &str) -> Self {
        let place = words::place_of_mistake(&shown(script), &mistake.lines, mistake.shape.as_ref());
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

/// The name that `plugin.json` has for the script.
fn script_in(folder: &Path) -> String {
    named_in_manifest(folder, "script").unwrap_or("script".to_owned())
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

/// Writes the package in this folder beside it, with its `id` as the name, and says where it is.
pub fn pack(folder: &Path, language: Language) -> Result<String, String> {
    let made = Made::read(folder);
    let made = made.map_err(|refusal| Found::in_package(&refusal, folder).lines(language))?;
    let written = write_beside(folder, &made);
    let file = written.map_err(|_| (*words::NOT_WRITTEN.of(language)).to_owned())?;
    let said = words::before(words::PACKED, &file.display().to_string().into());
    Ok(said.of(language).clone())
}

/// Inside of the folder, it would be a part of the next one.
fn write_beside(folder: &Path, made: &Made) -> io::Result<PathBuf> {
    let folder = std::path::absolute(folder)?.canonicalize()?;
    let around = folder.parent().ok_or(io::ErrorKind::NotFound)?;
    let name = format!("{}.qaraoke", made.packed.package.about().id);
    let file = PathBuf::from(usual_path(&around.display().to_string())).join(name);
    saving::write(&file, &made.packed.file)?;
    Ok(file)
}

/// Without what Windows writes in front of a whole path, and with the usual start for one on another computer.
fn usual_path(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
    }
}
