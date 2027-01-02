//! Short sounds of a look, over the song or between two of them.

use std::sync::Arc;

/// As long as the countdown.
const LONGEST: usize = 10;
const RATES: std::ops::RangeInclusive<u32> = 8_000..=192_000;

/// How strong the loudest moment of a sound may be: over a twentieth of a second, and at a single point. The demo song has
/// 0.038 in the middle of all its moments and 0.077 in the loudest one, with the instruments of the app. A square wave is
/// as strong as its points, music far less.
const STRONGEST: f32 = 0.02;
const HIGHEST: f32 = 0.15;
const MOMENTS_IN_A_SECOND: usize = 20;

/// How far a sound that is taken away fades with each second: it is gone after 10 ms, because a jump would click.
const FADE: f32 = 100.;

/// Between two that matter. Programs add a few about the author and the like.
const MOST_CHUNKS: usize = 100;

const PCM: u16 = 1;
const FLOAT: u16 = 3;
const EXTENSIBLE: u16 = 0xFFFE;

/// It is no `.wav`, of a kind that we do not read, or longer than 10 seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipError;

/// A sound that is read, and never louder than a song.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    rate: u32,
    /// Left and right.
    frames: Vec<[f32; 2]>,
}

impl Clip {
    /// Takes the content of a `.wav` with one or two channels, whole numbers of 8 to 32 bits or numbers with a point.
    pub fn read(file: &[u8]) -> Result<Self, ClipError> {
        let mut clip = read(file).ok_or(ClipError)?;
        clip.soften();
        Ok(clip)
    }

    /// How many frames it has, which take eight bytes each.
    pub fn size(&self) -> usize {
        self.frames.len()
    }

    fn soften(&mut self) {
        let moment = self.rate as usize / MOMENTS_IN_A_SECOND;
        // Every half of a moment, so that none is missed that lies between two.
        let strongest = self.frames.chunks(moment / 2).map(|half| {
            let squares = half.iter().flatten().map(|sample| sample * sample);
            (squares.sum::<f32>() / (2 * half.len()) as f32).sqrt()
        });
        let strongest = strongest.fold(0., f32::max);
        let highest = self.frames.iter().flatten().map(|sample| sample.abs());
        let highest = highest.fold(0., f32::max);
        // Silence gives an endless part, which is more than one.
        let part = (STRONGEST / strongest).min(HIGHEST / highest).min(1.);
        self.frames
            .iter_mut()
            .flatten()
            .for_each(|sample| *sample *= part);
    }
}

struct Format {
    kind: u16,
    channels: u16,
    rate: u32,
    bytes: usize,
}

impl Format {
    fn read(chunk: &[u8]) -> Option<Self> {
        let head: &[u8; 16] = chunk.first_chunk()?;
        let word = |at: usize| u16::from_le_bytes([head[at], head[at + 1]]);
        let kind = match word(0) {
            // The real one is further back then.
            EXTENSIBLE => u16::from_le_bytes(chunk.get(24..26)?.try_into().ok()?),
            kind => kind,
        };
        let format = Self {
            kind,
            channels: word(2),
            rate: u32::from_le_bytes([head[4], head[5], head[6], head[7]]),
            bytes: usize::from(word(14) / 8),
        };
        (word(14) % 8 == 0 && format.is_known()).then_some(format)
    }

    fn is_known(&self) -> bool {
        let is_known = matches!((self.kind, self.bytes), (PCM, 1..=4) | (FLOAT, 4));
        is_known && matches!(self.channels, 1 | 2) && RATES.contains(&self.rate)
    }

    fn sample(&self, bytes: &[u8]) -> f32 {
        // The highest byte comes last, and the ones that are missing are the lowest.
        let mut value = [0; 4];
        value[4 - bytes.len()..].copy_from_slice(bytes);
        match (self.kind, bytes) {
            (FLOAT, _) => f32::from_le_bytes(value),
            // Only these have no sign.
            (_, [byte]) => (f32::from(*byte) - 128.) / 128.,
            _ => i32::from_le_bytes(value) as f32 / -(i32::MIN as f32),
        }
    }
}

