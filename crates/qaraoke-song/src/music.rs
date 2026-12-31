//! The music of a song: what to play and when, read from a Standard MIDI file.

use std::{fmt, time::Duration};

use midly::{Format, Header, MetaMessage, MidiMessage, Timing, TrackEventKind, TrackIter};

use crate::tracks::PlayedEvents;

/// Karaoke songs are under 1 MB. This leaves room and still bounds the memory for the events.
pub(crate) const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_LENGTH: Duration = Duration::from_secs(24 * 60 * 60);
/// A seek goes through the events in the audio callback, so there cannot be any number of them. Large
/// songs have some 30,000.
const MAX_EVENTS: usize = 250_000;
/// 120 quarter notes a minute, until the song says something else.
const DEFAULT_TEMPO: u32 = 500_000;

/// One of the 16 MIDI channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Channel(u8);

impl Channel {
    pub const COUNT: usize = 16;
    pub const DRUMS: Self = Self(9);

    /// Takes the number people use, from 1 to 16.
    pub fn from_number(number: u8) -> Option<Self> {
        (1..=16).contains(&number).then(|| Self(number - 1))
    }

    pub fn number(self) -> u8 {
        self.0 + 1
    }

    /// Its place in a list of all channels, from 0 to 15.
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..16).map(Self)
    }
}

/// Something that happens on a channel. Every number in it is from 0 to 127.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8 },
    Controller { controller: u8, value: u8 },
    Program(u8),
    PitchBend { fine: u8, coarse: u8 },
}

impl Message {
    pub fn is_note(self) -> bool {
        matches!(self, Self::NoteOn { .. } | Self::NoteOff { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// From the start of the song, at its own speed.
    pub time: Duration,
    pub channel: Channel,
    pub message: Message,
}

/// A note from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// From 0 to 127, where 69 is 440 Hz.
    pub pitch: u8,
    pub start: Duration,
    /// The same as `start` when the file does not end the note.
    pub end: Duration,
}

impl Note {
    /// How far from its syllable a note may start.
    pub const NEAR: Duration = Duration::from_millis(80);
}

/// One beat of a song, as its time signature counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beat {
    pub start: Duration,
    pub end: Duration,
    /// Its place in the bar, from 0.
    pub beat: u32,
    /// From 0.
    pub bar: u32,
}

/// The events of a song in time order. There is always at least one, and the last one is a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Music {
    events: Vec<Event>,
    tempo: TempoMap,
    meter: Meter,
}

impl Music {
    /// Reads a Standard MIDI file. What cannot be read inside a track is left out.
    pub fn from_midi(bytes: &[u8]) -> Result<Self, MidiError> {
        MidiFile::read(bytes).map(|file| file.music)
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// The notes of a channel, by their start.
    pub fn notes(&self, channel: Channel) -> Vec<Note> {
        let mut notes: Vec<Note> = Vec::new();
        let mut open = [None; 128];
        for event in self.events.iter().filter(|e| e.channel == channel) {
            match event.message {
                Message::NoteOn { note, .. } => {
                    open[usize::from(note)] = Some(notes.len());
                    notes.push(Note {
                        pitch: note,
                        start: event.time,
                        end: event.time,
                    });
                }
                Message::NoteOff { note } => {
                    if let Some(index) = open[usize::from(note)].take() {
                        notes[index].end = event.time;
                    }
                }
                _ => {}
            }
        }
        notes
    }

    /// When the last note ends.
    pub fn duration(&self) -> Duration {
        self.events[self.events.len() - 1].time
    }

    /// When a tick of the file is reached. Lyrics are timed in ticks too.
    pub fn time_at(&self, tick: u64) -> Duration {
        self.tempo.time_at(tick)
    }

    pub fn ticks_per_quarter(&self) -> u16 {
        self.tempo.ticks_per_quarter
    }

    /// The beat that is on at a time.
    pub fn beat_at(&self, time: Duration) -> Beat {
        self.meter.beat_at(self.tempo.tick_at(time), &self.tempo)
    }
}

/// A Standard MIDI file with the texts that can hold lyrics.
pub(crate) struct MidiFile<'a> {
    pub music: Music,
    pub texts: Vec<TextTrack<'a>>,
}

