//! What is done to the songs during the run, and when.

use std::{
    fmt,
    mem::{self, Discriminant},
    time::Duration,
};

use fastrand::Rng;

/// Something that people at a party do, or that happens to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// In semitones.
    Key(i8),
    /// In percent.
    Speed(u8),
    ToggleGuide,
    /// This many presses of the key.
    Back(u8),
    Forward(u8),
    Skip,
    Pause,
    Play,
    Unplug,
    PlugIn,
}

impl Action {
    /// What it is without its numbers.
    pub fn kind(self) -> Discriminant<Self> {
        mem::discriminant(&self)
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) => write!(f, "key {key:+}"),
            Self::Speed(speed) => write!(f, "speed {speed}%"),
            Self::ToggleGuide => f.write_str("guide melody on or off"),
            Self::Back(times) => write!(f, "back, {times} times"),
            Self::Forward(times) => write!(f, "forward, {times} times"),
            Self::Skip => f.write_str("skip"),
            Self::Pause => f.write_str("pause"),
            Self::Play => f.write_str("play"),
            Self::Unplug => f.write_str("speaker taken away"),
            Self::PlugIn => f.write_str("speaker given back"),
        }
    }
}

/// Kinds of action, without the ones that end something.
pub const KINDS: usize = 8;

/// The actions of a run in their order, each with its time after the start. The same seed gives the same
/// ones, and every kind comes once before one comes again. What is taken away is always given back
/// before the end.
pub fn schedule(seed: u64, length: Duration) -> Vec<(Duration, Action)> {
    let mut rng = Rng::with_seed(seed);
    let mut steps = Vec::new();
    let mut kinds: Vec<usize> = Vec::new();
    let mut at = Duration::ZERO;
    loop {
        at += Duration::from_millis(rng.u64(5000..=15_000));
        // Shorter than the shortest time to the next action.
        let until = at + Duration::from_millis(rng.u64(1000..=4000));
        if until > length {
            return steps;
        }
        if kinds.is_empty() {
            kinds = (0..KINDS).collect();
            rng.shuffle(&mut kinds);
        }
        match kinds.pop().unwrap_or_default() {
            0 => steps.push((at, Action::Key(rng.i8(-12..=12)))),
            1 => steps.push((at, Action::Speed(rng.u8(50..=150)))),
            2 => steps.push((at, Action::ToggleGuide)),
            3 => steps.push((at, Action::Back(rng.u8(1..=6)))),
            4 => steps.push((at, Action::Forward(rng.u8(1..=6)))),
            5 => steps.push((at, Action::Skip)),
            6 => steps.extend([(at, Action::Pause), (until, Action::Play)]),
            _ => steps.extend([(at, Action::Unplug), (until, Action::PlugIn)]),
        }
    }
}
