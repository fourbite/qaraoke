//! Writes a package as a `.qaraoke` file. The same files give the same bytes on every system: they are in the order of their
//! names, and nothing says when or where it was made.

use std::{io::Write, path::Path};

use flate2::{Compression, Crc, write::DeflateEncoder};

use super::{
    MANIFEST, Package, Unfit,
    drawing::MAX_SCRIPT,
    files::{Files, MAX_FILES, MAX_UNPACKED},
    folder, json,
    words::{self, unknown},
    zip,
};
use crate::script::{KB, Limit, MB, Used, words::Unknown};

/// A package that is ready to be given to somebody.
#[derive(Debug)]
pub struct Packed {
    pub package: Package,
    /// The content of the `.qaraoke` file.
    pub file: Vec<u8>,
    /// How far it is from each limit of a package.
    pub used: Vec<Used>,
    /// Fields that nobody reads, in `plugin.json` and in the look.
    pub unknown: Vec<Unknown>,
}

impl Packed {
    /// Takes the folder that somebody makes a package in. What comes out goes through all that a file from somebody else does.
    pub fn from_folder(folder: &Path) -> Result<Self, Unfit> {
        let files = folder::read(folder)?;
        let file = pack(&files);
        let package = Package::from_zip(&file)?;
        Ok(Self {
            used: used(&package, &files, &file),
            unknown: unknown_in(&files),
            package,
            file,
        })
    }
}

fn used(package: &Package, files: &Files, file: &[u8]) -> Vec<Used> {
    let unpacked: usize = files.iter().map(|(_, content)| content.len()).sum();
    let size = |limit, used: usize, most: usize, unit: f32| {
        Used::new(limit, used as f32 / unit, most as f32 / unit)
    };
    let mut all = vec![
        size(Limit::Files, files.iter().count(), MAX_FILES, 1.),
        size(Limit::Packed, file.len(), zip::MAX_FILE, MB),
        size(Limit::Unpacked, unpacked, MAX_UNPACKED, MB),
    ];
    let script = package.drawing().map(|drawing| drawing.script.len());
    all.extend(script.map(|script| size(Limit::Script, script, MAX_SCRIPT, KB)));
    all
}

fn unknown_in(files: &Files) -> Vec<Unknown> {
    let read = |name: &str| files.get(name).and_then(json).unwrap_or_default();
    let manifest = read(MANIFEST);
    let look = read(manifest["look"].as_str().unwrap_or_default());
    [
        unknown(&manifest, words::MANIFEST),
        unknown(&look, words::LOOK),
    ]
    .concat()
}

/// The first day that a zip can name: the month and the day, and no year after 1980.
const DAY: u16 = 0b0010_0001;
/// Version 2.0 of the format, which is the one with folders and deflated files.
const VERSION: u16 = 20;

fn pack(files: &Files) -> Vec<u8> {
    let (mut file, mut list) = (Vec::new(), Vec::new());
    let mut count: u16 = 0;
    for (name, content) in files.iter() {
        let start = file.len() as u32;
        let deflated = deflate(content);
        let (method, packed) = if deflated.len() < content.len() {
            (zip::DEFLATED, &deflated[..])
        } else {
            (zip::STORED, &content[..])
        };
        let mut checksum = Crc::new();
        checksum.update(content);
        let time = 0;
        let shorts = [VERSION, zip::UTF_8, method, time, DAY].map(u16::to_le_bytes);
        let sizes = [checksum.sum(), packed.len() as u32, content.len() as u32];
        let about = [
            &shorts.concat()[..],
            &sizes.map(u32::to_le_bytes).concat(),
            &(name.len() as u16).to_le_bytes(),
            // No extras.
            &[0; 2],
        ]
        .concat();
        file.extend([zip::LOCAL, &about, name.as_bytes(), packed].concat());
        // No comment, one part, and nothing about the rights of the file.
        let place = [&[0; 10][..], &start.to_le_bytes()].concat();
        let made_by = VERSION.to_le_bytes();
        list.extend([zip::LISTED, &made_by, &about, &place, name.as_bytes()].concat());
        count += 1;
    }
    let (start, size) = (file.len() as u32, list.len() as u32);
    file.extend(list);
    file.extend([zip::END, &[0; 4]].concat());
    file.extend([count, count].map(u16::to_le_bytes).concat());
    file.extend([size, start].map(u32::to_le_bytes).concat());
    file.extend([0; 2]);
    file
}

fn deflate(content: &[u8]) -> Vec<u8> {
    let mut packed = DeflateEncoder::new(Vec::new(), Compression::best());
    // untested: memory takes everything
    let written = packed.write_all(content).and_then(|()| packed.finish());
    written.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash_of;

    fn files(all: &[(&str, &[u8])]) -> Files {
        let mut files = Files::default();
        for (name, content) in all {
            files.add(name, content.to_vec()).unwrap();
        }
        files
    }

    #[test]
    fn what_is_packed_comes_out_again() {
        let long = b"la la ".repeat(20_000);
        let all = files(&[("b/ก.txt", b"x"), ("a.js", &long), ("empty", b"")]);
        let packed = pack(&all);
        // The long one is made smaller, and a short one is not made larger.
        assert!(packed.len() < 2000, "{}", packed.len());
        let out = zip::unpack(&packed).unwrap();
        let list = |files: &Files| -> Vec<_> {
            let all = files.iter();
            all.map(|(name, content)| (name.clone(), content.to_vec()))
                .collect()
        };
        assert_eq!(list(&out), list(&all));
    }

    #[test]
    fn what_gets_no_smaller_stays_as_it_is() {
        let as_large = |count: usize| {
            let content = [&b"abcdefgh"[..], &b"a".repeat(count)].concat();
            (deflate(&content).len() == content.len()).then_some(content)
        };
        let content = (0..99).find_map(as_large).unwrap();
        let packed = pack(&files(&[("a", &content)]));
        let method = u16::from_le_bytes([packed[8], packed[9]]);
        assert_eq!(method, zip::STORED);
    }

    /// On every system, and with every version of what packs it. When another version of it gives other bytes, this number
    /// changes with it.
    #[test]
    fn the_same_files_give_the_same_bytes() {
        let all: [(&str, &[u8]); 3] = [
            ("script.js", &b"function hear() {}\n".repeat(50)),
            ("plugin.json", b"{}"),
            ("images/moon.png", &[7; 300]),
        ];
        let one = pack(&files(&all));
        let other = pack(&files(&[all[2], all[0], all[1]]));
        assert_eq!(one, other);
        assert_eq!(
            hash_of(&one),
            "b04867ac6a9f7b77184f51179525ca41a1f8cc0dfc0dc772a4d763d7a382cc3d"
        );
    }
}
