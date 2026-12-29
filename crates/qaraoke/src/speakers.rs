//! What the app asks of the audio devices of the computer. The tests have some that play to memory.

use std::time::Duration;

use qaraoke_engine::{Controls, Output, OutputError, SoundDevice, SoundFont, output_devices};

/// An open output with the player behind it.
pub struct Speaker {
    pub controls: Controls,
    pub device: Box<dyn Device>,
}

pub trait Device: Send {
    /// The time on the clock of the device.
    fn now(&self) -> Duration;
    fn is_lost(&self) -> bool;
    fn about(&self) -> &SoundDevice;
}

impl Device for Output {
    fn now(&self) -> Duration {
        Output::now(self)
    }

    fn is_lost(&self) -> bool {
        Output::is_lost(self)
    }

    // untested: only a real speaker has a name
    fn about(&self) -> &SoundDevice {
        self.device()
    }
}

/// Both can take a while, so nobody asks on the interface thread.
pub trait Speakers: Send + Sync {
    /// Opens the device with this id, or the one of the system when it does not work.
    fn open(&self, id: Option<&str>, sound_font: &SoundFont) -> Result<Speaker, OutputError>;
    /// The devices that are connected now.
    fn list(&self) -> Vec<SoundDevice>;
}

/// The devices of the computer the app runs on.
pub struct SystemSpeakers;

impl Speakers for SystemSpeakers {
    fn open(&self, id: Option<&str>, sound_font: &SoundFont) -> Result<Speaker, OutputError> {
        let (output, controls) = Output::open(id, sound_font)?;
        Ok(Speaker {
            controls,
            device: Box::new(output),
        })
    }

    fn list(&self) -> Vec<SoundDevice> {
        output_devices()
    }
}

#[test]
fn every_speaker_of_the_computer_has_an_id() {
    let speakers = SystemSpeakers.list();
    assert!(speakers.iter().all(|speaker| !speaker.id.is_empty()));
}
