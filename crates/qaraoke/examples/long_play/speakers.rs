//! A layer around the speakers, to take them away, to stay on one of them and to count their dropouts.

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use qaraoke::speakers::{Device, Speaker, Speakers};
use qaraoke_engine::{DropoutCount, Dropouts, OutputError, SoundDevice, SoundFont};

/// While it is taken away, an open speaker says that it is lost and no other one opens.
pub struct Removable {
    speakers: Box<dyn Speakers>,
    is_away: Arc<AtomicBool>,
    /// The id of the only one that may open. Without it, the player chooses.
    only: Option<String>,
    opened: Mutex<Vec<Opened>>,
}

struct Opened {
    dropouts: Dropouts,
    /// How many of the late ones somebody has seen.
    seen: u64,
    /// The frames in a buffer.
    buffer_size: Option<u32>,
}

impl Removable {
    pub fn new(speakers: impl Speakers + 'static) -> Self {
        Self {
            speakers: Box::new(speakers),
            is_away: Arc::default(),
            only: None,
            opened: Mutex::default(),
        }
    }

    /// Stays on the speaker with this name, when there is a name, whatever the system uses.
    pub fn only(mut self, name: Option<&str>) -> Result<Self, String> {
        if let Some(name) = name {
            let mut all = self.list().into_iter();
            let found = all.find(|device| device.name == name);
            let found = found.ok_or(format!("there is no speaker called {name}"))?;
            self.only = Some(found.id);
        }
        Ok(self)
    }

    fn opened(&self) -> MutexGuard<'_, Vec<Opened>> {
        self.opened.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn take_away(&self, is_away: bool) {
        self.is_away.store(is_away, Ordering::Relaxed);
    }

    /// The frames in a buffer of the speaker that opened last, when that is known.
    pub fn buffer_size(&self) -> Option<u32> {
        self.opened().last()?.buffer_size
    }

    /// Of all speakers so far, also the ones that are gone, with the lengths of the gaps that are new.
    pub fn dropouts(&self) -> (DropoutCount, Vec<Duration>) {
        let mut sum = DropoutCount::default();
        let mut gaps = Vec::new();
        for Opened { dropouts, seen, .. } in self.opened().iter_mut() {
            let count = dropouts.count();
            gaps.extend(dropouts.gaps(*seen..count.late));
            *seen = count.late;
            sum.late += count.late;
            sum.slow += count.slow;
            sum.silent += count.silent;
            sum.reported += count.reported;
        }
        (sum, gaps)
    }
}

impl Speakers for Removable {
    fn open(&self, id: Option<&str>, sound_font: &SoundFont) -> Result<Speaker, OutputError> {
        if self.is_away.load(Ordering::Relaxed) {
            return Err(OutputError::NoDevice);
        }
        let only = self.only.as_deref();
        let Speaker { controls, device } = self.speakers.open(only.or(id), sound_font)?;
        // The app plays on with the speaker of the system when the chosen one does not open.
        if only.is_some_and(|only| device.about().id != only) {
            return Err(OutputError::NoDevice);
        }
        self.opened().push(Opened {
            dropouts: controls.dropouts().clone(),
            seen: 0,
            buffer_size: device.buffer_size(),
        });
        let is_away = self.is_away.clone();
        Ok(Speaker {
            controls,
            device: Box::new(RemovableDevice { device, is_away }),
        })
    }

    fn list(&self) -> Vec<SoundDevice> {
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

    fn about(&self) -> &SoundDevice {
        self.device.about()
    }

    fn buffer_size(&self) -> Option<u32> {
        self.device.buffer_size()
    }
}
