//! The two ends of the player: one for the audio callback, one for the interface thread.

use std::{fmt, time::Duration};

use crate::music::Music;
use rtrb::{Consumer, Producer, RingBuffer};
use rustysynth::SynthesizerError;

use crate::{
    clock::{Clock, Report, ReportWriter, Stretch, report_channel},
    player::{Command, Player, State, Synth},
    sound_font::{SoundFont, Sounds},
};

/// More than anyone can press between two buffers.
const COMMANDS: usize = 64;
const CHUNK: usize = 256;

/// Makes a player without a device. Something has to call [`Renderer::render`].
pub fn connect(
    sound_font: &SoundFont,
    sample_rate: u32,
) -> Result<(Renderer, Controls), SynthesizerError> {
    let synth = sound_font.sounds(sample_rate)?;
    let (ends, controls) = connect_synth(synth, sample_rate);
    Ok((Renderer(ends), controls))
}

/// The end for the audio callback. It never allocates, locks, logs or reads files.
pub struct Renderer(Ends<Sounds>);

impl Renderer {
    /// Fills `samples`, which holds `channels` samples for each frame. `heard_at` is when its first
    /// frame is heard.
    pub fn render(&mut self, samples: &mut [f32], channels: u16, heard_at: Duration) {
        self.0.render(samples, channels, heard_at);
    }
}

fn connect_synth<S: Synth>(synth: S, sample_rate: u32) -> (Ends<S>, Controls) {
    let (command_sender, commands) = RingBuffer::new(COMMANDS);
    // The interface empties this before each command, so there are never more songs in it than
    // commands on their way.
    let (old_sender, old) = RingBuffer::new(COMMANDS);
    let (reports, clock) = report_channel();
    let ends = Ends {
        player: Player::new(synth, sample_rate),
        sample_rate,
        commands,
        old: old_sender,
        reports,
        latest: Stretch::default(),
        before: Stretch::default(),
        has_moved: false,
        jumps: 0,
        left: [0.0; CHUNK],
        right: [0.0; CHUNK],
    };
    let controls = Controls {
        commands: command_sender,
        old,
        clock,
    };
    (ends, controls)
}

struct Ends<S> {
    player: Player<S>,
    sample_rate: u32,
    commands: Consumer<Command>,
    old: Producer<Box<Music>>,
    reports: ReportWriter,
    latest: Stretch,
    before: Stretch,
    /// Whether the song moved in the buffer before.
    has_moved: bool,
    /// The jumps of the player that the stretches know about.
    jumps: u64,
    left: [f32; CHUNK],
    right: [f32; CHUNK],
}

impl<S: Synth> Ends<S> {
    fn render(&mut self, samples: &mut [f32], channels: u16, heard_at: Duration) {
        while let Ok(command) = self.commands.pop() {
            if let Some(old) = self.player.apply(command) {
                // Freeing memory here could make the sound stop. The queue has room, and if it ever
                // did not, a lost song costs less than a dropout.
                let _ = self.old.push(old).map_err(std::mem::forget);
            }
        }

        let start = self.player.position();
        if self.jumps != self.player.jumps() {
            self.jumps = self.player.jumps();
            // The new place shows at once, and waits for its sound.
            self.latest = Stretch {
                position: start,
                heard_at: Duration::ZERO,
                speed: self.player.speed(),
            };
            self.before = self.latest;
            self.has_moved = false;
        }
        let channels = usize::from(channels.max(1));
        let mut done: u64 = 0;
        // Up to the last frame in which the song moved.
        let mut moved: u64 = 0;
        for part in samples.chunks_mut(CHUNK * channels) {
            let frames = part.len().div_ceil(channels);
            let (left, right) = (&mut self.left[..frames], &mut self.right[..frames]);
            let moved_here = self.player.render(left, right) as u64;
            for ((frame, left), right) in part.chunks_mut(channels).zip(left).zip(right) {
                write_frame(frame, *left, *right);
            }
            if moved_here > 0 {
                moved = done + moved_here;
            }
            done += frames as u64;
        }

        if moved > 0 {
            let nanos = moved * 1_000_000_000 / u64::from(self.sample_rate);
            self.extend(start, heard_at + Duration::from_nanos(nanos));
        }
        self.has_moved = moved > 0;
        self.reports.write(Report {
            latest: self.latest,
            before: self.before,
            jumps: self.jumps,
            state: self.player.state(),
        });
    }

    /// Notes that the song moved from `start` to where it is now, which is heard at `heard_at`.
    fn extend(&mut self, start: Duration, heard_at: Duration) {
        let speed = self.player.speed();
        if !self.has_moved || speed != self.latest.speed {
            self.before = Stretch {
                position: start,
                ..self.latest
            };
        }
        self.latest = Stretch {
            position: self.player.position(),
            heard_at,
            speed,
        };
    }
}

/// Left and right go to the first two speakers. One speaker gets both.
fn write_frame(frame: &mut [f32], left: f32, right: f32) {
    if let [first, second, rest @ ..] = frame {
        (*first, *second) = (left, right);
        rest.fill(0.0);
    } else {
        frame.fill((left + right) / 2.0);
    }
}

/// The end for the interface thread. Nothing here waits for the audio.
pub struct Controls {
    commands: Producer<Command>,
    old: Consumer<Box<Music>>,
    clock: Clock,
}

impl Controls {
    /// Asks the player to do something from the next buffer on.
    pub fn send(&mut self, command: Command) -> Result<(), Busy> {
        while self.old.pop().is_ok() {}
        self.commands.push(command).map_err(|_| Busy)
    }

    /// The place in the song that is heard at `now`, on the same clock as the times given to
    /// [`Renderer::render`]. For a device, that is [`crate::Output::now`].
    pub fn position(&mut self, now: Duration) -> Duration {
        self.clock.position(now)
    }

    /// The state after the last buffer.
    pub fn state(&mut self) -> State {
        self.clock.report().state
    }
}

/// The player has not taken the last commands yet: the device has stopped asking for sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Busy;

impl fmt::Display for Busy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the audio device has stopped taking commands")
    }
}

impl std::error::Error for Busy {}

#[cfg(test)]
mod tests;