/// The texts of one track, in time order.
#[derive(Default)]
pub(crate) struct TextTrack<'a> {
    pub name: &'a [u8],
    pub texts: Vec<Text<'a>>,
    /// Whether the end mark of the track was found. Without it, texts can be missing.
    pub is_whole: bool,
}

pub(crate) struct Text<'a> {
    pub tick: u64,
    pub kind: TextKind,
    pub bytes: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextKind {
    Text,
    Lyric,
}

impl<'a> MidiFile<'a> {
    pub fn read(bytes: &'a [u8]) -> Result<Self, MidiError> {
        if bytes.len() > MAX_BYTES {
            return Err(MidiError::TooLarge);
        }
        if has_frame_timing(bytes) {
            return Err(MidiError::FrameTiming);
        }
        let (header, tracks) = midly::parse(bytes).map_err(not_midi)?;
        let ticks_per_quarter = check_header(header)?;
        if is_cut_off(tracks.unread(), tracks.size_hint().0) {
            return Err(MidiError::CutOff);
        }
        let Tracks {
            mut messages,
            mut tempos,
            mut signatures,
            texts,
        } = Tracks::read(tracks)?;

        // The sorts keep the order of the file for events on the same tick.
        messages.sort_by_key(|(tick, ..)| *tick);
        tempos.sort_by_key(|(tick, _)| *tick);
        signatures.sort_by_key(|(tick, ..)| *tick);

        // Some files end long after the music, so the song ends with its last note.
        let last_note = messages.iter().rposition(|(.., message)| message.is_note());
        messages.truncate(last_note.ok_or(MidiError::NoNotes)? + 1);

        let tempo = TempoMap::new(ticks_per_quarter, &tempos);
        let events = messages
            .into_iter()
            .map(|(tick, channel, message)| Event {
                time: tempo.time_at(tick),
                channel,
                message,
            })
            .collect();
        let meter = Meter::new(ticks_per_quarter, &signatures);
        let music = Music {
            events,
            tempo,
            meter,
        };
        if music.duration() > MAX_LENGTH {
            return Err(MidiError::TooLong);
        }
        Ok(Self { music, texts })
    }
}

/// Whether the file stops in the middle of a chunk that is needed. `midly` plays what is left. Some
/// files have fewer tracks than their header says, and other players sing them.
fn is_cut_off(mut chunks: &[u8], tracks: usize) -> bool {
    let mut found = 0;
    while found < tracks && !chunks.is_empty() {
        let Some((header, rest)) = chunks.split_first_chunk::<8>() else {
            return true;
        };
        let [name @ .., a, b, c, d] = header;
        let length = u32::from_be_bytes([*a, *b, *c, *d]);
        let Some(rest) = usize::try_from(length).ok().and_then(|n| rest.get(n..)) else {
            return name != b"MTrk" || !ends_with_its_mark(rest);
        };
        found += usize::from(name == b"MTrk");
        chunks = rest;
    }
    false
}

/// Whether the end mark of a track is the last thing in the file. One before that means that the track
/// runs over the ones after it.
fn ends_with_its_mark(track: &[u8]) -> bool {
    let mark = b"\xFF\x2F\0";
    let first = track.windows(mark.len()).position(|bytes| bytes == mark);
    first.is_some_and(|at| at + mark.len() == track.len())
}

/// Looks at the headers before `midly` does, because it overflows on some frame rates. It reads every
/// header in the file, so one after the song or in a wrapper counts too.
fn has_frame_timing(bytes: &[u8]) -> bool {
    bytes
        .windows(13)
        .any(|header| header.starts_with(b"MThd") && header[12] & 0x80 != 0)
}

/// Gives the ticks in a quarter note.
fn check_header(header: Header) -> Result<u16, MidiError> {
    if header.format == Format::Sequential {
        return Err(MidiError::ManySongs);
    }
    match header.timing {
        Timing::Metrical(ticks) if ticks.as_int() > 0 => Ok(ticks.as_int()),
        _ => Err(MidiError::FrameTiming),
    }
}

