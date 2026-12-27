//! Plays through the default audio device of the system.

use std::{
    fmt,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use cpal::{
    Device, ErrorKind, Stream, StreamConfig, StreamInstant,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rustysynth::SynthesizerError;

use crate::{
    renderer::{Controls, Renderer, connect},
    sound_font::SoundFont,
};

/// An open audio device. The sound stops when this is dropped.
pub struct Output {
    stream: Stream,
    is_lost: Arc<AtomicBool>,
}

impl Output {
    pub fn open_default(sound_font: &SoundFont) -> Result<(Self, Controls), OutputError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(OutputError::NoDevice)?;
        let config = device.default_output_config()?;
        let (renderer, controls) = connect(sound_font, config.sample_rate())?;

        let is_lost = Arc::new(AtomicBool::new(false));
        let stream = build_stream(&device, config.into(), renderer, &is_lost)?;
        stream.play()?;
        Ok((Self { stream, is_lost }, controls))
    }

    /// The time now on the clock of the device, for [`Controls::position`].
    pub fn now(&self) -> Duration {
        since_start(self.stream.now())
    }

    /// The device is gone or the sound has failed. Only a new output plays again.
    pub fn is_lost(&self) -> bool {
        self.is_lost.load(Ordering::Relaxed)
    }
}

fn build_stream(
    device: &Device,
    config: StreamConfig,
    mut renderer: Renderer,
    is_lost: &Arc<AtomicBool>,
) -> Result<Stream, cpal::Error> {
    let (has_failed, has_ended) = (Arc::clone(is_lost), Arc::clone(is_lost));
    device.build_output_stream(
        config,
        move |samples: &mut [f32], info| {
            let heard_at = since_start(info.timestamp().playback);
            fill(samples, &has_failed, |samples| {
                renderer.render(samples, config.channels, heard_at);
            });
        },
        move |error| {
            has_ended.fetch_or(ends_stream(error.kind()), Ordering::Relaxed);
        },
        None,
    )
}

/// Our code does not panic, and notes that make the synthesizer panic are left out. If one is missed,
/// the party goes on: silence, and the interface can open the output again.
fn fill(samples: &mut [f32], is_lost: &AtomicBool, render: impl FnOnce(&mut [f32])) {
    let render = AssertUnwindSafe(|| render(samples));
    if is_lost.load(Ordering::Relaxed) || catch_unwind(render).is_err() {
        is_lost.store(true, Ordering::Relaxed);
        samples.fill(0.0);
    }
}

/// The other kinds are notes about a stream that plays on.
fn ends_stream(kind: ErrorKind) -> bool {
    !matches!(
        kind,
        ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
    )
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
        let is_lost = AtomicBool::new(false);
        let mut samples = [9.0; 4];
        fill(&mut samples, &is_lost, |samples| samples.fill(0.5));
        assert_eq!(samples, [0.5; 4]);
        assert!(!is_lost.load(Ordering::Relaxed));

        fill(&mut samples, &is_lost, |_| panic!("made by the test"));
        assert_eq!(samples, [0.0; 4]);
        assert!(is_lost.load(Ordering::Relaxed));

        // What panicked is not asked again.
        fill(&mut samples, &is_lost, |samples| samples.fill(0.5));
        assert_eq!(samples, [0.0; 4]);
    }

    #[test]
    fn only_some_errors_end_the_sound() {
        assert!(ends_stream(ErrorKind::DeviceNotAvailable));
        assert!(ends_stream(ErrorKind::StreamInvalidated));
        assert!(!ends_stream(ErrorKind::DeviceChanged));
        assert!(!ends_stream(ErrorKind::Xrun));
        assert!(!ends_stream(ErrorKind::RealtimeDenied));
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
            let (output, controls) = Output::open_default(&sound_font).unwrap();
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
        let (output, mut controls) = Output::open_default(&sound_font).unwrap();
        // As quiet as it gets.
        let song = midi(&[(0, &[0x90, 60, 1]), (500, &[0x80, 60, 0])]);
        let music = Music::from_midi(&song).unwrap();
        let music_length = music.duration();
        controls.send(Command::Load(Box::new(music))).unwrap();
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
