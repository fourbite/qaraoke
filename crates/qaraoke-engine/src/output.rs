//! Plays through an audio device of the system.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use cpal::{
    Device, ErrorKind, Host, Stream, StreamConfig, StreamInstant,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use qaraoke_song::{Catcher, catch};
use rustysynth::SynthesizerError;

use crate::{
    dropouts::Dropouts,
    renderer::{Controls, Renderer, connect},
    sound_font::SoundFont,
};

/// A device asks for sound many times a second. One that has not for this long is gone, also when the
/// system never says so. A wireless speaker may take a second or two to start.
const SILENCE: Duration = Duration::from_secs(5);

/// An open audio device. The sound stops when this is dropped.
pub struct Output {
    stream: Stream,
    device: OutputDevice,
    signs: Signs,
}

/// A device that can play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputDevice {
    /// The same each time the device is connected.
    pub id: String,
    /// What the system calls it.
    pub name: String,
}

impl OutputDevice {
    fn new(device: &Device) -> Result<Self, cpal::Error> {
        let id = device.id()?.to_string();
        let name = match device.description() {
            Ok(description) => description.name().to_owned(),
            Err(_) => id.clone(),
        };
        Ok(Self { id, name })
    }
}

/// The devices that are connected now. This asks each of them, so it can take a moment.
pub fn output_devices() -> Vec<OutputDevice> {
    let devices = cpal::default_host().output_devices();
    let devices = devices.into_iter().flatten();
    devices
        .filter_map(|device| OutputDevice::new(&device).ok())
        .collect()
}

/// What the audio thread says about the device.
#[derive(Clone, Default)]
struct Signs {
    is_lost: Arc<AtomicBool>,
    /// When the last sound that the device asked for is heard, in nanoseconds of its clock.
    heard_at: Arc<AtomicU64>,
    dropouts: Dropouts,
}

impl Signs {
    fn new(dropouts: Dropouts) -> Self {
        Self {
            dropouts,
            ..Self::default()
        }
    }

    fn says(&self, kind: ErrorKind) {
        if kind == ErrorKind::Xrun {
            self.dropouts.was_reported();
        }
        self.is_lost.fetch_or(ends_stream(kind), Ordering::Relaxed);
    }

    fn asked_for_sound(&self, heard_at: Duration) {
        let nanos = u64::try_from(heard_at.as_nanos()).unwrap_or(u64::MAX);
        self.heard_at.store(nanos, Ordering::Relaxed);
    }

    fn is_lost(&self, now: Duration) -> bool {
        let heard_at = Duration::from_nanos(self.heard_at.load(Ordering::Relaxed));
        self.is_lost.load(Ordering::Relaxed) || now > heard_at + SILENCE
    }
}

impl Output {
    /// Opens the device with this id. When it is away or does not work, or without an id, the one that
    /// the system uses.
    pub fn open(id: Option<&str>, sound_font: &SoundFont) -> Result<(Self, Controls), OutputError> {
        let host = cpal::default_host();
        let chosen = id.and_then(|id| host.device_by_id(&id.parse().ok()?));
        if let Some(Ok(opened)) = chosen.map(|device| Self::open_device(&device, sound_font)) {
            return Ok(opened);
        }
        let device = host.default_output_device().ok_or(OutputError::NoDevice)?;
        // untested: only a real speaker opens
        let (output, controls) = Self::open_default(&host, &device, sound_font)?;
        // The system may have moved on while this one was opened, and nobody would say so.
        let default = host.default_output_device();
        if default
            .and_then(|device| OutputDevice::new(&device).ok())
            .as_ref()
            != Some(&output.device)
        {
            output.signs.is_lost.store(true, Ordering::Relaxed);
        }
        Ok((output, controls))
    }

    /// After a speaker was away, Windows can refuse its default one from then on, with an error about
    /// threads. The device that it stands for opens even then.
    // untested: only a real speaker can be refused. `packaging/windows/try-setup.ps1` takes one away
    fn open_default(
        host: &Host,
        device: &Device,
        sound_font: &SoundFont,
    ) -> Result<(Self, Controls), OutputError> {
        Self::open_device(device, sound_font).or_else(|error| {
            let itself = device.id().ok().and_then(|id| host.device_by_id(&id));
            Self::open_device(&itself.ok_or(error)?, sound_font)
        })
    }

    fn open_device(
        device: &Device,
        sound_font: &SoundFont,
    ) -> Result<(Self, Controls), OutputError> {
        let config = device.default_output_config()?;
        let (renderer, controls) = connect(sound_font, config.sample_rate())?;
        let signs = Signs::new(controls.dropouts().clone());
        let output = Self {
            stream: build_stream(device, config.into(), renderer, &signs)?,
            device: OutputDevice::new(device)?,
            signs,
        };
        output.signs.asked_for_sound(output.now());
        output.stream.play()?;
        Ok((output, controls))
    }

