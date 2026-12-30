//! Reads a zip file into memory. Only what a package needs: files that are stored or deflated, in one part, without a
//! password and without ZIP64, which is for files that are far larger. Written after APPNOTE.TXT 6.3.10 of PKWARE.
//!
//! A zip says most things twice, in front of each file and in a list at its end. Programs that believe different ones see
//! different files, so here both have to say the same.

use std::{io::Read, ops::Range};

use flate2::{Crc, read::DeflateDecoder};

use super::{
    Unfit,
    files::{Files, check_name},
};

pub const MAX_FILE: usize = 16 * 1024 * 1024;

const END: &[u8] = b"PK\x05\x06";
const END_SIZE: usize = 22;
const LISTED: &[u8] = b"PK\x01\x02";
const LISTED_SIZE: usize = 46;
const LOCAL: &[u8] = b"PK\x03\x04";
const LOCAL_SIZE: usize = 30;

const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// The sizes come after the file, and not in front of it.
const SIZES_AFTER: u16 = 1 << 3;
/// How well it is packed, that the sizes come after it, and that its name is UTF-8. All others are for kinds of files that
/// are not read here, such as one with a password.
const KNOWN_FLAGS: u16 = 0b110 | SIZES_AFTER | 1 << 11;

pub fn unpack(zip: &[u8]) -> Result<Files, Unfit> {
    if zip.len() > MAX_FILE {
        return Err(Unfit::TooLarge);
    }
    let list = find_list(zip).ok_or(Unfit::BrokenZip)?;
    let mut entries = Bytes(&zip[list.clone()]);
    let mut files = Files::default();
    let mut places = Vec::new();
    while !entries.0.is_empty() {
        let entry = Entry::read(&mut entries).ok_or(Unfit::BrokenZip)?;
        let place = entry.place(&zip[..list.start]).ok_or(Unfit::BrokenZip)?;
        if let Some(name) = entry.file_name()? {
            let content = entry.unpack(&zip[place.content.clone()], files.room())?;
            files.add(name, content)?;
        }
        places.push(place.start..place.content.end);
    }
    // Files that share their bytes are how a small zip becomes a huge one.
    places.sort_by_key(|place| place.start);
    if places.windows(2).any(|two| two[0].end > two[1].start) {
        return Err(Unfit::BrokenZip);
    }
    Ok(files)
}

/// Where the list of the files is. The end of the zip says so, and can have a comment of any text behind it.
fn find_list(zip: &[u8]) -> Option<Range<usize>> {
    let last = zip.len().checked_sub(END_SIZE)?;
    let first = last.saturating_sub(u16::MAX.into());
    // Only the last one that reaches to the end. Trying them all could take very long.
    let (at, mut end) = (first..=last).rev().find_map(|at| {
        let end = Bytes(zip[at..].strip_prefix(END)?);
        let comment = Bytes(&end.0[END_SIZE - END.len() - 2..]).u16()?;
        (at + END_SIZE + usize::from(comment) == zip.len()).then_some((at, end))
    })?;
    let parts = [end.u16()?, end.u16()?];
    let counts = [end.u16()?, end.u16()?];
    let (size, start) = (end.size()?, end.size()?);
    let list = start..start.checked_add(size)?;
    let is_whole = parts == [0, 0] && counts[0] == counts[1] && list.end == at;
    (is_whole && count(&zip[list.clone()]) == Some(counts[0].into())).then_some(list)
}

fn count(list: &[u8]) -> Option<usize> {
    let mut entries = Bytes(list);
    let mut count = 0;
    while !entries.0.is_empty() {
        Entry::read(&mut entries)?;
        count += 1;
    }
    Some(count)
}

/// What the list says about a file or a folder.
struct Entry<'a> {
    name: &'a [u8],
    flags: u16,
    method: u16,
    checksum: u32,
    packed: usize,
    size: usize,
    /// The rights and the kind that Unix has for it. Zero from a program that knows none.
    mode: u32,
    start: usize,
}

/// Where a file is in the zip, with and without what stands in front of it.
struct Place {
    start: usize,
    content: Range<usize>,
}

