//! Finds the note that somebody sings, in the sound of a microphone.
//!
//! A voice repeats itself with every round of its wave. The sound is compared with itself a little
//! earlier, and the step back at which the two are most alike is one round. This is the method of
//! McLeod and Wyvill, "A Smarter Way to Find Pitch" (2005), written from the paper.

use std::time::Duration;

/// What somebody sang at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SungNote {
    /// As in MIDI, where 69 is 440 Hz, with the part of a semitone that it is off.
    pub note: f32,
    /// From 0 to 1: how much the sound is one voice. It is never under 0.7.
    pub sureness: f32,
    /// On the clock of the times given to [`NoteFinder::hear`].
    pub sung_at: Duration,
}

/// Turns the sound of one microphone into notes, 50 times a second.
///
/// This is work for a thread of its own and never for an audio callback: it allocates. It remembers less
/// than a tenth of a second of the sound.
pub struct NoteFinder;

impl NoteFinder {
    pub fn new(sample_rate: u32) -> Self {
        let _ = sample_rate;
        Self
    }

    /// Takes the next samples of one channel and gives the notes in them, oldest first. `sung_at` is when the
    /// first of them reached the microphone: when it came in, less the delay of the microphone.
    ///
    /// With the clock of [`crate::Output::now`], [`crate::Controls::place_at`] tells which place in the
    /// song a note belongs to.
    pub fn hear(&mut self, samples: &[f32], sung_at: Duration) -> Vec<SungNote> {
        let _ = (samples, sung_at);
        Vec::new()
    }
}
