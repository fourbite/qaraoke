//! A package: a look, a script or both, as a `.qaraoke` file or as the folder that it is made from. docs/plugins.md
//! says what is in one.
//!
//! Nothing of it is ever written to the disk. Its files are only in memory, so no name in it can lead anywhere.

mod drawing;
mod files;
mod folder;
mod hash;
mod look;
mod pack;
mod place;
mod questions;
mod text;
mod uses;
pub mod words;
mod zip;

#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde_json::Value;

use crate::api::API;
pub use drawing::{Drawing, DrawsOn};
use files::Files;
pub use folder::{Stamp, stamps};
pub use hash::{hash_of, is_hash};
pub use look::{Color, Look, LookColors, Sounds};
pub use pack::Packed;
pub use place::{Place, named_in_manifest};
pub use questions::{Kind, MOST_IN_ANSWER, Question, answer_of};
pub use text::line;
pub use text::{Line, MOST_IN_WORDS, is_hidden, shown};
pub use uses::Use;

const MANIFEST: &str = "plugin.json";
/// A `.json` of many empty lists takes far more memory than it has bytes.
const MAX_JSON: usize = 64 * 1024;

/// Why a package is not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// It has more than 16 MB, or more than 32 MB unpacked.
    TooLarge,
    /// It has more than 200 files.
    TooManyFiles,
    /// It is no zip, its end is missing, or it says something about itself that is not so.
    BrokenZip,
    /// The disk does not give it.
    Unreadable,
    /// This name leads out of the package, or into none.
    BadName(String),
    /// This is a link, or something else that is neither a file nor a folder.
    NoFile(String),
    SameName(String),
    /// It has no `plugin.json`.
    NoManifest,
    /// This part of `plugin.json` is missing or cannot be read. Without a name it is all of it.
    BadManifest(&'static str),
    OtherApi(u64),
    BadId,
    /// It has neither a look nor a script.
    Empty,
    /// This part of the look is missing or cannot be read. Without a name it is all of it.
    BadLook(&'static str),
    /// The script is no text, or has more than 512 KB.
    BadScript,
    /// It names this file and does not have it.
    Missing(String),
}

/// What a package says about itself. The texts are plain and on one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageAbout {
    /// Another package with the same one is another version of it.
    pub id: String,
    pub name: Line,
    pub about: Line,
    pub version: String,
    pub by: String,
    pub license: String,
    pub page: Option<String>,
    /// What it may use, after a yes for each.
    pub uses: Vec<Use>,
    pub questions: Vec<Question>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    about: PackageAbout,
    look: Option<Look>,
    drawing: Option<Drawing>,
}

impl Package {
    /// The content of a `.qaraoke` file. One that is too large is not read to its end.
    pub fn read_file(file: &Path) -> Result<Vec<u8>, Unfit> {
        let content = folder::content(file, zip::MAX_FILE)?;
        if content.len() > zip::MAX_FILE {
            return Err(Unfit::TooLarge);
        }
        Ok(content)
    }

    /// Takes the content of a `.qaraoke` file.
    pub fn from_zip(file: &[u8]) -> Result<Self, Unfit> {
        Self::new(&zip::unpack(file)?)
    }

    /// Takes a folder with the same files, while somebody makes a package.
    pub fn from_folder(folder: &Path) -> Result<Self, Unfit> {
        Self::new(&folder::read(folder)?)
    }

    fn new(files: &Files) -> Result<Self, Unfit> {
        let manifest = manifest(files)?;
        let about = PackageAbout::read(&manifest)?;
        let file = |field| files.named(&manifest[field], Unfit::BadManifest(field));
        let (look, script) = (file("look")?, file("script")?);
        if look.is_none() && script.is_none() {
            return Err(Unfit::Empty);
        }
        let look = look.map(|look| Look::read(&look, files)).transpose()?;
        let background = look.as_ref().and_then(|look| look.background.as_ref());
        let read = |script: std::sync::Arc<[u8]>| {
            Drawing::read(&script, &manifest["place"], files, background)
        };
        let drawing = script.map(read).transpose()?;
        Ok(Self {
            about,
            look,
            drawing,
        })
    }

    pub fn about(&self) -> &PackageAbout {
        &self.about
    }

    pub fn look(&self) -> Option<&Look> {
        self.look.as_ref()
    }

    pub fn has_script(&self) -> bool {
        self.drawing.is_some()
    }

    /// What its script is made of.
    pub fn drawing(&self) -> Option<&Drawing> {
        self.drawing.as_ref()
    }
}

fn manifest(files: &Files) -> Result<Value, Unfit> {
    let manifest = files.get(MANIFEST).ok_or(Unfit::NoManifest)?;
    let manifest = json(manifest).ok_or(Unfit::BadManifest(""))?;
    // This comes first, because the rest can be different in another one.
    match manifest["api"].as_u64() {
        Some(API) => Ok(manifest),
        Some(other) => Err(Unfit::OtherApi(other)),
        None => Err(Unfit::BadManifest("api")),
    }
}

impl PackageAbout {
    fn read(manifest: &Value) -> Result<Self, Unfit> {
        let bad = Unfit::BadManifest;
        let text = |field| {
            let text = manifest[field].as_str();
            let text = text.and_then(|text| line(text, words::most_in(field)));
            text.ok_or(bad(field))
        };
        let both = |field| Line::read(&manifest[field], words::most_in(field)).ok_or(bad(field));
        let (uses, questions) = asks(manifest)?;
        let page = (!manifest["page"].is_null()).then(|| text("page"));
        Ok(Self {
            id: id(&manifest["id"])?,
            name: both("name")?,
            about: both("about")?,
            version: text("version")?,
            by: text("by")?,
            license: text("license")?,
            page: page.transpose()?,
            uses,
            questions,
        })
    }
}

/// What needs a word from the person who uses it.
fn asks(manifest: &Value) -> Result<(Vec<Use>, Vec<Question>), Unfit> {
    let uses = Use::read(&manifest["uses"])?;
    Ok((uses, Question::read_all(&manifest["settings"])?))
}

fn id(value: &Value) -> Result<String, Unfit> {
    let id = value.as_str().ok_or(Unfit::BadManifest("id"))?;
    if is_id(id, 3) {
        Ok(id.to_owned())
    } else {
        Err(Unfit::BadId)
    }
}

fn is_id(id: &str, least: usize) -> bool {
    let fits = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    (least..=40).contains(&id.len()) && id.bytes().all(fits)
}

fn json(file: &[u8]) -> Option<Value> {
    if file.len() > MAX_JSON {
        return None;
    }
    let value: Value = serde_json::from_slice(file).ok()?;
    value.is_object().then_some(value)
}