impl<'a> Entry<'a> {
    fn read(list: &mut Bytes<'a>) -> Option<Self> {
        let mut head = Bytes(list.take(LISTED_SIZE)?.strip_prefix(LISTED)?);
        let _versions = head.take(4)?;
        let (flags, method) = (head.u16()?, head.u16()?);
        let _time = head.take(4)?;
        let (checksum, packed, size) = (head.u32()?, head.size()?, head.size()?);
        let [name, extra, comment] = [head.u16()?, head.u16()?, head.u16()?].map(usize::from);
        let _part_and_kind = head.take(4)?;
        let (mode, start) = (head.u32()? >> 16, head.size()?);
        let name = list.take(name)?;
        list.take(extra + comment)?;
        Some(Self {
            name,
            flags,
            method,
            checksum,
            packed,
            size,
            mode,
            start,
        })
    }

    /// `before` is everything in front of the list. Gives `None` when the file says something else there.
    fn place(&self, before: &[u8]) -> Option<Place> {
        let mut rest = Bytes(before.get(self.start..)?);
        let mut head = Bytes(rest.take(LOCAL_SIZE)?.strip_prefix(LOCAL)?);
        let _version = head.take(2)?;
        let kind = [head.u16()?, head.u16()?];
        let _time = head.take(4)?;
        let says = (head.u32()?, head.size()?, head.size()?);
        let [name, extra] = [head.u16()?, head.u16()?].map(usize::from);
        let is_same = says == (self.checksum, self.packed, self.size)
            || self.flags & SIZES_AFTER != 0 && says == (0, 0, 0);
        if kind != [self.flags, self.method] || !is_same || rest.take(name)? != self.name {
            return None;
        }
        rest.take(extra)?;
        let content = before.len() - rest.0.len();
        rest.take(self.packed)?;
        Some(Place {
            start: self.start,
            content: content..content + self.packed,
        })
    }

    /// `None` for a folder, which is only there for its name.
    fn file_name(&self) -> Result<Option<&'a str>, Unfit> {
        const KIND: u32 = 0o170_000;
        const FILE: u32 = 0o100_000;
        const FOLDER: u32 = 0o040_000;
        let name = str::from_utf8(self.name)
            .map_err(|_| Unfit::BadName(String::from_utf8_lossy(self.name).into_owned()))?;
        let folder = name.strip_suffix('/');
        check_name(folder.unwrap_or(name))?;
        match (self.mode & KIND, folder) {
            (0 | FOLDER, Some(_)) if self.size == 0 => Ok(None),
            (0 | FILE, None) => Ok(Some(name)),
            _ => Err(Unfit::NoFile(name.to_owned())),
        }
    }

    /// Gives the whole file or nothing. It never takes more memory than there is `room`, whatever the zip says.
    fn unpack(&self, packed: &[u8], room: usize) -> Result<Vec<u8>, Unfit> {
        if self.size > room {
            return Err(Unfit::TooLarge);
        }
        if self.flags & !KNOWN_FLAGS != 0 {
            return Err(Unfit::BrokenZip);
        }
        let content = match self.method {
            STORED => packed.to_vec(),
            DEFLATED => inflate(packed, self.size).ok_or(Unfit::BrokenZip)?,
            _ => return Err(Unfit::BrokenZip),
        };
        let mut checksum = Crc::new();
        checksum.update(&content);
        if content.len() == self.size && checksum.sum() == self.checksum {
            Ok(content)
        } else {
            Err(Unfit::BrokenZip)
        }
    }
}

/// Stops one byte after this size, which is enough to see that it is wrong.
fn inflate(packed: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut content = Vec::new();
    let mut unpacked = DeflateDecoder::new(packed).take(size as u64 + 1);
    unpacked.read_to_end(&mut content).ok()?;
    // Anything behind its end would be seen by nobody.
    (unpacked.get_ref().total_in() == packed.len() as u64).then_some(content)
}

/// What is left to read. Every number has its lowest byte first.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2)?.try_into().ok().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_le_bytes)
    }

    fn size(&mut self) -> Option<usize> {
        self.u32()?.try_into().ok()
    }
}