fn read(file: &[u8]) -> Option<Clip> {
    let rest = file.strip_prefix(b"RIFF")?.get(4..)?;
    let (format, rest) = find_chunk(rest.strip_prefix(b"WAVE")?, b"fmt ")?;
    let (data, _) = find_chunk(rest, b"data")?;
    frames(data, &Format::read(format)?)
}

/// The content of the first chunk with this name, and what comes after it.
fn find_chunk<'a>(mut rest: &'a [u8], wanted: &[u8]) -> Option<(&'a [u8], &'a [u8])> {
    for _ in 0..MOST_CHUNKS {
        let (name, chunk, after) = split_chunk(rest)?;
        if name == wanted {
            return Some((chunk, after));
        }
        rest = after;
    }
    None
}

/// The name and the content of the first chunk, and what comes after it.
fn split_chunk(rest: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let (head, body) = rest.split_at_checked(8)?;
    let (name, length) = head.split_at(4);
    let length = u32::from_le_bytes(length.try_into().ok()?) as usize;
    let (chunk, after) = body.split_at_checked(length)?;
    // Each one starts at an even place. Some programs leave that out behind the last one.
    let after = after.get(length % 2..).unwrap_or_default();
    Some((name, chunk, after))
}

fn frames(data: &[u8], format: &Format) -> Option<Clip> {
    let size = format.bytes * usize::from(format.channels);
    if data.is_empty() || data.len() / size > LONGEST * format.rate as usize {
        return None;
    }
    let frame = |bytes: &[u8]| {
        let (left, right) = bytes.split_at(format.bytes);
        let left = format.sample(left);
        let right = if right.is_empty() {
            left
        } else {
            format.sample(right)
        };
        // A number that is none, or without an end, would get through to the speaker.
        let is_sound = |sample: f32| sample.abs() <= 1e6;
        (is_sound(left) && is_sound(right)).then_some([left, right])
    };
    let frames: Vec<_> = data.chunks_exact(size).map(frame).collect::<Option<_>>()?;
    (!frames.is_empty()).then_some(Clip {
        rate: format.rate,
        frames,
    })
}

/// Plays one sound at a time, in the audio callback. It never allocates or frees.
pub(crate) struct ClipPlayer {
    rate: u32,
    clip: Option<Arc<Clip>>,
    /// In parts of a frame of the sound: as many as the speaker has frames in a second. So nothing is rounded.
    position: u64,
    is_leaving: bool,
    gain: f32,
}

impl ClipPlayer {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate,
            clip: None,
            position: 0,
            is_leaving: false,
            gain: 1.,
        }
    }

    /// Starts this one from now on, or lets the one that is on fade. Gives back the one before, to be freed somewhere else.
    pub(crate) fn start(&mut self, clip: Option<Arc<Clip>>) -> Option<Arc<Clip>> {
        self.is_leaving = clip.is_none();
        // It stays here until the next one comes.
        let clip = clip?;
        (self.position, self.gain) = (0, 1.);
        self.clip.replace(clip)
    }

    /// Adds the sound to what is there.
    pub(crate) fn mix(&mut self, left: &mut [f32], right: &mut [f32]) {
        let Some(clip) = &self.clip else {
            return;
        };
        let rate = u64::from(self.rate);
        for (left, right) in left.iter_mut().zip(right) {
            if self.is_leaving {
                self.gain = (self.gain - FADE / self.rate as f32).max(0.);
            }
            let at = (self.position / rate) as usize;
            let Some(from) = clip.frames.get(at) else {
                return;
            };
            let to = clip.frames.get(at + 1).unwrap_or(&[0.; 2]);
            let part = (self.position % rate) as f32 / self.rate as f32;
            let between = |side: usize| (from[side] + (to[side] - from[side]) * part) * self.gain;
            *left += between(0);
            *right += between(1);
            self.position += u64::from(clip.rate);
        }
    }

    /// Whether anything of it was heard since the start.
    pub(crate) fn was_used(&self) -> bool {
        self.clip.is_some()
    }
}

#[cfg(test)]
mod tests;
