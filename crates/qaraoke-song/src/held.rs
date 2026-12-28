//! Moves the colour through a syllable that is held.

use crate::{Channel, LyricLine, Music};

pub fn follow_melody(_lines: &mut [LyricLine], _music: &Music, _melody: Option<Channel>) {}

#[cfg(test)]
mod tests;
