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
    pub(crate) fn asked(&mut self, _asked_at: Duration, heard_at: Duration, length: Duration) {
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
            let time = Duration::from_millis(*time);
            watch.asked(time, time, LENGTH);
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

    /// One buffer, in microseconds: how long after the one before the device asked for it, and how long
    /// after the end of the one before it is heard.
    type Step = (u64, i64);

    /// How many of these buffers are late, when each has this many frames at 44,100 Hz.
    fn late_steps(frames: u64, steps: &[Step]) -> u64 {
        let dropouts = Dropouts::default();
        let mut watch = Watch::new(dropouts.clone());
        let length = Duration::from_nanos(frames * 1_000_000_000 / 44_100);
        let (mut asked_at, mut heard_at) = (Duration::from_secs(1), Duration::from_secs(2));
        watch.asked(asked_at, heard_at, length);
        for (asked_after, heard_after) in steps {
            asked_at += Duration::from_micros(*asked_after);
            heard_at += length;
            let moved = Duration::from_micros(heard_after.unsigned_abs());
            if *heard_after < 0 {
                heard_at -= moved;
            } else {
                heard_at += moved;
            }
            watch.asked(asked_at, heard_at, length);
        }
        dropouts.count().late
    }

    /// Measured on Bluetooth headphones, as are the next two.
    #[test]
    fn a_clock_that_moves_to_and_fro_is_no_dropout() {
        let normal = (11_600, 0);
        let there = [
            (11_700, 6600),
            (11_600, 6400),
            (11_700, 6100),
            (11_800, 5900),
        ];
        let back = [-6900, -6600, -6300, -6000, -5800].map(|heard| (11_600, heard));
        let steps = [&[normal; 3][..], &there, &[normal; 300], &back, &[normal]].concat();
        assert_eq!(late_steps(512, &steps), 0);
    }

    #[test]
    fn a_clock_that_moves_almost_a_whole_buffer_is_no_dropout() {
        let steps: Vec<Step> = (0..14)
            .map(|i| (7200 + i % 5 * 100, 6600 - i as i64 * 2900 / 13))
            .collect();
        assert_eq!(steps.last(), Some(&(7500, 3700)));
        assert_eq!(late_steps(320, &steps), 0);
    }

    #[test]
    fn sound_that_was_missing_is_a_dropout() {
        assert_eq!(
            late_steps(512, &[(11_600, 0), (65_300, 58_000), (11_600, 0)]),
            1
        );
        assert_eq!(
            late_steps(320, &[(9000, 9300), (7200, 0), (15_400, 15_500)]),
            2
        );
    }

    #[test]
    fn pieces_of_every_size_tell_a_clock_from_missing_sound() {
        for (frames, length) in [(320, 7256), (512, 11_610), (1024, 23_220)] {
            let moves = [(length + 400, 10_000), (length, -10_000), (length - 400, 0)];
            assert_eq!(late_steps(frames, &moves.repeat(20)), 0, "{frames}");
            let missing = [(length, 0), (2 * length, length as i64), (length, 0)];
            assert_eq!(late_steps(frames, &missing), 1, "{frames}");
        }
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
