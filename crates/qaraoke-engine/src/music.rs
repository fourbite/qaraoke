//! The music of a song: what to play and when, read from a Standard MIDI file.

use std::{fmt, time::Duration};

use midly::{Format, Header, MetaMessage, MidiMessage, Timing, TrackEventKind, TrackIter};

/// Karaoke songs are under 1 MB. This leaves room and still bounds the memory for the events.
const MAX_BYTES: usize = 4 * 1024 * 1024;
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

/// The events of a song in time order. There is always at least one, and the last one is a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Music {
    events: Vec<Event>,
    tempo: TempoMap,
}

impl Music {
    /// Reads a Standard MIDI file. What cannot be read inside a track is left out.
    pub fn from_midi(bytes: &[u8]) -> Result<Self, MidiError> {
        if bytes.len() > MAX_BYTES {
            return Err(MidiError::TooLarge);
        }
        if has_frame_timing(bytes) {
            return Err(MidiError::FrameTiming);
        }
        let (header, tracks) = midly::parse(bytes).map_err(not_midi)?;
        let ticks_per_quarter = check_header(header)?;
        let Tracks {
            mut messages,
            mut tempos,
        } = Tracks::read(tracks)?;

        // Both sorts keep the order of the file for events on the same tick.
        messages.sort_by_key(|(tick, ..)| *tick);
        tempos.sort_by_key(|(tick, _)| *tick);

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
        let music = Self { events, tempo };
        if music.duration() > MAX_LENGTH {
            return Err(MidiError::TooLong);
        }
        Ok(music)
    }

    pub fn events(&self) -> &[Event] {
        &self.events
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

/// What the player needs from all tracks, each with its tick.
#[derive(Default)]
struct Tracks {
    messages: Vec<(u64, Channel, Message)>,
    tempos: Vec<(u64, u32)>,
}

impl Tracks {
    fn read(tracks: TrackIter) -> Result<Self, MidiError> {
        let mut all = Self::default();
        for track in tracks {
            let mut tick = 0;
            for event in track.map_err(not_midi)? {
                let event = event.map_err(not_midi)?;
                tick += u64::from(event.delta.as_int());
                all.add(tick, event.kind);
                if all.messages.len() > MAX_EVENTS {
                    return Err(MidiError::TooLarge);
                }
            }
        }
        Ok(all)
    }

    fn add(&mut self, tick: u64, event: TrackEventKind) {
        match event {
            TrackEventKind::Midi { channel, message } => {
                let channel = Channel(channel.as_int());
                let message = read_message(message);
                self.messages
                    .extend(message.map(|message| (tick, channel, message)));
            }
            TrackEventKind::Meta(MetaMessage::Tempo(tempo)) => {
                self.tempos.push((tick, tempo.as_int()));
            }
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
struct TempoMap {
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
    fn new(ticks_per_quarter: u16, tempos: &[(u64, u32)]) -> Self {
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
}

/// Why a file cannot be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiError {
    TooLarge,
    TooLong,
    /// The reason is for a log, not for the singer.
    NotMidi(&'static str),
    /// Timed in film frames instead of beats.
    FrameTiming,
    /// Format 2: separate songs in one file.
    ManySongs,
    NoNotes,
}

fn not_midi(error: midly::Error) -> MidiError {
    MidiError::NotMidi(error.kind().message())
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "the file is too large for a song",
            Self::TooLong => "the song is longer than a day",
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
