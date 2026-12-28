//! How strong each group of instruments is at every moment of a song, for a picture that moves with them.

use std::{
    array,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use qaraoke_song::{Channel, Message};

use crate::player::RESET_CONTROLLERS;

/// Instruments that sound alike, so that each can move something of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instruments {
    Drums,
    Bass,
    /// Piano, guitar, and whatever else is struck or plucked.
    Keys,
    /// Strings, pads, and whatever else sounds for as long as a note is held.
    Strings,
    /// What the singer should sing, on any instrument.
    Melody,
}

impl Instruments {
    pub const COUNT: usize = 5;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Drums,
        Self::Bass,
        Self::Keys,
        Self::Strings,
        Self::Melody,
    ];

    /// By the numbers of General MIDI, from 0.
    fn of_program(program: u8) -> Self {
        match program {
            // Piano and bells, guitar, and strings from the sitar to the kalimba.
            0..=15 | 24..=31 | 104..=108 => Self::Keys,
            32..=39 => Self::Bass,
            112..=119 => Self::Drums,
            _ => Self::Strings,
        }
    }

    /// Whether a note is as strong as at its start for as long as it is held.
    fn are_held(self) -> bool {
        matches!(self, Self::Strings | Self::Melody)
    }
}

/// How strong each group is at one moment, from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Strengths([u8; Instruments::COUNT]);

impl Strengths {
    /// In the order of [`Instruments::ALL`].
    pub fn new(strengths: [f32; Instruments::COUNT]) -> Self {
        Self(strengths.map(|strength| (strength * 255.0).round() as u8))
    }

    pub fn of(self, instruments: Instruments) -> f32 {
        f32::from(self.0[instruments as usize]) / 255.0
    }
}

/// How long a struck note takes to lose about two thirds of its strength.
const FADE: f32 = 0.3;

const VOLUME: u8 = 7;
const EXPRESSION: u8 = 11;
const SOUND_OFF: u8 = 120;
const NOTES_OFF: u8 = 123;

/// Hears the same messages as the synthesizer, which gives only the sound of all instruments together.
pub(crate) struct Meter {
    sample_rate: f32,
    melody: Option<Channel>,
    channels: [Heard; Channel::COUNT],
}

/// What a channel plays.
#[derive(Clone, Copy)]
struct Heard {
    program: u8,
    volume: u8,
    expression: u8,
    /// One bit for each note that is held.
    held: u128,
    /// From 0 to 1, before the volume.
    level: f32,
}

impl Heard {
    /// As General MIDI has it.
    const START: Self = Self {
        program: 0,
        volume: 100,
        expression: 127,
        held: 0,
        level: 0.0,
    };

    fn control(&mut self, controller: u8, value: u8) {
        match controller {
            VOLUME => self.volume = value,
            EXPRESSION => self.expression = value,
            RESET_CONTROLLERS => self.expression = Self::START.expression,
            NOTES_OFF => self.held = 0,
            SOUND_OFF => (self.held, self.level) = (0, 0.0),
            _ => {}
        }
    }

    fn strength(&self) -> f32 {
        self.level * part(self.volume) * part(self.expression)
    }
}

fn part(value: u8) -> f32 {
    f32::from(value) / 127.0
}

impl Meter {
    pub(crate) fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate as f32,
            melody: None,
            channels: [Heard::START; Channel::COUNT],
        }
    }

    pub(crate) fn set_melody(&mut self, melody: Option<Channel>) {
        self.melody = melody;
    }

    /// Silence, and every channel as it is at the start of a song.
    pub(crate) fn reset(&mut self) {
        self.channels = [Heard::START; Channel::COUNT];
    }

    pub(crate) fn send(&mut self, channel: Channel, message: Message) {
        let heard = &mut self.channels[channel.index()];
        match message {
            Message::NoteOn { note, velocity } => {
                heard.held |= 1 << note;
                heard.level = heard.level.max(part(velocity));
            }
            Message::NoteOff { note } => heard.held &= !(1 << note),
            Message::Controller { controller, value } => heard.control(controller, value),
            Message::Program(program) => heard.program = program,
            Message::PitchBend { .. } => {}
        }
    }

    fn group(&self, channel: Channel) -> Instruments {
        if self.melody == Some(channel) {
            Instruments::Melody
        } else if channel == Channel::DRUMS {
            Instruments::Drums
        } else {
            Instruments::of_program(self.channels[channel.index()].program)
        }
    }

    /// Lets time go by.
    pub(crate) fn advance(&mut self, frames: usize) {
        let kept = (-(frames as f32) / (self.sample_rate * FADE)).exp();
        for channel in Channel::all() {
            let is_held =
                self.group(channel).are_held() && self.channels[channel.index()].held != 0;
            if !is_held {
                self.channels[channel.index()].level *= kept;
            }
        }
    }

    /// The strongest channel of each group counts.
    pub(crate) fn strengths(&self) -> Strengths {
        let mut strengths = [0.0f32; Instruments::COUNT];
        for channel in Channel::all() {
            let strength = &mut strengths[self.group(channel) as usize];
            *strength = strength.max(self.channels[channel.index()].strength());
        }
        Strengths::new(strengths)
    }
}

/// How much of the song one word is about.
const STEP: Duration = Duration::from_millis(20);

/// Five seconds of the song: a slow speaker, a second of lyric timing, and half as much again for the speed.
const STEPS: usize = 256;

/// The strengths of the last moments, by their place in the song. Each word has its place and its strengths, so one
/// is never half old and half new, and nobody waits for anybody.
type Ring = [AtomicU64; STEPS];

pub(crate) struct StrengthWriter(Arc<Ring>);

pub(crate) struct StrengthReader(Arc<Ring>);

pub(crate) fn strength_channel() -> (StrengthWriter, StrengthReader) {
    let ring: Arc<Ring> = Arc::new(array::from_fn(|_| AtomicU64::new(0)));
    (StrengthWriter(ring.clone()), StrengthReader(ring))
}

impl StrengthWriter {
    /// Says how strong the instruments are between two places in the song.
    pub(crate) fn write(&mut self, from: Duration, to: Duration, strengths: Strengths) {
        for step in step(from)..=step(to) {
            self.0[slot(step)].store(to_word(step, strengths), Ordering::Relaxed);
        }
    }

    /// Forgets everything, because the song goes on at another place.
    pub(crate) fn clear(&mut self) {
        for word in &*self.0 {
            word.store(0, Ordering::Relaxed);
        }
    }
}

impl StrengthReader {
    /// Silence for a place that is not known, or not any more.
    pub(crate) fn read(&self, place: Duration) -> Strengths {
        let step = step(place);
        let word = self.0[slot(step)].load(Ordering::Relaxed);
        if word >> STRENGTH_BITS == step {
            from_word(word)
        } else {
            Strengths::default()
        }
    }
}

/// A step takes the rest of the word. The longest song has fewer than the 24 bits can count.
const STRENGTH_BITS: u32 = 8 * Instruments::COUNT as u32;

fn step(place: Duration) -> u64 {
    (place.as_nanos() / STEP.as_nanos()) as u64
}

fn slot(step: u64) -> usize {
    step as usize % STEPS
}

fn to_word(step: u64, Strengths(strengths): Strengths) -> u64 {
    let add = |word, strength| (word << 8) + u64::from(strength);
    strengths.into_iter().fold(step, add)
}

fn from_word(word: u64) -> Strengths {
    let [_, _, _, strengths @ ..] = word.to_be_bytes();
    Strengths(strengths)
}

#[cfg(test)]
mod tests;
