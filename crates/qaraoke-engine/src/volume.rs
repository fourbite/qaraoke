//! How loud everything is. It belongs to the speaker and not to a song.

use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

/// In percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume(u8);

impl Volume {
    /// Goes to the nearest volume it can: 0 to 100 percent.
    pub fn new(percent: u8) -> Self {
        Self(percent.min(100))
    }

    pub fn percent(self) -> u8 {
        self.0
    }

    /// What a sample is multiplied by. Squared, because half the wave is heard as far more than half as
    /// loud.
    fn gain(self) -> f32 {
        (f32::from(self.0) / 100.0).powi(2)
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self(100)
    }
}

/// The end for the interface thread. The newest volume counts, so nothing has to wait in a queue.
pub(crate) struct Knob(Arc<AtomicU8>);

impl Knob {
    pub(crate) fn set(&self, volume: Volume) {
        self.0.store(volume.percent(), Ordering::Relaxed);
    }
}

/// The end for the audio callback.
pub(crate) struct Fader {
    percent: Arc<AtomicU8>,
    /// Follows the volume in small steps, because a jump would click.
    gain: f32,
    /// The biggest change from one frame to the next.
    step: f32,
}

/// From one end to the other, the fader takes 10 ms.
pub(crate) fn volume_channel(sample_rate: u32) -> (Knob, Fader) {
    let percent = Arc::new(AtomicU8::new(Volume::default().percent()));
    let fader = Fader {
        percent: Arc::clone(&percent),
        gain: Volume::default().gain(),
        step: 100.0 / sample_rate as f32,
    };
    (Knob(percent), fader)
}

impl Fader {
    fn target(&self) -> f32 {
        Volume::new(self.percent.load(Ordering::Relaxed)).gain()
    }

    /// Goes to the volume at once. Only for when there is no sound that could click.
    pub(crate) fn jump(&mut self) {
        self.gain = self.target();
    }

    pub(crate) fn apply(&mut self, left: &mut [f32], right: &mut [f32]) {
        let target = self.target();
        for (left, right) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain).clamp(-self.step, self.step);
            *left *= self.gain;
            *right *= self.gain;
        }
    }
}
