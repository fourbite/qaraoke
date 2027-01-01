//! Listens to a microphone. The sound stays in memory, for a moment, and nothing here can save it.

use std::{sync::mpsc::Sender, time::Duration};

use cpal::{
    Device, DeviceId, ErrorKind, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::device::{
    Signs, SoundDevice, host, is_microphone, number, number_now, since_start, stream_config,
};

/// Samples that travel together.
const PIECE: usize = 256;

/// How many pieces wait for the reader at most: over a second at the usual rates.
const WAITING: usize = 256;

/// What Windows says when somebody does not let apps use the microphone, in every language.
const NO_ACCESS: &str = "(os error -2147024891)";

struct Piece {
    samples: [f32; PIECE],
    length: usize,
    sung_at: Duration,
}

/// The end of the audio callback. It never allocates or waits.
pub struct Ear {
    pieces: Producer<Piece>,
    sample_rate: u32,
}

/// The other end, for a thread that works on the sound. What nobody takes in time is thrown away.
pub struct Heard {
    pieces: Consumer<Piece>,
    sample_rate: u32,
}

/// The two ends of a microphone with this rate, without a device.
pub fn listen(sample_rate: u32) -> (Ear, Heard) {
    let (producer, consumer) = RingBuffer::new(WAITING);
    let ear = Ear {
        pieces: producer,
        sample_rate,
    };
    let heard = Heard {
        pieces: consumer,
        sample_rate,
    };
    (ear, heard)
}

impl Ear {
    /// Takes what the device gives, with all of its channels. `sung_at` is when the first sample reached the
    /// microphone.
    pub fn take(&mut self, samples: &[f32], channels: u16, sung_at: Duration) {
        // A panic here would end the app.
        let channels = usize::from(channels.max(1));
        let frames = samples.chunks_exact(channels);
        self.push(frames.map(loudest), sung_at);
    }

    /// The same for one channel.
    pub(crate) fn push(&mut self, mut samples: impl Iterator<Item = f32>, first_at: Duration) {
        let rate = f64::from(self.sample_rate.max(1));
        for number in 0_u32.. {
            let mut piece = Piece {
                samples: [0.0; PIECE],
                length: 0,
                sung_at: first_at
                    + Duration::from_secs_f64(f64::from(number) * PIECE as f64 / rate),
            };
            for (place, sample) in piece.samples.iter_mut().zip(&mut samples) {
                *place = sample;
                piece.length += 1;
            }
            if piece.length == 0 {
                return;
            }
            // Each piece has its own time, so one that is missing moves no other.
            let _ = self.pieces.push(piece);
        }
    }
}

/// An interface has a socket for each of its channels, and mostly one microphone in all of them. The average
/// would make that one very quiet. This keeps its loudness, and a sound that repeats itself still does.
fn loudest(frame: &[f32]) -> f32 {
    let louder = |most: f32, sample: &f32| {
        if sample.abs() > most.abs() {
            *sample
        } else {
            most
        }
    };
    frame.iter().fold(0.0, louder)
}

impl Heard {
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Gives everything that came since the last time, oldest first, in one channel and with the time of its
    /// first sample. That is on the clock of [`crate::Output::now`], as [`crate::NoteFinder::hear`] wants it.
    pub fn take(&mut self, mut use_it: impl FnMut(&[f32], Duration)) {
        // Not more than what is there now, so that this always ends.
        let waiting = self.pieces.slots();
        for piece in std::iter::from_fn(|| self.pieces.pop().ok()).take(waiting) {
            use_it(&piece.samples[..piece.length], piece.sung_at);
        }
    }
}

/// An open microphone. It listens from [`Input::start`] until this is dropped.
pub struct Input {
    stream: Stream,
    signs: Signs,
    _watch: Option<Sender<()>>,
}

/// `None` for what is no microphone.
fn device_id(id: &str) -> Option<DeviceId> {
    id.parse().ok().filter(|_| is_microphone(id))
}

/// The microphones that are connected now. Nobody has to allow this, and none of them listens.
// untested: the computers of the tests may have none
pub fn input_devices() -> Vec<SoundDevice> {
    let mut devices = SoundDevice::all(host().input_devices());
    devices.retain(|device| is_microphone(&device.id));
    devices
}

impl Input {
    /// Opens the microphone with this id and never another one, because nobody chose that. It does not listen
    /// yet.
    // untested: only a real microphone opens
    pub fn open(id: &str) -> Result<(Self, Heard), InputError> {
        let host = host();
        let device = device_id(id).and_then(|id| host.device_by_id(&id));
        // A speaker would give the sound that it plays.
        let device = device.filter(DeviceTrait::supports_input);
        Self::open_device(&device.ok_or(InputError::Away)?)
    }

    // untested: only a real microphone opens
    fn open_device(device: &Device) -> Result<(Self, Heard), InputError> {
        let config = device.default_input_config()?;
        let (ear, heard) = listen(config.sample_rate());
        Self::open_with(device, stream_config(device, config.into()), ear)
            .map(|input| (input, heard))
            .map_err(InputError::from)
    }

    // untested: only a real microphone opens. `packaging/linux/try.sh` takes one away
    fn open_with(device: &Device, config: StreamConfig, ear: Ear) -> Result<Self, cpal::Error> {
        let signs = Signs::default();
        // Without it, the server would let the app listen to another microphone.
        let watch = SoundDevice::new(device)
            .map(|about| about.watch(&signs, number(device), number_now))?;
        build_stream(device, config, ear, &signs).map(|stream| Self {
            stream,
            signs,
            _watch: watch,
        })
    }

    /// Listens from now on. On macOS the system asks the user when nobody did before.
    // untested: only a real microphone starts
    pub fn start(&self) -> Result<(), InputError> {
        self.signs.had_sound(self.now());
        Ok(self.stream.play()?)
    }

    // untested: only a real microphone has a clock
    fn now(&self) -> Duration {
        since_start(self.stream.now())
    }

    /// The device is gone or says nothing any more, not even silence. Only a new input listens again.
    // untested: `Signs` has the tests
    pub fn is_lost(&self) -> bool {
        self.signs.is_lost(self.now())
    }
}

// untested: only a real microphone calls these
fn build_stream(
    device: &Device,
    config: StreamConfig,
    mut ear: Ear,
    signs: &Signs,
) -> Result<Stream, cpal::Error> {
    let (signs, listener) = (signs.clone(), signs.clone());
    device.build_input_stream(
        config,
        move |samples: &[f32], info| {
            let timestamp = info.timestamp();
            signs.had_sound(since_start(timestamp.callback));
            ear.take(samples, config.channels, since_start(timestamp.capture));
        },
        move |error| listener.says(error.kind()),
        None,
    )
}

#[derive(Debug)]
pub enum InputError {
    /// It is not connected.
    Away,
    /// The user does not let the app listen.
    Refused,
    Device(cpal::Error),
}

impl From<cpal::Error> for InputError {
    fn from(error: cpal::Error) -> Self {
        let is_refused =
            error.kind() == ErrorKind::PermissionDenied || error.to_string().contains(NO_ACCESS);
        if is_refused {
            Self::Refused
        } else {
            Self::Device(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn taken(heard: &mut Heard) -> Vec<(Vec<f32>, Duration)> {
        let mut all = Vec::new();
        heard.take(|samples, at| all.push((samples.to_vec(), at)));
        all
    }

    #[test]
    fn what_a_speaker_plays_is_no_microphone() {
        // Every system has the first part of this one.
        let host = cpal::default_host().id();
        assert!(device_id(&format!("{host}:a")).is_some());
        assert!(device_id("nothing").is_none());
        assert!(device_id("pulseaudio:a.monitor").is_none());
    }

    #[test]
    fn a_buffer_comes_out_whole_with_the_time_of_each_piece() {
        let (mut ear, mut heard) = listen(RATE);
        assert_eq!(heard.sample_rate(), RATE);
        let samples: Vec<f32> = (0..600).map(|i| i as f32).collect();
        let at = Duration::from_secs(5);
        ear.take(&samples, 1, at);
        let pieces = taken(&mut heard);
        let lengths: Vec<_> = pieces.iter().map(|(samples, _)| samples.len()).collect();
        assert_eq!(lengths, [256, 256, 88]);
        for (number, (_, sung_at)) in pieces.iter().enumerate() {
            let late = Duration::from_secs_f64(number as f64 * 256. / f64::from(RATE));
            assert_eq!(*sung_at, at + late);
        }
        let all: Vec<f32> = pieces
            .into_iter()
            .flat_map(|(samples, _)| samples)
            .collect();
        assert_eq!(all, samples);
        // It is given once.
        assert!(taken(&mut heard).is_empty());
    }

    #[test]
    fn all_channels_become_one() {
        let (mut ear, mut heard) = listen(RATE);
        // One microphone on the first of two channels, and half of a frame that nobody can use.
        ear.take(&[0.5, 0.0, -0.5, 0.1, 1.0], 2, Duration::ZERO);
        assert_eq!(taken(&mut heard), [(vec![0.5, -0.5], Duration::ZERO)]);
        // The same voice in both of them, once the other way round.
        ear.take(&[0.5, 0.5, 0.25, -0.25], 2, Duration::ZERO);
        assert_eq!(taken(&mut heard), [(vec![0.5, 0.25], Duration::ZERO)]);
    }

    #[test]
    fn a_device_with_strange_numbers_does_no_harm() {
        let (mut ear, mut heard) = listen(0);
        ear.take(&[0.5; 300], 0, Duration::ZERO);
        ear.take(&[], 2, Duration::ZERO);
        let lengths: Vec<_> = taken(&mut heard).iter().map(|(it, _)| it.len()).collect();
        assert_eq!(lengths, [256, 44]);
    }

    #[test]
    fn what_nobody_takes_is_thrown_away_and_what_comes_later_has_its_time() {
        let (mut ear, mut heard) = listen(RATE);
        for number in 0..WAITING as u64 + 10 {
            ear.take(&[0.1; PIECE], 1, Duration::from_secs(number));
        }
        let pieces = taken(&mut heard);
        assert_eq!(pieces.len(), WAITING);
        assert_eq!(
            pieces[WAITING - 1].1,
            Duration::from_secs(WAITING as u64 - 1)
        );
        ear.take(&[0.2; 3], 1, Duration::from_secs(900));
        assert_eq!(
            taken(&mut heard),
            [(vec![0.2; 3], Duration::from_secs(900))]
        );
    }

    #[test]
    fn a_refusal_is_known_on_every_system() {
        let refused = |error: cpal::Error| matches!(error.into(), InputError::Refused);
        assert!(refused(ErrorKind::PermissionDenied.into()));
        assert!(!refused(ErrorKind::DeviceBusy.into()));
        let said = "Access is denied. (os error -2147024891)";
        let windows = |said: &'static str| cpal::Error::with_message(ErrorKind::BackendError, said);
        assert!(refused(windows(said)));
        assert!(!refused(windows("Something else. (os error -2147024882)")));
    }

    #[test]
    fn the_microphones_have_an_id_and_a_speaker_is_no_microphone() {
        for device in input_devices() {
            assert!(!device.id.is_empty() && !device.name.is_empty());
        }
        assert!(matches!(Input::open("nothing"), Err(InputError::Away)));
    }
}
