//! Reads a zip file into memory. Only what a package needs: files that are stored or deflated, in one part, without a
//! password and without ZIP64, which is for files that are far larger. Written after APPNOTE.TXT 6.3.10 of PKWARE.
//!
//! A zip says most things twice, in front of each file and in a list at its end. Programs that believe different ones see
//! different files, so here both have to say the same.

use std::{
    io::{self, Read},
    ops::Range,
    time::Duration,
};

use flate2::{Crc, read::DeflateDecoder};

use super::{
    Unfit,
    files::{Files, check_name},
    text::shown,
};
use crate::patience::{End, PATIENCE};

pub const MAX_FILE: usize = 16 * 1024 * 1024;

pub const END: &[u8] = b"PK\x05\x06";
const END_SIZE: usize = 22;
pub const LISTED: &[u8] = b"PK\x01\x02";
const LISTED_SIZE: usize = 46;
pub const LOCAL: &[u8] = b"PK\x03\x04";
const LOCAL_SIZE: usize = 30;

pub const STORED: u16 = 0;
pub const DEFLATED: u16 = 8;

/// The sizes come after the file, and not in front of it.
const SIZES_AFTER: u16 = 1 << 3;
/// How well it is packed, that the sizes come after it, and that its name is UTF-8. All others are for kinds of files that
/// are not read here, such as one with a password.
const KNOWN_FLAGS: u16 = 0b1000_0000_1110;
pub const UTF_8: u16 = 1 << 11;

pub fn unpack(zip: &[u8]) -> Result<Files, Unfit> {
    unpack_within(zip, PATIENCE)
}

pub(super) fn unpack_within(zip: &[u8], patience: Duration) -> Result<Files, Unfit> {
    let end = End::after(patience);
    if zip.len() > MAX_FILE {
        return Err(Unfit::TooLarge);
    }
    let list = find_list(zip).ok_or(Unfit::BrokenZip)?;
    let entries = find_files(zip, list).ok_or(Unfit::BrokenZip)?;
    let mut files = Files::default();
    for (entry, content) in entries {
        if let Some(name) = entry.file_name()? {
            files.add(name, entry.unpack(&zip[content], files.room(), end)?)?;
        }
    }
    Ok(files)
}

/// Every file in the list, with the place of its bytes. `None` when two of them share some, which is how a small zip
/// becomes a huge one. Nothing is unpacked before that is known.
fn find_files(zip: &[u8], list: Range<usize>) -> Option<Vec<(Entry<'_>, Range<usize>)>> {
    let mut rest = Bytes(&zip[list.clone()]);
    let mut entries = Vec::new();
    while !rest.0.is_empty() {
        let entry = Entry::read(&mut rest)?;
        let content = entry.content(&zip[..list.start])?;
        entries.push((entry, content));
    }
    let places = entries
        .iter()
        .map(|(entry, content)| (entry.start, content.end));
    let mut places: Vec<_> = places.collect();
    places.sort_unstable();
    let is_apart = places.windows(2).all(|two| two[0].1 <= two[1].0);
    is_apart.then_some(entries)
}

/// Where the list of the files is. The end of the zip says so.
fn find_list(zip: &[u8]) -> Option<Range<usize>> {
    let (at, end) = find_end(zip)?;
    let list = end.size(16)..end.size(16) + end.size(12);
    // One part, with all files in it.
    let is_whole = end.u32(4) == 0 && end.u16(8) == end.u16(10) && list.end == at;
    (is_whole && count(&zip[list.clone()]) == Some(end.length(8))).then_some(list)
}

