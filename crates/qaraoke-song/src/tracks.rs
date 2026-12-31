//! Goes through the tracks of a MIDI file and writes them again, event by event, without a look at the music.
//!
//! `midly` could do both, but takes five times as many steps. A plugin has a limit on them, and has to get through the
//! largest song. What is damaged is read as [`PlayedEvents`] does, which has the music: a track ends where an event
//! cannot be read, unless that is only an offset.

use midly::{EventIter, TrackEventKind, num::u28};

use crate::{MidiError, Problem};

/// The status of everything that is not for a channel, such as texts and tempos.
pub(crate) const META: u8 = 0xFF;
pub(crate) const TEXT: u8 = 0x01;
pub(crate) const NAME: u8 = 0x03;
pub(crate) const LYRIC: u8 = 0x05;
pub(crate) const END: u8 = 0x2F;
pub(crate) const TEMPO: u8 = 0x51;
const OFFSET: u8 = 0x54;
const KEY: u8 = 0x59;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RawEvent<'a> {
    /// From the start of the track.
    pub tick: u64,
    pub status: u8,
    /// What a [`META`] event is. 0 for all others.
    pub kind: u8,
    pub data: &'a [u8],
}

impl<'a> RawEvent<'a> {
    pub fn meta(tick: u64, kind: u8, data: &'a [u8]) -> Self {
        let status = META;
        Self {
            tick,
            status,
            kind,
            data,
        }
    }

    pub fn is_meta(&self, kind: u8) -> bool {
        self.status == META && self.kind == kind
    }

    /// Whether it has data that it cannot have.
    fn is_damaged(&self) -> bool {
        match (self.status, self.kind) {
            (..0xF0, _) => self.data.iter().any(|byte| *byte >= 0x80),
            (META, KEY) => self.data.len() < 2,
            _ => false,
        }
    }
}

/// The ticks in a quarter note, and the tracks behind the header.
pub(crate) fn open(midi: &[u8]) -> Result<(u16, RawTracks<'_>), MidiError> {
    // A file in a wrapper does not start with its header.
    let header = midi.windows(4).position(|name| name == b"MThd");
    let mut chunks = &midi[header.ok_or(NO_HEADER)?..];
    let header = next_chunk(&mut chunks).ok_or(NO_HEADER)?.1;
    let [_, format, _, _, high, low, ..] = *header else {
        return Err(NO_HEADER);
    };
    match i16::from_be_bytes([high, low]) {
        _ if format == 2 => Err(MidiError::ManySongs),
        ticks @ 1.. => Ok((ticks.unsigned_abs(), RawTracks(chunks))),
        _ => Err(MidiError::FrameTiming),
    }
}

const NO_HEADER: MidiError = MidiError::NotMidi("no midi header chunk");

/// The bytes of each track.
pub(crate) struct RawTracks<'a>(&'a [u8]);

impl<'a> Iterator for RawTracks<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        loop {
            let (name, track) = next_chunk(&mut self.0)?;
            if name == b"MTrk" {
                return Some(track);
            }
        }
    }
}

/// The name of a part of the file and what is in it. The last one can be cut off.
fn next_chunk<'a>(rest: &mut &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
    let name = rest.split_off(..4)?;
    let length = u32::from_be_bytes(*rest.split_off(..4)?.as_array()?);
    let length = usize::try_from(length).unwrap_or(usize::MAX);
    Some((name, rest.split_off(..length.min(rest.len()))?))
}

/// The events of a track.
pub(crate) struct RawEvents<'a> {
    rest: &'a [u8],
    tick: u64,
    /// The status that an event without one has.
    running: Option<u8>,
}

impl<'a> RawEvents<'a> {
    pub fn new(track: &'a [u8]) -> Self {
        Self {
            rest: track,
            tick: 0,
            running: None,
        }
    }

    fn read_status(&mut self) -> Option<u8> {
        let status = match *self.rest.first()? {
            0x80.. => *self.rest.split_off_first()?,
            _ => self.running?,
        };
        self.running = (status < 0xF0).then_some(status);
        Some(status)
    }

    /// How much data comes next. The last event of a track can be cut off.
    fn read_length(&mut self, status: u8) -> Option<usize> {
        Some(match status {
            0xC0..=0xDF => 1,
            ..=0xEF => 2,
            0xF0 | 0xF7 | META => (self.read_number() as usize).min(self.rest.len()),
            _ => return None,
        })
    }