/// What the player needs from all tracks, each with its tick, and the texts of each track.
#[derive(Default)]
struct Tracks<'a> {
    messages: Vec<(u64, Channel, Message)>,
    tempos: Vec<(u64, u32)>,
    /// How many beats a bar has, and which part of a whole note each is, as a power of a half.
    signatures: Vec<(u64, u8, u8)>,
    texts: Vec<TextTrack<'a>>,
}

impl<'a> Tracks<'a> {
    fn read(tracks: TrackIter<'a>) -> Result<Self, MidiError> {
        let mut all = Self::default();
        for track in tracks {
            let mut texts = TextTrack::default();
            for event in PlayedEvents::new(track.map_err(not_midi)?) {
                let (tick, kind) = event.map_err(not_midi)?;
                match kind {
                    TrackEventKind::Meta(message) => all.add_meta(tick, message, &mut texts),
                    kind => all.add(tick, kind),
                }
                if all.messages.len() > MAX_EVENTS {
                    return Err(MidiError::TooLarge);
                }
            }
            all.texts.push(texts);
        }
        Ok(all)
    }

    fn add(&mut self, tick: u64, event: TrackEventKind) {
        if let TrackEventKind::Midi { channel, message } = event {
            let channel = Channel(channel.as_int());
            let message = read_message(message);
            self.messages
                .extend(message.map(|message| (tick, channel, message)));
        }
    }

    fn add_meta(&mut self, tick: u64, message: MetaMessage<'a>, track: &mut TextTrack<'a>) {
        let mut add_text = |kind, bytes| track.texts.push(Text { tick, kind, bytes });
        match message {
            MetaMessage::Tempo(tempo) => self.tempos.push((tick, tempo.as_int())),
            MetaMessage::TimeSignature(beats, part, ..) => {
                self.signatures.push((tick, beats, part))
            }
            MetaMessage::Text(bytes) => add_text(TextKind::Text, bytes),
            MetaMessage::Lyric(bytes) => add_text(TextKind::Lyric, bytes),
            MetaMessage::TrackName(name) => track.name = name,
            MetaMessage::EndOfTrack => track.is_whole = true,
            _ => {}
        }
    }
}

fn read_message(message: MidiMessage) -> Option<Message> {
    Some(match message {
        MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => Message::NoteOn {
            note: key.as_int(),
            velocity: vel.as_int(),
        },
        MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
            Message::NoteOff { note: key.as_int() }
        }
        MidiMessage::Controller { controller, value } => Message::Controller {
            controller: controller.as_int(),
            value: value.as_int(),
        },
        MidiMessage::ProgramChange { program } => Message::Program(program.as_int()),
        MidiMessage::PitchBend { bend } => {
            let [coarse, fine] = (bend.0.as_int() << 1).to_be_bytes();
            Message::PitchBend {
                fine: fine >> 1,
                coarse,
            }
        }
        MidiMessage::Aftertouch { .. } | MidiMessage::ChannelAftertouch { .. } => return None,
    })
}

/// Turns ticks into time, following every tempo change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TempoMap {
    ticks_per_quarter: u16,
    /// In order, starting at tick 0.
    changes: Vec<TempoChange>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TempoChange {
    tick: u64,
    nanos: u128,
    micros_per_quarter: u32,
}

impl TempoMap {
    /// Takes the changes in tick order.
    pub fn new(ticks_per_quarter: u16, tempos: &[(u64, u32)]) -> Self {
        let mut map = Self {
            ticks_per_quarter,
            changes: vec![TempoChange {
                tick: 0,
                nanos: 0,
                micros_per_quarter: DEFAULT_TEMPO,
            }],
        };
        for &(tick, micros_per_quarter) in tempos {
            let nanos = map.nanos_at(tick);
            map.changes.push(TempoChange {
                tick,
                nanos,
                micros_per_quarter,
            });
        }
        map
    }

    fn nanos_at(&self, tick: u64) -> u128 {
        let next = self.changes.partition_point(|change| change.tick <= tick);
        let change = self.changes[next - 1];
        let nanos_per_quarter = u128::from(change.micros_per_quarter) * 1000;
        change.nanos
            + u128::from(tick - change.tick) * nanos_per_quarter
                / u128::from(self.ticks_per_quarter)
    }

