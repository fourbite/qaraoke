//! Where in its folder something is that keeps a package from being taken, for the one who makes it.

use std::{fs, path::Path};

use serde_json::Value;

use super::{MANIFEST, Unfit};

/// A file of a package, and a line in it, from 1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub line: Option<u32>,
    /// What is wrong with the JSON there, as the one who read it says it.
    pub error: Option<String>,
}

impl Place {
    /// Where the file that `plugin.json` names in this field has one of its own fields, such as `colors.text`.
    pub fn in_file_of(folder: &Path, field: &str, part: &str) -> Self {
        let manifest = json_in(folder, MANIFEST);
        let file = manifest.and_then(|manifest| Some(manifest[field].as_str()?.to_owned()));
        match file {
            // The name of a field is known once, and the last part of it is the one that stands in the file.
            Some(file) => Self::in_json(folder, &file, part.rsplit('.').next().unwrap_or(part)),
            None => Self::in_json(folder, MANIFEST, field),
        }
    }

    /// Without a name, it is where the file is no JSON.
    fn in_json(folder: &Path, file: &str, name: &str) -> Self {
        let text = text_in(folder, file);
        let error = serde_json::from_str::<Value>(&text).err();
        let error = error.filter(|_| name.is_empty());
        let line = line_with(&text, name).filter(|_| !name.is_empty());
        Self {
            file: file.to_owned(),
            line: error.as_ref().map(|error| error.line() as u32).or(line),
            error: error.map(|error| error.to_string()),
        }
    }
}

impl Unfit {
    /// `None` when it is about the folder as a whole.
    pub fn place(&self, folder: &Path) -> Option<Place> {
        let manifest = |part| Some(Place::in_json(folder, MANIFEST, part));
        match self {
            Self::BadManifest(part) => manifest(part),
            Self::BadId => manifest("id"),
            Self::OtherApi(_) => manifest("api"),
            Self::BadLook(part) => Some(Place::in_file_of(folder, "look", part)),
            Self::BadScript => manifest("script"),
            Self::Missing(name) => Some(named(folder, name)),
            Self::BadName(name) | Self::NoFile(name) | Self::SameName(name) => Some(Place {
                file: name.clone(),
                ..Place::default()
            }),
            Self::TooLarge
            | Self::TooManyFiles
            | Self::BrokenZip
            | Self::Unreadable
            | Self::NoManifest
            | Self::Empty => None,
        }
    }
}

/// Where a file is named that is not there: in `plugin.json`, or else in the look.
fn named(folder: &Path, name: &str) -> Place {
    let manifest = Place::in_json(folder, MANIFEST, name);
    if manifest.line.is_some() {
        return manifest;
    }
    let look = Place::in_file_of(folder, "look", "");
    Place {
        line: line_with(&text_in(folder, &look.file), name),
        ..look
    }
}

fn text_in(folder: &Path, file: &str) -> String {
    fs::read_to_string(folder.join(file)).unwrap_or_default()
}

fn json_in(folder: &Path, file: &str) -> Option<Value> {
    serde_json::from_str(&text_in(folder, file)).ok()
}

/// The first line with this in quotation marks.
fn line_with(text: &str, name: &str) -> Option<u32> {
    let quoted = format!("\"{name}\"");
    let mut lines = (1..).zip(text.lines());
    lines.find_map(|(number, line)| line.contains(&quoted).then_some(number))
}
