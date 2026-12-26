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
    Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig, StreamInstant,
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
        let build = match config.sample_format() {
            SampleFormat::F32 => build_stream::<f32>,
            SampleFormat::I16 => build_stream::<i16>,
            SampleFormat::I32 => build_stream::<i32>,
            SampleFormat::U16 => build_stream::<u16>,
            other => return Err(OutputError::SampleFormat(other.to_string())),
        };
        let stream = build(&device, config.into(), renderer, &is_lost)?;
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

fn build_stream<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut renderer: Renderer,
    is_lost: &Arc<AtomicBool>,
) -> Result<Stream, cpal::Error> {
    let (has_failed, has_ended) = (Arc::clone(is_lost), Arc::clone(is_lost));
    device.build_output_stream(
        config,
        move |samples: &mut [T], info| {
            if has_failed.load(Ordering::Relaxed) {
                return samples.fill(T::EQUILIBRIUM);
            }
            let heard_at = since_start(info.timestamp().playback);
            // Our code does not panic, but a strange SoundFont can still make the synthesizer do
            // it. The party goes on: silence, and the interface can open the output again.
            let render = || renderer.render(samples, config.channels, heard_at);
            if catch_unwind(AssertUnwindSafe(render)).is_err() {
                has_failed.store(true, Ordering::Relaxed);
                samples.fill(T::EQUILIBRIUM);
            }
        },
        move |error| {
            if ends_stream(error.kind()) {
                has_ended.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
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
    /// The device works with samples of a kind we do not write.
    SampleFormat(String),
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
            Self::SampleFormat(format) => write!(f, "the audio device wants {format} samples"),
            Self::Synthesizer(error) => write!(f, "the synthesizer cannot start: {error}"),
        }
    }
}

impl std::error::Error for OutputError {}
