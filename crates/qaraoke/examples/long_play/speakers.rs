//! A layer around the speakers, to take them away and to count their dropouts.

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use qaraoke::speakers::{Device, Speaker, Speakers};
use qaraoke_engine::{DropoutCount, Dropouts, OutputDevice, OutputError, SoundFont};

/// While it is taken away, an open speaker says that it is lost and no other one opens.
pub struct Removable {
    speakers: Box<dyn Speakers>,
    is_away: Arc<AtomicBool>,
    opened: Mutex<Vec<Dropouts>>,
}

impl Removable {
    pub fn new(speakers: impl Speakers + 'static) -> Self {
        Self {
            speakers: Box::new(speakers),
            is_away: Arc::default(),
            opened: Mutex::default(),
        }
    }

    fn opened(&self) -> MutexGuard<'_, Vec<Dropouts>> {
        self.opened.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn take_away(&self, is_away: bool) {
        self.is_away.store(is_away, Ordering::Relaxed);
    }

    /// Of all speakers so far, also the ones that are gone.
    pub fn dropouts(&self) -> DropoutCount {
        let mut sum = DropoutCount::default();
        for count in self.opened().iter().map(Dropouts::count) {
            sum.late += count.late;
            sum.slow += count.slow;
            sum.silent += count.silent;
            sum.reported += count.reported;
        }
        sum
    }
}

impl Speakers for Removable {
    fn open(&self, id: Option<&str>, sound_font: &SoundFont) -> Result<Speaker, OutputError> {
        if self.is_away.load(Ordering::Relaxed) {
            return Err(OutputError::NoDevice);
        }
        let Speaker { controls, device } = self.speakers.open(id, sound_font)?;
        self.opened().push(controls.dropouts().clone());
        let is_away = self.is_away.clone();
        Ok(Speaker {
            controls,
            device: Box::new(RemovableDevice { device, is_away }),
        })
    }

    fn list(&self) -> Vec<OutputDevice> {
        self.speakers.list()
    }
}

struct RemovableDevice {
    device: Box<dyn Device>,
    is_away: Arc<AtomicBool>,
}

impl Device for RemovableDevice {
    fn now(&self) -> Duration {
        self.device.now()
    }

    fn is_lost(&self) -> bool {
        self.is_away.load(Ordering::Relaxed) || self.device.is_lost()
    }

    fn about(&self) -> &OutputDevice {
        self.device.about()
    }
}
