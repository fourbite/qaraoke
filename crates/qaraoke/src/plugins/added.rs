//! The plugins that somebody added. The folder with our copies is the list of them, so no other list can say something
//! else.

use std::{
    cmp::Reverse,
    fs, io,
    path::{Path, PathBuf},
};

use qaraoke_plugins::{
    About, DrawsOn, Package, PackageAbout, Plugin, Question, Use, hash_of, is_hash,
};

use crate::{
    host::plugins::copy as copy_of_reader,
    words::{self, Text},
};

/// The end of the name of our copy of a package.
const PACKAGE: &str = "qaraoke";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    /// Of its file.
    pub hash: String,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Package {
        about: PackageAbout,
        has_look: bool,
        /// Where its script draws, when it has one.
        place: Option<DrawsOn>,
    },
    /// Reads another kind of song files.
    Reader(About),
    /// Our copy with this ending is not the file that it was, so nobody knows any more what it is.
    Damaged(String),
}

impl Added {
    pub fn of_package(package: &Package, hash: String) -> Self {
        let what = What::Package {
            about: package.about().clone(),
            has_look: package.look().is_some(),
            place: package.drawing().map(|drawing| drawing.on),
        };
        Self { hash, what }
    }

    /// What there is in the folder, by name, with the latest file of the same name first. An error says nothing about that. Before
    /// the first plugin there is no folder.
    pub fn all(folder: &Path) -> io::Result<Vec<Self>> {
        let files = match fs::read_dir(folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            files => files?.collect::<io::Result<Vec<_>>>()?,
        };
        let all = files.iter().filter_map(|file| Self::read(&file.path()));
        let mut all: Vec<_> = all.collect();
        all.sort_by_cached_key(|one| {
            let name = one.name().english.to_lowercase();
            (name, Reverse(one.version().to_owned()), one.hash.clone())
        });
        Ok(all)
    }

    /// Gives `None` for a file that is none of our copies, such as one that was not written to its end.
    fn read(copy: &Path) -> Option<Self> {
        let hash = copy.file_stem()?.to_str().filter(|name| is_hash(name))?;
        let ending = copy.extension()?.to_str()?;
        let what = match ending {
            PACKAGE => read_package(copy, hash),
            "wasm" => read_reader(copy, hash),
            _ => return None,
        };
        Some(Self {
            hash: hash.to_owned(),
            what: what.unwrap_or_else(|| What::Damaged(ending.to_owned())),
        })
    }

    pub fn copy(&self, folder: &Path) -> PathBuf {
        match &self.what {
            What::Package { .. } => copy_of_package(folder, &self.hash),
            What::Reader(_) => copy_of_reader(folder, &self.hash),
            What::Damaged(ending) => folder.join(&self.hash).with_extension(ending),
        }
    }

    pub fn package(&self) -> Option<&PackageAbout> {
        match &self.what {
            What::Package { about, .. } => Some(about),
            _ => None,
        }
    }

    /// Where its script draws.
    pub fn place(&self) -> Option<DrawsOn> {
        match self.what {
            What::Package { place, .. } => place,
            _ => None,
        }
    }

    pub fn has_look(&self) -> bool {
        matches!(self.what, What::Package { has_look: true, .. })
    }

    pub fn reader(&self) -> Option<&About> {
        let What::Reader(about) = &self.what else {
            return None;
        };
        Some(about)
    }

    pub fn is_damaged(&self) -> bool {
        matches!(self.what, What::Damaged(_))
    }

    pub fn name(&self) -> Text<String> {
        match &self.what {
            What::Package { about, .. } => words::line(&about.name),
            What::Reader(about) => about.name.clone().into(),
            What::Damaged(_) => words::DAMAGED_PLUGIN.into(),
        }
    }

    /// Its version, and who made it. Nobody knows these of a damaged one.
    pub fn facts(&self) -> [&str; 2] {
        match &self.what {
            What::Package { about, .. } => [&about.version, &about.by],
            What::Reader(about) => [&about.version, &about.by],
            What::Damaged(_) => [""; 2],
        }
    }

    pub fn version(&self) -> &str {
        self.facts()[0]
    }

    pub fn maker(&self) -> &str {
        self.facts()[1]
    }

    /// The endings that both of them read.
    pub fn shares(&self, other: &Self) -> Vec<String> {
        let opens = |one: &Self| one.reader().map_or(Vec::new(), |about| about.opens.clone());
        let theirs = opens(other);
        let mut both = opens(self);
        both.retain(|ending| theirs.contains(ending));
        both
    }

    pub fn uses(&self) -> &[Use] {
        self.package().map_or(&[], |about| &about.uses)
    }

    pub fn questions(&self) -> &[Question] {
        self.package().map_or(&[], |about| &about.questions)
    }

    /// Whether this is another version of that one. A reader has no name for computers, so it is the same when it has the
    /// same name and is from the same person.
    pub fn is_version_of(&self, other: &Self) -> bool {
        self.hash != other.hash
            && match (&self.what, &other.what) {
                (What::Package { about: one, .. }, What::Package { about: other, .. }) => {
                    one.id == other.id
                }
                (What::Reader(one), What::Reader(other)) => {
                    (&one.name, &one.by) == (&other.name, &other.by)
                }
                _ => false,
            }
    }
}

pub fn copy_of_package(folder: &Path, hash: &str) -> PathBuf {
    folder.join(hash).with_extension(PACKAGE)
}

fn read_package(copy: &Path, hash: &str) -> Option<What> {
    let file = Package::read_file(copy).ok()?;
    let is_right = hash_of(&file) == hash;
    let package = is_right.then(|| Package::from_zip(&file).ok()).flatten()?;
    Some(Added::of_package(&package, hash.to_owned()).what)
}

fn read_reader(copy: &Path, hash: &str) -> Option<What> {
    let file = Plugin::read_file(copy).ok()?;
    let is_right = hash_of(&file) == hash;
    let about = is_right.then(|| Plugin::about_in(&file).ok()).flatten()?;
    Some(What::Reader(about))
}
