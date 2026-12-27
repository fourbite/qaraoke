//! Puts notes and words together into the bytes of a `.kar` file.

use std::io;

use midly::{
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track, TrackEvent, TrackEventKind,
    num::{u4, u7, u15, u24, u28},
};

/// Ticks in a quarter note.
pub const BEAT: u32 = 480;

/// The silence at the end of each note, so that the same one can start again.
const GAP: u32 = 10;

/// One track, with its events in any order.
#[derive(Default)]
pub struct Part {
    channel: u4,
    events: Vec<(u32, TrackEventKind<'static>)>,
}

impl Part {
    /// An instrument on a channel from 1 to 16, with a program from 1 to 128 as General MIDI counts them.
    pub fn new(channel: u8, program: u8, volume: u8) -> Self {
        let mut part = Self {
            channel: u4::new(channel - 1),
            events: Vec::new(),
        };
        let program = u7::new(program - 1);
        part.send(0, MidiMessage::ProgramChange { program });
        let (controller, value) = (u7::new(7), u7::new(volume));
        part.send(0, MidiMessage::Controller { controller, value });
        part
    }

    fn send(&mut self, at: u32, message: MidiMessage) {
        let channel = self.channel;
        self.events
            .push((at, TrackEventKind::Midi { channel, message }));
    }

    pub fn note(&mut self, at: u32, length: u32, key: u8, velocity: u8) {
        let (key, vel) = (u7::new(key), u7::new(velocity));
        self.send(at, MidiMessage::NoteOn { key, vel });
        let off = MidiMessage::NoteOff {
            key,
            vel: u7::new(0),
        };
        self.send(at + length - GAP, off);
    }

    fn tell(&mut self, at: u32, message: MetaMessage<'static>) {
        self.events.push((at, TrackEventKind::Meta(message)));
    }

    pub fn name(&mut self, name: &'static str) {
        self.tell(0, MetaMessage::TrackName(name.as_bytes()));
    }

    pub fn text(&mut self, at: u32, text: &'static str) {
        self.tell(at, MetaMessage::Text(text.as_bytes()));
    }

    pub fn tempo(&mut self, at: u32, beats_per_minute: u32) {
        let length = u24::new(60_000_000 / beats_per_minute);
        self.tell(at, MetaMessage::Tempo(length));
    }

    fn into_track(mut self) -> Track<'static> {
        self.events.sort_by_key(|(at, _)| *at);
        let end = self.events.last().map_or(0, |(at, _)| *at);
        self.tell(end, MetaMessage::EndOfTrack);
        let mut last = 0;
        let events = self.events.into_iter().map(|(at, kind)| {
            let delta = u28::new(at - last);
            last = at;
            TrackEvent { delta, kind }
        });
        events.collect()
    }
}

/// The bytes of a file with these tracks.
pub fn file(parts: impl IntoIterator<Item = Part>) -> io::Result<Vec<u8>> {
    let timing = Timing::Metrical(u15::new(BEAT as u16));
    let mut song = Smf::new(Header::new(Format::Parallel, timing));
    song.tracks = parts.into_iter().map(Part::into_track).collect();
    let mut bytes = Vec::new();
    song.write_std(&mut bytes)?;
    Ok(bytes)
}
