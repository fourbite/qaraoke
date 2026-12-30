//! Plays through an audio device of the system.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};

use cpal::{
    BufferSize, Device, ErrorKind, Host, Stream, StreamConfig, SupportedBufferSize,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use qaraoke_song::{Catcher, catch};
use rustysynth::SynthesizerError;

use crate::{
    device::{Signs, SoundDevice, host, since_start, stream_config},
    dropouts::Dropouts,
    renderer::{Controls, Renderer, connect},
    sound_font::SoundFont,
};

/// The frames in a buffer on macOS. Its sound service can wake up some milliseconds late when the computer is very
/// busy, and the 512 frames that it chooses itself have no room for that.
const LARGE: u32 = 2048;

/// An open audio device. The sound stops when this is dropped.
pub struct Output {
    stream: Stream,
    device: SoundDevice,
    signs: Signs,
    _watch: Option<Sender<()>>,
}

/// The devices that are connected now. This asks each of them, so it can take a moment.
// untested: the computers of the tests may have none
pub fn output_devices() -> Vec<SoundDevice> {
    let mut devices = SoundDevice::all(host().output_devices());
    devices.retain(|device| !device.is_nothing());
    devices
}

impl Output {
    /// Opens the device with this id. When it is away or does not work, or without an id, the one that
    /// the system uses.
    pub fn open(id: Option<&str>, sound_font: &SoundFont) -> Result<(Self, Controls), OutputError> {
        let host = host(); // untested: on a computer with a speaker, a test would open it
        let chosen = id.and_then(|id| host.device_by_id(&id.parse().ok()?));
        if let Some(Ok(opened)) = chosen.map(|device| Self::open_device(&device, sound_font)) {
            return Ok(opened);
        }
        let device = host.default_output_device().ok_or(OutputError::NoDevice)?;
        // untested: only a real speaker opens
        let (output, controls) = Self::open_default(&host, &device, sound_font)?;
        // The system may have moved on while this one was opened, and nobody would say so.
        let default = host.default_output_device();
        // untested: only a real speaker gets here
        if default
            .and_then(|device| SoundDevice::new(&device).ok())
            .as_ref()
            != Some(&output.device)
        {
            // untested: only a real speaker can change in that moment
            output.signs.fail();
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

    // untested: only a real speaker opens
    fn open_device(
        device: &Device,
        sound_font: &SoundFont,
    ) -> Result<(Self, Controls), OutputError> {
        let about = SoundDevice::new(device).map_err(OutputError::from);
        let about = about.and_then(a_speaker)?;
        let supported = device.default_output_config()?;
        let config = stream_config(device, supported.config());
        // On Windows a size only makes a longer queue, and the system still asks every 10 ms. The sound server of
        // Linux has a size of its own.
        let large = large_buffer(supported.buffer_size(), config.sample_rate)
            .filter(|_| cfg!(target_os = "macos"));
        let opened = large.and_then(|buffer_size| {
            let config = StreamConfig {
                buffer_size,
                ..config
            };
            Self::open_with(device, about.clone(), config, sound_font).ok()
        });
        opened.map_or_else(
            || Self::open_with(device, about.clone(), config, sound_font),
            Ok,
        )
    }

    // untested: only a real speaker opens
    fn open_with(
        device: &Device,
        about: SoundDevice,
        config: StreamConfig,
        sound_font: &SoundFont,
    ) -> Result<(Self, Controls), OutputError> {
        let (renderer, controls) = connect(sound_font, config.sample_rate)?;
        let dropouts = controls.dropouts().clone();
        let started = Self::start(device, about, config, renderer, dropouts);
        started
            .map(|output| (output, controls))
            .map_err(OutputError::from)
    }

    // untested: only a real speaker starts
    fn start(
        device: &Device,
        about: SoundDevice,
        config: StreamConfig,
        renderer: Renderer,
        dropouts: Dropouts,
    ) -> Result<Self, cpal::Error> {
        let signs = Signs::default();
        let output = Self {
            stream: build_stream(device, config, renderer, &signs, dropouts)?,
            _watch: about.watch(&signs, is_there),
            device: about,
            signs,
        };
        output.signs.had_sound(output.now());
        let started = output.stream.play();
        started.map(|()| output)
    }

    /// The one that plays, which may not be the one that was asked for.
    // untested: only a real speaker has one
    pub fn device(&self) -> &SoundDevice {
        &self.device
    }

    /// The time now on the clock of the device, for [`Controls::position`].
    // untested: only a real speaker has a clock
    pub fn now(&self) -> Duration {
        since_start(self.stream.now())
    }

    /// The frames in a buffer that the device really has, which may not be what it was asked for.
    // untested: only a real speaker has buffers
    pub fn buffer_size(&self) -> Option<u32> {
        self.stream.buffer_size().ok()
    }

    /// The device is gone or the sound has failed. Only a new output plays again.
    // untested: `Signs` has the tests
    pub fn is_lost(&self) -> bool {
        self.signs.is_lost(self.now())
    }
}

/// The size of the buffers to ask for, or `None` for the one that the system chooses: the nearest to
/// [`LARGE`] that the speaker allows.
fn large_buffer(supported: &SupportedBufferSize, sample_rate: u32) -> Option<BufferSize> {
    let SupportedBufferSize::Range { min, max } = *supported else {
        return None;
    };
    // At a lower rate each frame lasts longer, and a new key would be heard later.
    let wanted = (u64::from(LARGE) * u64::from(sample_rate) / 44_100).min(LARGE.into()) as u32;
    // With 2,000 and 2,016 frames, macOS never came back from starting the speaker. Every power of two worked.
    let sizes = (0..u32::BITS).map(|power| 1 << power);
    sizes
        .filter(|size| (min..=max).contains(size))
        .min_by_key(|size| size.abs_diff(wanted))
        .map(BufferSize::Fixed)
}

/// When the first frame of a buffer is heard. The time that macOS gives has the wait for the buffer in it, and cpal
/// adds the length of the buffer once more.
fn heard_at(playback: Duration, added: Duration) -> Duration {
    // untested: here, the CI on macOS runs the other side
    if cfg!(target_os = "macos") {
        playback.saturating_sub(added)
    } else {
        playback
    }
}

/// What cpal adds: the buffer that the device says it has, also when it asks for less at a time, as Bluetooth
/// headphones can. Only when the device does not say it, which is 0 here, cpal takes what was asked for.
fn added_by_cpal(says: u32, samples: usize, config: StreamConfig) -> Duration {
    let samples = match says {
        0 => samples,
        frames => frames as usize * usize::from(config.channels.max(1)),
    };
    length_of(samples, config)
}

fn a_speaker(device: SoundDevice) -> Result<SoundDevice, OutputError> {
    if device.is_nothing() {
        Err(OutputError::NoDevice)
    } else {
        Ok(device)
    }
}

// untested: the computers of the tests may have none
fn is_there(id: &str) -> bool {
    let id = id.parse().ok();
    id.is_some_and(|id| host().device_by_id(&id).is_some())
}

// untested: only a real speaker calls these
fn build_stream(
    device: &Device,
    config: StreamConfig,
    mut renderer: Renderer,
    signs: &Signs,
    dropouts: Dropouts,
) -> Result<Stream, cpal::Error> {
    let (signs, listener) = (signs.clone(), signs.clone());
    let reported = dropouts.clone();
    let opened = Instant::now();
    let says = Arc::new(AtomicU32::new(0));
    let said = says.clone();
    let stream = device.build_output_stream(
        config,
        move |samples: &mut [f32], info| {
            // The time of the call that comes with the sound cannot say this. On macOS it is the one at which the
            // sound is heard, less a fixed delay, so it moves with the clock of the device.
            let asked_at = opened.elapsed();
            let length = length_of(samples.len(), config);
            let added = added_by_cpal(says.load(Ordering::Relaxed), samples.len(), config);
            let heard_at = heard_at(since_start(info.timestamp().playback), added);
            signs.had_sound(heard_at);
            fill(samples, &signs, &dropouts, |samples| {
                renderer.render_asked(samples, config.channels, asked_at, heard_at);
            });
            dropouts.made(length, opened.elapsed().saturating_sub(asked_at));
        },
        move |error| hear_error(error.kind(), &listener, &reported),
        None,
    )?;
    // cpal has read it once too, just now. The first call for sound comes only after `play`.
    said.store(stream.buffer_size().unwrap_or(0), Ordering::Relaxed);
    Ok(stream)
}

fn hear_error(kind: ErrorKind, signs: &Signs, dropouts: &Dropouts) {
    if kind == ErrorKind::Xrun {
        dropouts.was_reported();
    }
    signs.says(kind);
}

fn length_of(samples: usize, config: StreamConfig) -> Duration {
    // A panic here would end the app, because this runs outside of `catch`.
    let channels = u64::from(config.channels.max(1));
    let a_second = u64::from(config.sample_rate) * channels;
    Duration::from_nanos(samples as u64 * 1_000_000_000 / a_second)
}

/// Our code does not panic, and notes that make the synthesizer panic are left out. If one is missed,
/// the party goes on: silence, and the interface can open the output again.
fn fill(samples: &mut [f32], signs: &Signs, dropouts: &Dropouts, render: impl FnOnce(&mut [f32])) {
    if !signs.has_failed() {
        if catch(Catcher::AudioCallback, || render(samples)).is_some() {
            return;
        }
        signs.fail();
        dropouts.was_silent();
    }
    samples.fill(0.0);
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
    use std::sync::Arc;

    use qaraoke_song::Music;

    use super::*;
    use crate::{
        Command, State,
        sounds::{midi, sound_font_bytes},
    };

    #[test]
    fn a_panic_becomes_silence_and_a_lost_output() {
        let (signs, dropouts) = (Signs::default(), Dropouts::default());
        let mut samples = [9.0; 4];
        fill(&mut samples, &signs, &dropouts, |samples| samples.fill(0.5));
        assert_eq!(samples, [0.5; 4]);
        assert!(!signs.has_failed());
        assert_eq!(dropouts.count().total(), 0);

        fill(&mut samples, &signs, &dropouts, |_| {
            panic!("made by the test")
        });
        assert_eq!(samples, [0.0; 4]);
        assert!(signs.has_failed());
        assert_eq!(dropouts.count().silent, 1);

        // What panicked is not asked again.
        samples.fill(9.0);
        fill(&mut samples, &signs, &dropouts, |samples| samples.fill(0.5));
        assert_eq!(samples, [0.0; 4]);
        assert_eq!(dropouts.count().total(), 1);
    }

    #[test]
    fn an_overload_is_a_dropout_and_the_stream_goes_on() {
        let (signs, dropouts) = (Signs::default(), Dropouts::default());
        hear_error(ErrorKind::RealtimeDenied, &signs, &dropouts);
        assert_eq!(dropouts.count().total(), 0);
        hear_error(ErrorKind::Xrun, &signs, &dropouts);
        assert!(!signs.has_failed());
        hear_error(ErrorKind::DeviceChanged, &signs, &dropouts);
        assert!(signs.has_failed());
        hear_error(ErrorKind::Xrun, &signs, &dropouts);
        assert_eq!(dropouts.count().reported, 2);
        assert_eq!(dropouts.count().total(), 2);
    }

    #[test]
    fn the_server_without_a_speaker_has_no_device() {
        let open = |id: &str| {
            let (id, name) = (id.to_owned(), String::new());
            a_speaker(SoundDevice { id, name })
        };
        assert!(open("pulseaudio:speaker").is_ok());
        let nothing = open("pulseaudio:auto_null");
        assert!(matches!(nothing, Err(OutputError::NoDevice)));
    }

    #[test]
    fn every_speaker_has_an_id() {
        assert!(output_devices().iter().all(|it| !it.id.is_empty()));
    }

    fn size(min: u32, max: u32, sample_rate: u32) -> Option<BufferSize> {
        large_buffer(&SupportedBufferSize::Range { min, max }, sample_rate)
    }

    #[test]
    fn the_buffer_is_the_nearest_to_2048_frames_that_the_speaker_allows() {
        // The speaker of a MacBook Pro.
        assert_eq!(size(15, 4096, 48_000), Some(BufferSize::Fixed(2048)));
        assert_eq!(size(2048, 2048, 48_000), Some(BufferSize::Fixed(2048)));
        // The range ends below, or starts above.
        assert_eq!(size(15, 1024, 48_000), Some(BufferSize::Fixed(1024)));
        assert_eq!(size(4096, 8192, 48_000), Some(BufferSize::Fixed(4096)));
        let unknown = SupportedBufferSize::Unknown;
        assert_eq!(large_buffer(&unknown, 48_000), None);
    }

    /// With 2,000 and 2,016 frames, macOS never came back from starting the speaker.
    #[test]
    fn the_buffer_is_always_a_power_of_two() {
        assert_eq!(size(15, 2047, 48_000), Some(BufferSize::Fixed(1024)));
        assert_eq!(size(2049, 5000, 48_000), Some(BufferSize::Fixed(4096)));
        assert_eq!(size(2000, 2047, 48_000), None);
        assert_eq!(size(4096, 15, 48_000), None);
        assert_eq!(size(0, 0, 48_000), None);
    }

    /// Headphones have a low rate while their microphone is on, and 2,048 frames would be 128 ms there.
    #[test]
    fn a_buffer_at_a_low_rate_lasts_no_longer() {
        for (rate, frames) in [
            (8000, 256),
            (16_000, 512),
            (24_000, 1024),
            (44_100, 2048),
            (96_000, 2048),
            (u32::MAX, 2048),
        ] {
            assert_eq!(
                size(1, 4096, rate),
                Some(BufferSize::Fixed(frames)),
                "{rate}"
            );
        }
    }

    /// Measured on the speaker of a MacBook Pro at 48 kHz: with 2,048 frames, the system said 44.1 ms ahead when a
    /// buffer is heard, and cpal made 89.8 ms of it.
    #[test]
    fn a_buffer_is_not_waited_for_twice() {
        let ms = Duration::from_millis;
        let waits = if cfg!(target_os = "macos") { 47 } else { 90 };
        assert_eq!(heard_at(ms(90), ms(43)), ms(waits));
        assert_eq!(heard_at(ms(90), Duration::ZERO), ms(90));
    }

    /// Bluetooth headphones asked for 320 frames at a time when they were opened with 512 or 1,024.
    #[test]
    fn a_device_that_asks_for_less_than_its_buffer_keeps_the_time() {
        let config = StreamConfig {
            channels: 2,
            sample_rate: 44_100,
            buffer_size: BufferSize::Fixed(2048),
        };
        let frames = |frames: u64| Duration::from_nanos(frames * 1_000_000_000 / 44_100);
        assert_eq!(added_by_cpal(2048, 2 * 320, config), frames(2048));
        assert_eq!(added_by_cpal(0, 2 * 320, config), frames(320));
        // What cpal added is gone again, and the time of the system is left.
        let system = Duration::from_millis(200);
        let playback = system + frames(2048);
        let heard_at = heard_at(playback, added_by_cpal(2048, 2 * 320, config));
        let is_mac = cfg!(target_os = "macos");
        assert_eq!(heard_at, if is_mac { system } else { playback });
        // The audio callback asks, and must not panic whatever the device says.
        let config = StreamConfig {
            channels: 0,
            ..config
        };
        assert_eq!(added_by_cpal(2048, 320, config), frames(2048));
        assert!(added_by_cpal(u32::MAX, 320, config) > frames(2048));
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
    #[ignore = "needs an audio device: run it by hand with --ignored"]
    fn a_device_is_opened_by_its_id_and_an_unknown_one_is_the_default() {
        let sound_font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
        let (default, _controls) = Output::open(None, &sound_font).unwrap();
        for device in output_devices() {
            println!("{device:?}");
        }
        assert!(output_devices().contains(default.device()));
        println!("{:?} frames in a buffer", default.buffer_size());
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