    /// Up to 4 bytes with 7 bits each. All but the last one have the highest bit.
    fn read_number(&mut self) -> u32 {
        let mut number = 0;
        for _ in 0..4 {
            let Some(byte) = self.rest.split_off_first() else {
                break;
            };
            number = (number << 7) + u32::from(byte & 0x7F);
            if *byte < 0x80 {
                break;
            }
        }
        number
    }
}

impl<'a> Iterator for RawEvents<'a> {
    type Item = RawEvent<'a>;

    fn next(&mut self) -> Option<RawEvent<'a>> {
        if self.rest.is_empty() {
            return None;
        }
        self.tick += u64::from(self.read_number());
        let status = self.read_status()?;
        let kind = match status {
            META => *self.rest.split_off_first()?,
            _ => 0,
        };
        let length = self.read_length(status)?;
        let data = self.rest.split_off(..length)?;
        let event = RawEvent {
            tick: self.tick,
            status,
            kind,
            data,
        };
        (!event.is_damaged()).then_some(event)
    }
}

/// The events of a track as `midly` reads them, each with its tick from the start of the track.
pub(crate) struct PlayedEvents<'a> {
    events: EventIter<'a>,
    tick: u64,
}

impl<'a> PlayedEvents<'a> {
    pub fn new(events: EventIter<'a>) -> Self {
        Self { events, tick: 0 }
    }
}

impl<'a> Iterator for PlayedEvents<'a> {
    type Item = midly::Result<(u64, TrackEventKind<'a>)>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let unread = self.events.unread();
            if let Some(event) = self.events.next() {
                return Some(event.map(|event| {
                    self.tick += u64::from(event.delta.as_int());
                    (self.tick, event.kind)
                }));
            }
            // `midly` ends the track at an offset that it does not take, such as frame 29 at 29.97 frames in a second.
            // Nobody hears the offset, but everybody hears what comes after it.
            let mut rest = RawEvents::new(unread);
            let offset = rest.next().filter(|event| event.is_meta(OFFSET))?;
            self.tick += offset.tick;
            self.events = EventIter::new(rest.rest);
        }
    }
}

/// A new track.
#[derive(Default)]
pub(crate) struct NewTrack {
    bytes: Vec<u8>,
    tick: u64,
    running: Option<u8>,
    has_end: bool,
}

impl NewTrack {
    /// A track that has its end mark, as it is.
    pub fn copy(track: &[u8]) -> Self {
        Self {
            bytes: track.to_vec(),
            has_end: true,
            ..Self::default()
        }
    }

    /// Takes the events in tick order.
    pub fn push(&mut self, event: RawEvent) -> Result<(), Problem> {
        let delta = u32::try_from(event.tick - self.tick).ok();
        // At any usual tempo, this is a silence of days.
        let delta = delta.filter(|delta| *delta <= u28::max_value().as_int());
        self.write_number(delta.ok_or(Problem::Midi(MidiError::TooLong))?);
        self.tick = event.tick;
        if event.status < 0xF0 {
            if self.running != Some(event.status) {
                self.bytes.push(event.status);
            }
            self.running = Some(event.status);
            self.bytes.extend_from_slice(event.data);
            return Ok(());
        }
        self.running = None;
        self.bytes.push(event.status);
        if event.status == META {
            self.bytes.push(event.kind);
        }
        self.has_end = self.has_end || event.is_meta(END);
        self.write_number(event.data.len() as u32);
        self.bytes.extend_from_slice(event.data);
        Ok(())
    }

    fn write_number(&mut self, number: u32) {
        for shift in [21, 14, 7] {
            if number >> shift > 0 {
                self.bytes.push((number >> shift) as u8 | 0x80);
            }
        }
        self.bytes.push(number as u8 & 0x7F);
    }

    /// Its bytes, with an end mark.
    fn finish(mut self) -> Result<Vec<u8>, Problem> {
        if !self.has_end {
            self.push(RawEvent::meta(self.tick, END, b""))?;
        }
        Ok(self.bytes)
    }
}

/// Puts the tracks into a file.
pub(crate) fn write(ticks_per_quarter: u16, tracks: Vec<NewTrack>) -> Result<Vec<u8>, Problem> {
    let count = u16::try_from(tracks.len()).map_err(|_| Problem::TooLarge)?;
    let mut bytes = b"MThd\0\0\0\x06\0\x01".to_vec();
    bytes.extend(count.to_be_bytes());
    bytes.extend(ticks_per_quarter.to_be_bytes());
    for track in tracks {
        let track = track.finish()?;
        let length = u32::try_from(track.len()).map_err(|_| Problem::TooLarge)?;
        bytes.extend(b"MTrk");
        bytes.extend(length.to_be_bytes());
        bytes.extend_from_slice(&track);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
