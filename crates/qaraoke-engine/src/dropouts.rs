//! Counts the moments at which a listener hears a hole in the sound.
//!
//! The counting happens in the audio callback, so it is only a few atomic numbers.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

/// How often the sound of one speaker had a hole, by what was seen. One hole can be seen in more than one
/// way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DropoutCount {
    /// The device asked too late: the sound before had ended already.
    pub late: u64,
    /// The sound took longer to make than it lasts.
    pub slow: u64,
    /// There was nothing to give, because the player had failed.
    pub silent: u64,
    /// The system said that the sound did not come in time.
    pub reported: u64,
}

impl DropoutCount {
    pub fn total(self) -> u64 {
        self.late + self.slow + self.silent + self.reported
    }
}

/// Reads what the audio callback counts, from any thread and also after the speaker is gone.
#[derive(Clone, Default)]
pub struct Dropouts(Arc<Counts>);

#[derive(Default)]
struct Counts {
    late: AtomicU64,
    slow: AtomicU64,
    silent: AtomicU64,
    reported: AtomicU64,
}

impl Dropouts {
    pub fn count(&self) -> DropoutCount {
        let Counts {
            late,
            slow,
            silent,
            reported,
        } = &*self.0;
        DropoutCount {
            late: late.load(Ordering::Relaxed),
            slow: slow.load(Ordering::Relaxed),
            silent: silent.load(Ordering::Relaxed),
            reported: reported.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn made(&self, sound: Duration, took: Duration) {
        if took > sound {
            self.0.slow.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub(crate) fn was_silent(&self) {
        self.0.silent.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn was_reported(&self) {
        self.0.reported.fetch_add(1, Ordering::Relaxed);
    }
}

/// Looks whether each buffer follows the one before.
pub(crate) struct Watch {
    dropouts: Dropouts,
    /// When the last buffer ends. `None` before the first.
    heard_until: Option<Duration>,
}

impl Watch {
    pub(crate) fn new(dropouts: Dropouts) -> Self {
        Self {
            dropouts,
            heard_until: None,
        }
    }

    /// The times come from the device and are not exact. A device that misses a buffer comes a whole one
    /// later, so half of one tells the two apart.
    pub(crate) fn asked(&mut self, heard_at: Duration, length: Duration) {
        let heard_until = self.heard_until.replace(heard_at + length);
        if heard_until.is_some_and(|end| heard_at > end + length / 2) {
            self.dropouts.0.late.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: Duration = Duration::from_millis(10);

    /// Asks for a buffer at each of these times, in milliseconds.
    fn late(times: &[u64]) -> u64 {
        let dropouts = Dropouts::default();
        let mut watch = Watch::new(dropouts.clone());
        for time in times {
            watch.asked(Duration::from_millis(*time), LENGTH);
        }
        assert_eq!(dropouts.count().total(), dropouts.count().late);
        dropouts.count().late
    }

    #[test]
    fn a_buffer_that_does_not_follow_the_one_before_is_a_dropout() {
        assert_eq!(late(&[500, 510, 520]), 0);
        assert_eq!(late(&[500, 510, 530]), 1);
        // One hole is one dropout, however long.
        assert_eq!(late(&[500, 900, 910, 920]), 1);
        assert_eq!(late(&[500, 520, 540]), 2);
    }

    #[test]
    fn the_clock_of_a_device_may_shake() {
        assert_eq!(late(&[500, 515, 520, 535]), 0);
        assert_eq!(late(&[500, 516]), 1);
    }

    #[test]
    fn sound_that_takes_longer_than_it_lasts_is_a_dropout() {
        let dropouts = Dropouts::default();
        dropouts.made(LENGTH, LENGTH);
        assert_eq!(dropouts.count(), DropoutCount::default());
        dropouts.made(LENGTH, LENGTH + Duration::from_nanos(1));
        assert_eq!(dropouts.count().slow, 1);
        assert_eq!(dropouts.count().total(), 1);
    }

    #[test]
    fn every_kind_counts() {
        let count = DropoutCount {
            late: 1,
            slow: 20,
            silent: 300,
            reported: 4000,
        };
        assert_eq!(count.total(), 4321);
    }
}