    /// The one that plays, which may not be the one that was asked for.
    pub fn device(&self) -> &OutputDevice {
        &self.device
    }

    /// The time now on the clock of the device, for [`Controls::position`].
    pub fn now(&self) -> Duration {
        since_start(self.stream.now())
    }

    /// The device is gone or the sound has failed. Only a new output plays again.
    pub fn is_lost(&self) -> bool {
        self.signs.is_lost(self.now())
    }
}

fn build_stream(
    device: &Device,
    config: StreamConfig,
    mut renderer: Renderer,
    signs: &Signs,
) -> Result<Stream, cpal::Error> {
    let (signs, listener) = (signs.clone(), signs.clone());
    let opened = Instant::now();
    device.build_output_stream(
        config,
        move |samples: &mut [f32], info| {
            // The time of the call that comes with the sound cannot say this. On macOS it is the one at which the
            // sound is heard, less a fixed delay, so it moves with the clock of the device.
            let asked_at = opened.elapsed();
            let heard_at = since_start(info.timestamp().playback);
            signs.asked_for_sound(heard_at);
            let length = length_of(samples.len(), config);
            fill(samples, &signs, |samples| {
                renderer.render_asked(samples, config.channels, asked_at, heard_at);
            });
            signs
                .dropouts
                .made(length, opened.elapsed().saturating_sub(asked_at));
        },
        move |error| listener.says(error.kind()),
        None,
    )
}

fn length_of(samples: usize, config: StreamConfig) -> Duration {
    // A panic here would end the app, because this runs outside of `catch`.
    let channels = u64::from(config.channels.max(1));
    let a_second = u64::from(config.sample_rate) * channels;
    Duration::from_nanos(samples as u64 * 1_000_000_000 / a_second)
}

/// Our code does not panic, and notes that make the synthesizer panic are left out. If one is missed,
/// the party goes on: silence, and the interface can open the output again.
fn fill(samples: &mut [f32], signs: &Signs, render: impl FnOnce(&mut [f32])) {
    if !signs.is_lost.load(Ordering::Relaxed) {
        if catch(Catcher::AudioCallback, || render(samples)).is_some() {
            return;
        }
        signs.is_lost.store(true, Ordering::Relaxed);
        signs.dropouts.was_silent();
    }
    samples.fill(0.0);
}

/// The other kinds are notes about a stream that plays on. So is `DeviceChanged`, on macOS, but it plays
/// on another device then, which has a delay of its own. Windows ends the stream at that moment.
fn ends_stream(kind: ErrorKind) -> bool {
    !matches!(kind, ErrorKind::Xrun | ErrorKind::RealtimeDenied)
}

fn since_start(instant: StreamInstant) -> Duration {
    instant.duration_since(StreamInstant::ZERO)
}

#[derive(Debug)]
pub enum OutputError {
    NoDevice,
    Device(cpal::Error),
    /// The device works at a rate the synthesizer cannot follow.
    Synthesizer(SynthesizerError),
}

impl From<cpal::Error> for OutputError {
    fn from(error: cpal::Error) -> Self {
        Self::Device(error)
    }
}

impl From<SynthesizerError> for OutputError {
    fn from(error: SynthesizerError) -> Self {
        Self::Synthesizer(error)
    }
}

impl fmt::Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => f.write_str("there is no audio device"),
            Self::Device(error) => write!(f, "the audio device does not work: {error}"),
            Self::Synthesizer(error) => write!(f, "the synthesizer cannot start: {error}"),
        }
    }
}

impl std::error::Error for OutputError {}

#[cfg(test)]
mod tests {
    use qaraoke_song::Music;

    use super::*;
    use crate::{
        Command, State,
        sounds::{midi, sound_font_bytes},
    };

    #[test]
    fn a_panic_becomes_silence_and_a_lost_output() {
        let signs = Signs::default();
        let mut samples = [9.0; 4];
        fill(&mut samples, &signs, |samples| samples.fill(0.5));
        assert_eq!(samples, [0.5; 4]);
        assert!(!signs.is_lost.load(Ordering::Relaxed));
        assert_eq!(signs.dropouts.count().total(), 0);

        fill(&mut samples, &signs, |_| panic!("made by the test"));
        assert_eq!(samples, [0.0; 4]);
        assert!(signs.is_lost.load(Ordering::Relaxed));
        assert_eq!(signs.dropouts.count().silent, 1);

        // What panicked is not asked again.
        samples.fill(9.0);
        fill(&mut samples, &signs, |samples| samples.fill(0.5));
        assert_eq!(samples, [0.0; 4]);
        assert_eq!(signs.dropouts.count().total(), 1);
    }

