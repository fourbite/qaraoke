//! What a speaker and a microphone have in common.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use cpal::{Device, ErrorKind, StreamInstant, traits::DeviceTrait};

/// A device works many times a second. One that has not for this long is gone, also when the system never
/// says so. A wireless one may take a second or two to start.
const SILENCE: Duration = Duration::from_secs(5);

/// A speaker or a microphone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundDevice {
    /// The same each time the device is connected.
    pub id: String,
    /// What the system calls it.
    pub name: String,
}

impl SoundDevice {
    pub(crate) fn new(device: &Device) -> Result<Self, cpal::Error> {
        let id = device.id()?.to_string();
        let name = match device.description() {
            Ok(description) => description.name().to_owned(),
            // untested: only a real device can keep its name to itself
            Err(_) => id.clone(),
        };
        Ok(Self { id, name })
    }

    // untested: the computers of the tests may have none
    pub(crate) fn all(devices: Result<impl Iterator<Item = Device>, cpal::Error>) -> Vec<Self> {
        let devices = devices.into_iter().flatten();
        devices
            .filter_map(|device| Self::new(&device).ok())
            .collect()
    }
}

/// What the audio thread says about the device.
#[derive(Clone, Default)]
pub(crate) struct Signs {
    has_failed: Arc<AtomicBool>,
    /// The time of the last sound, in nanoseconds of the clock of the device.
    last_sound: Arc<AtomicU64>,
}

impl Signs {
    pub fn says(&self, kind: ErrorKind) {
        self.has_failed
            .fetch_or(ends_stream(kind), Ordering::Relaxed);
    }

    pub fn fail(&self) {
        self.has_failed.store(true, Ordering::Relaxed);
    }

    pub fn has_failed(&self) -> bool {
        self.has_failed.load(Ordering::Relaxed)
    }

    pub fn had_sound(&self, at: Duration) {
        let nanos = u64::try_from(at.as_nanos()).unwrap_or(u64::MAX);
        self.last_sound.store(nanos, Ordering::Relaxed);
    }

    pub fn is_lost(&self, now: Duration) -> bool {
        let last_sound = Duration::from_nanos(self.last_sound.load(Ordering::Relaxed));
        self.has_failed() || now > last_sound + SILENCE
    }
}

/// The other kinds are notes about a stream that goes on. So is `DeviceChanged`, on macOS, but it plays
/// on another device then, which has a delay of its own. Windows ends the stream at that moment.
fn ends_stream(kind: ErrorKind) -> bool {
    !matches!(kind, ErrorKind::Xrun | ErrorKind::RealtimeDenied)
}

pub(crate) fn since_start(instant: StreamInstant) -> Duration {
    instant.duration_since(StreamInstant::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_some_errors_end_the_sound() {
        assert!(ends_stream(ErrorKind::DeviceNotAvailable));
        assert!(ends_stream(ErrorKind::StreamInvalidated));
        assert!(ends_stream(ErrorKind::DeviceChanged));
        assert!(!ends_stream(ErrorKind::Xrun));
        assert!(!ends_stream(ErrorKind::RealtimeDenied));
    }

    #[test]
    fn a_device_that_stops_working_is_lost() {
        let signs = Signs::default();
        let at = Duration::from_secs(100);
        signs.had_sound(at);
        // The sound of a slow speaker is heard later than now.
        assert!(!signs.is_lost(at - Duration::from_secs(1)));
        assert!(!signs.is_lost(at + SILENCE));
        assert!(signs.is_lost(at + SILENCE + Duration::from_nanos(1)));
        signs.had_sound(at + SILENCE);
        assert!(!signs.is_lost(at + SILENCE * 2));
    }

    #[test]
    fn a_time_counts_from_the_start_of_the_clock() {
        let time = since_start(StreamInstant::new(3, 500_000_000));
        assert_eq!(time, Duration::from_millis(3500));
    }

    #[test]
    fn a_failure_stays() {
        let signs = Signs::default();
        signs.says(ErrorKind::Xrun);
        assert!(!signs.is_lost(Duration::ZERO));
        signs.says(ErrorKind::DeviceChanged);
        signs.says(ErrorKind::Xrun);
        assert!(signs.is_lost(Duration::ZERO));

        let signs = Signs::default();
        signs.fail();
        assert!(signs.has_failed() && signs.is_lost(Duration::ZERO));
    }
}