    fn time_at(&self, tick: u64) -> Duration {
        Duration::from_nanos(u64::try_from(self.nanos_at(tick)).unwrap_or(u64::MAX))
    }

    /// The tick that is nearest to a time. A time that comes from a tick gives the same time again.
    pub fn tick_at(&self, time: Duration) -> u64 {
        let nanos = time.as_nanos();
        let next = self.changes.partition_point(|change| change.nanos <= nanos);
        let change = self.changes[next - 1];
        let ticks = match u128::from(change.micros_per_quarter) * 1000 {
            // The time stands still from here on.
            0 => 0,
            // Rounded up, because the time of a tick is rounded down.
            nanos_per_quarter => ((nanos - change.nanos) * u128::from(self.ticks_per_quarter))
                .div_ceil(nanos_per_quarter),
        };
        let ticks = u64::try_from(ticks).unwrap_or(u64::MAX);
        let after = change.tick.saturating_add(ticks);
        let before = after.saturating_sub(1).max(change.tick);
        let is_nearer = nanos - self.nanos_at(before) < self.nanos_at(after).saturating_sub(nanos);
        if is_nearer { before } else { after }
    }
}

/// Counts beats and bars, following every time signature.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Meter {
    /// In order, starting at tick 0.
    changes: Vec<MeterChange>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MeterChange {
    tick: u64,
    /// The bar that begins there.
    bar: u64,
    beats: u64,
    ticks_per_beat: u64,
}

impl Meter {
    /// Takes the time signatures in tick order. Without one, a bar has four quarter notes.
    fn new(ticks_per_quarter: u16, signatures: &[(u64, u8, u8)]) -> Self {
        let whole = u64::from(ticks_per_quarter) * 4;
        let mut last = MeterChange {
            tick: 0,
            bar: 0,
            beats: 4,
            ticks_per_beat: whole / 4,
        };
        let mut changes = vec![last];
        for &(tick, beats, part) in signatures {
            // A bar that is cut off counts as one.
            let bars = (tick - last.tick).div_ceil(last.beats * last.ticks_per_beat);
            last = MeterChange {
                tick,
                bar: last.bar + bars,
                beats: u64::from(beats).max(1),
                ticks_per_beat: (whole >> part.min(63)).max(1),
            };
            changes.push(last);
        }
        Self { changes }
    }

    fn beat_at(&self, tick: u64, tempo: &TempoMap) -> Beat {
        let next = self.changes.partition_point(|change| change.tick <= tick);
        let change = self.changes[next - 1];
        let beats = (tick - change.tick) / change.ticks_per_beat;
        let start = change.tick + beats * change.ticks_per_beat;
        let end = start + change.ticks_per_beat;
        // The next time signature begins with a beat of its own, also in the middle of this one.
        let end = self
            .changes
            .get(next)
            .map_or(end, |next| end.min(next.tick));
        Beat {
            start: tempo.time_at(start),
            end: tempo.time_at(end),
            beat: (beats % change.beats) as u32,
            bar: u32::try_from(change.bar + beats / change.beats).unwrap_or(u32::MAX),
        }
    }
}

/// Why a file cannot be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiError {
    TooLarge,
    TooLong,
    /// The end of the file is missing.
    CutOff,
    /// The reason is for a log, not for the singer.
    NotMidi(&'static str),
    /// Timed in film frames instead of beats.
    FrameTiming,
    /// Format 2: separate songs in one file.
    ManySongs,
    NoNotes,
}

pub(crate) fn not_midi(error: midly::Error) -> MidiError {
    MidiError::NotMidi(error.kind().message())
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "the file is too large for a song",
            Self::TooLong => "the song is longer than a day",
            Self::CutOff => "the end of the file is missing",
            Self::NotMidi(reason) => return write!(f, "not a readable MIDI file: {reason}"),
            Self::FrameTiming => "the file is timed in frames per second, not in beats",
            Self::ManySongs => "the file holds several separate songs",
            Self::NoNotes => "the file has no notes",
        })
    }
}

impl std::error::Error for MidiError {}

#[cfg(test)]
mod tests;