    #[test]
    fn an_overload_is_a_dropout_and_the_stream_goes_on() {
        let dropouts = Dropouts::default();
        let signs = Signs::new(dropouts.clone());
        signs.says(ErrorKind::RealtimeDenied);
        assert_eq!(dropouts.count().total(), 0);
        signs.says(ErrorKind::Xrun);
        assert!(!signs.is_lost.load(Ordering::Relaxed));
        signs.says(ErrorKind::DeviceChanged);
        assert!(signs.is_lost.load(Ordering::Relaxed));
        // It stays lost.
        signs.says(ErrorKind::Xrun);
        assert!(signs.is_lost.load(Ordering::Relaxed));
        assert_eq!(dropouts.count().reported, 2);
        assert_eq!(dropouts.count().total(), 2);
    }

    #[test]
    fn a_buffer_lasts_as_long_as_its_frames() {
        let config = StreamConfig {
            channels: 2,
            sample_rate: 48_000,
            buffer_size: cpal::BufferSize::Default,
        };
        assert_eq!(length_of(960, config), Duration::from_millis(10));
        // The audio callback asks, and must not panic whatever the device says.
        let config = StreamConfig {
            channels: 0,
            ..config
        };
        assert_eq!(length_of(480, config), Duration::from_millis(10));
    }

    #[test]
    fn only_some_errors_end_the_sound() {
        assert!(ends_stream(ErrorKind::DeviceNotAvailable));
        assert!(ends_stream(ErrorKind::StreamInvalidated));
        assert!(ends_stream(ErrorKind::DeviceChanged));
        assert!(!ends_stream(ErrorKind::Xrun));
        assert!(!ends_stream(ErrorKind::RealtimeDenied));
    }

    #[test]
    fn a_device_that_stops_asking_for_sound_is_lost() {
        let signs = Signs::default();
        let at = Duration::from_secs(100);
        signs.asked_for_sound(at);
        // The sound of a slow speaker is heard later than now.
        assert!(!signs.is_lost(at - Duration::from_secs(1)));
        assert!(!signs.is_lost(at + SILENCE));
        assert!(signs.is_lost(at + SILENCE + Duration::from_nanos(1)));
        signs.asked_for_sound(at + SILENCE);
        assert!(!signs.is_lost(at + SILENCE * 2));
    }

    #[test]
    #[ignore = "needs an audio device: run it by hand with --ignored"]
    fn a_device_is_opened_by_its_id_and_an_unknown_one_is_the_default() {
        let sound_font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
        let (default, _controls) = Output::open(None, &sound_font).unwrap();
        for device in output_devices() {
            println!("{device:?}");
        }
        assert!(output_devices().contains(default.device()));
        for id in [&default.device().id, "coreaudio:nobody", "nothing"] {
            let (output, _controls) = Output::open(Some(id), &sound_font).unwrap();
            assert_eq!(output.device(), default.device());
            assert!(!output.is_lost());
        }
    }

    #[test]
    fn errors_say_what_is_wrong() {
        let device = cpal::Error::from(ErrorKind::DeviceBusy);
        let errors = [
            (OutputError::NoDevice, "there is no audio device"),
            (device.into(), "the audio device does not work: "),
            (
                SynthesizerError::SampleRateOutOfRange(8000).into(),
                "the synthesizer cannot start: ",
            ),
        ];
        for (error, text) in errors {
            assert!(error.to_string().starts_with(text), "{error}");
        }
    }

    #[test]
    #[ignore = "needs an audio device: run it by hand with --ignored --nocapture"]
    fn letting_go_of_the_default_device_takes_this_long() {
        let sound_font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
        for _ in 0..10 {
            let (output, controls) = Output::open(None, &sound_font).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            let start = std::time::Instant::now();
            drop((output, controls));
            println!("{:.2?}", start.elapsed());
        }
    }

    #[test]
    #[ignore = "needs an audio device: run it by hand with --ignored"]
    fn plays_through_the_default_device() {
        let bytes = sound_font_bytes();
        let sound_font = SoundFont::read(&bytes[..]).unwrap();
        let (output, mut controls) = Output::open(None, &sound_font).unwrap();
        // As quiet as it gets.
        let song = midi(&[(0, &[0x90, 60, 1]), (500, &[0x80, 60, 0])]);
        let music = Music::from_midi(&song).unwrap();
        let music_length = music.duration();
        controls.send(Command::Load(Arc::new(music))).unwrap();
        controls.send(Command::Play).unwrap();

        let mut last = Duration::ZERO;
        let mut places = 0;
        for _ in 0..500 {
            std::thread::sleep(Duration::from_millis(10));
            let position = controls.position(output.now());
            assert!(position >= last);
            places += usize::from(position > last);
            last = position;
            if controls.state() == State::Ended && last == music_length {
                break;
            }
        }
        assert_eq!(last, music_length);
        assert!(places > 10, "only {places} places on the way");
        assert_eq!(controls.state(), State::Ended);
        assert!(!output.is_lost());
    }
}