/// The end can have a comment of any text behind it. Only the last one that reaches to the end of the file counts, because
/// trying them all could take very long.
fn find_end(zip: &[u8]) -> Option<(usize, Head<'_>)> {
    let last = zip.len().checked_sub(END_SIZE)?;
    let first = last.saturating_sub(u16::MAX.into());
    (first..=last).rev().find_map(|at| {
        let end = Bytes(&zip[at..]).head(END, END_SIZE)?;
        (at + END_SIZE + end.length(20) == zip.len()).then_some((at, end))
    })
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

impl<'a> Entry<'a> {
    fn read(list: &mut Bytes<'a>) -> Option<Self> {
        let head = list.head(LISTED, LISTED_SIZE)?;
        let name = list.take(head.length(28))?;
        // Extras and a comment, which nobody needs.
        list.take(head.length(30) + head.length(32))?;
        Some(Self {
            name,
            flags: head.u16(8),
            method: head.u16(10),
            checksum: head.u32(16),
            packed: head.size(20),
            size: head.size(24),
            mode: head.u32(38) >> 16,
            start: head.size(42),
        })
    }

    /// Where its bytes are. `None` when it says something else in front of them.
    fn content(&self, before: &[u8]) -> Option<Range<usize>> {
        let mut rest = Bytes(before.get(self.start..)?);
        let head = rest.head(LOCAL, LOCAL_SIZE)?;
        let name = rest.take(head.length(26))?;
        rest.take(head.length(28))?;
        let content = before.len() - rest.0.len();
        rest.take(self.packed)?;
        let is_same = self.is_like(&head) && name == self.name;
        is_same.then_some(content..content + self.packed)
    }

    fn is_like(&self, head: &Head) -> bool {
        let says = (head.u32(14), head.size(18), head.size(22));
        let comes_after = self.flags & SIZES_AFTER != 0 && says == (0, 0, 0);
        [head.u16(6), head.u16(8)] == [self.flags, self.method]
            && (comes_after || says == (self.checksum, self.packed, self.size))
    }

    /// `None` for a folder, which is only there for its name.
    fn file_name(&self) -> Result<Option<&'a str>, Unfit> {
        const KIND: u32 = 0o170_000;
        const FILE: u32 = 0o100_000;
        const FOLDER: u32 = 0o040_000;
        let name = str::from_utf8(self.name)
            .map_err(|_| Unfit::BadName(shown(&String::from_utf8_lossy(self.name))))?;
        let folder = name.strip_suffix('/');
        check_name(folder.unwrap_or(name))?;
        match (self.mode & KIND, folder) {
            (0 | FOLDER, Some(_)) if self.size == 0 => Ok(None),
            (0 | FILE, None) => Ok(Some(name)),
            _ => Err(Unfit::NoFile(shown(name))),
        }
    }

    /// Without anything that is not read here, and not packed far larger than it is. No program does that, because it can store a file as it is. Parts with
    /// nothing in them take long to unpack, and nobody would see them.
    fn is_usual(&self) -> bool {
        let most = self.size + self.size / 8 + 64;
        self.flags & !KNOWN_FLAGS == 0 && self.packed <= most
    }

    /// Gives the whole file or nothing. It never takes more memory than there is `room`, whatever the zip says.
    fn unpack(&self, packed: &[u8], room: usize, end: End) -> Result<Vec<u8>, Unfit> {
        if self.size > room {
            return Err(Unfit::TooLarge);
        }
        if !self.is_usual() {
            return Err(Unfit::BrokenZip);
        }
        let content = match self.method {
            STORED => packed.to_vec(),
            DEFLATED => inflate(packed, self.size, end).ok_or(Unfit::BrokenZip)?,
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
fn inflate(packed: &[u8], size: usize, end: End) -> Option<Vec<u8>> {
    let mut content = Vec::new();
    let mut unpacked = DeflateDecoder::new(Hurried(packed, end)).take(size as u64 + 1);
    unpacked.read_to_end(&mut content).ok()?;
    // Anything behind its end would be seen by nobody.
    (unpacked.get_ref().total_in() == packed.len() as u64).then_some(content)
}

/// Bytes that are only there until the end. The decoder asks for 32 KB at a time, so it never works long without asking.
struct Hurried<'a>(&'a [u8], End);

impl Read for Hurried<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.1.is_over() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.0.read(buffer)
    }
}

/// What is left to read.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }

    /// So many bytes, which start with these.
    fn head(&mut self, start: &[u8], length: usize) -> Option<Head<'a>> {
        self.take(length)
            .filter(|head| head.starts_with(start))
            .map(Head)
    }
}

/// A head that is whole, with numbers at known places in it. Each has its lowest byte first.
struct Head<'a>(&'a [u8]);

impl Head<'_> {
    fn u16(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.0[at], self.0[at + 1]])
    }

    fn u32(&self, at: usize) -> u32 {
        let bytes = &self.0[at..];
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    fn length(&self, at: usize) -> usize {
        self.u16(at).into()
    }

    fn size(&self, at: usize) -> usize {
        self.u32(at) as usize
    }
}
