//! The files of a package in memory, and what holds for both ways to get them there.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::Value;

use super::{Unfit, text::shown};

pub const MAX_FILES: usize = 200;
/// All files together.
pub const MAX_UNPACKED: usize = 32 * 1024 * 1024;
/// In bytes.
const MAX_NAME: usize = 200;

#[derive(Debug, Default)]
pub struct Files {
    files: BTreeMap<String, Arc<[u8]>>,
    size: usize,
}

impl Files {
    /// How much there is still room for.
    pub fn room(&self) -> usize {
        MAX_UNPACKED - self.size
    }

    pub fn add(&mut self, name: &str, content: Vec<u8>) -> Result<(), Unfit> {
        if content.len() > self.room() {
            return Err(Unfit::TooLarge);
        }
        if self.files.contains_key(name) {
            return Err(Unfit::SameName(shown(name)));
        }
        if self.files.len() == MAX_FILES {
            return Err(Unfit::TooManyFiles);
        }
        self.size += content.len();
        self.files.insert(name.to_owned(), content.into());
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Arc<[u8]>)> {
        self.files.iter()
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(|content| &**content)
    }

    /// The file that the package names here, when it does. `bad` is for something that is no name.
    pub fn named(&self, value: &Value, bad: Unfit) -> Result<Option<Arc<[u8]>>, Unfit> {
        match value {
            Value::Null => Ok(None),
            Value::String(name) => match self.files.get(name) {
                Some(file) => Ok(Some(file.clone())),
                None => Err(Unfit::Missing(shown(name))),
            },
            _ => Err(bad),
        }
    }
}

/// Whether this is a way to a file inside of the package on every system. Nothing is written there, but a name that leads
/// out of it is never an accident.
pub fn check_name(name: &str) -> Result<(), Unfit> {
    let is_bad = |letter: char| letter.is_control() || matches!(letter, '\\' | ':');
    let is_step = |step: &str| !matches!(step, "" | "." | "..");
    if name.len() <= MAX_NAME && !name.contains(is_bad) && name.split('/').all(is_step) {
        Ok(())
    } else {
        Err(Unfit::BadName(shown(name)))
    }
}
