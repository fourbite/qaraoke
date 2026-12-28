//! What is done to the songs during the run, and when.

use std::{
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
    /// Copies many songs into the folder, or takes them away again.
    ChangeSongs,
}

/// Kinds of action, with the two that end another one.
pub const KINDS: usize = 11;

impl Action {
    /// What it is without its numbers.
    pub fn kind(self) -> Discriminant<Self> {
        mem::discriminant(&self)
    }
}

/// Every kind of action once, with what ends it.
fn every_kind(rng: &mut Rng) -> [(Action, Option<Action>); 9] {
    [
        (Action::Key(rng.i8(-12..=12)), None),
        (Action::Speed(rng.u8(50..=150)), None),
        (Action::ToggleGuide, None),
        (Action::Back(rng.u8(1..=6)), None),
        (Action::Forward(rng.u8(1..=6)), None),
        (Action::Skip, None),
        (Action::Pause, Some(Action::Play)),
        (Action::Unplug, Some(Action::PlugIn)),
        (Action::ChangeSongs, None),
    ]
}

/// The actions of a run in their order, each with its time after the start. The same seed gives the same
/// ones, and every kind comes once before one comes again. What is taken away is always given back
/// before the end.
pub fn schedule(seed: u64, length: Duration) -> Vec<(Duration, Action)> {
    let mut rng = Rng::with_seed(seed);
    let mut steps = Vec::new();
    let mut at = Duration::ZERO;
    loop {
        let mut kinds = every_kind(&mut rng);
        rng.shuffle(&mut kinds);
        for (action, end) in kinds {
            at += Duration::from_millis(rng.u64(5000..=15_000));
            // Shorter than the shortest time to the next action.
            let until = at + Duration::from_millis(rng.u64(1000..=4000));
            if until > length {
                return steps;
            }
            steps.push((at, action));
            steps.extend(end.map(|end| (until, end)));
        }
    }
}
