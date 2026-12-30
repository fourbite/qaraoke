//! The two ends of the player: one for the audio callback, one for the interface thread.

use std::{fmt, sync::Arc, time::Duration};

use qaraoke_song::Music;
use rtrb::{Consumer, Producer, RingBuffer};
use rustysynth::SynthesizerError;

use crate::{
    clip::{Clip, ClipPlayer},
    clock::{Clock, Report, ReportWriter, Stretch, report_channel},
    dropouts::{Dropouts, Watch},
    input::{Ear, Heard, listen},
    instruments::{StrengthReader, StrengthWriter, Strengths, strength_channel},
    player::{Command, Player, State, Synth},
    sound_font::{SoundFont, Sounds},
    volume::{Fader, Knob, Volume, volume_channel},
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
        self.render_asked(samples, channels, heard_at, heard_at);
    }

    /// The same for a device whose sound is heard later than it is asked for. `asked_at` may be of another
    /// clock, one that never moves to and fro as the one of a wireless speaker can.
    pub fn render_asked(
        &mut self,
        samples: &mut [f32],
        channels: u16,
        asked_at: Duration,
        heard_at: Duration,
    ) {
        self.0.render(samples, channels, asked_at, heard_at);
    }
}

fn connect_synth<S: Synth>(synth: S, sample_rate: u32) -> (Ends<S>, Controls) {
    let (command_sender, commands) = RingBuffer::new(COMMANDS);
    // The interface empties this before each command, so there is never more in it than
    // commands on their way.
    let (old_sender, old) = RingBuffer::new(COMMANDS);
    let (reports, clock) = report_channel();
    let (strength_writer, strengths) = strength_channel();
    let (volume, fader) = volume_channel(sample_rate);
    let dropouts = Dropouts::default();
    let (ear, played) = listen(sample_rate);
    let ends = Ends {
        player: Player::new(synth, sample_rate),
        clips: ClipPlayer::new(sample_rate),
        sample_rate,
        commands,
        old: old_sender,
        reports,
        strengths: strength_writer,
        latest: Stretch::default(),
        before: Stretch::default(),
        has_moved: false,
        jumps: 0,
        loads: 0,
        moves: 0,
        fader,
        watch: Watch::new(dropouts.clone()),
        ear,
        left: [0.0; CHUNK],
        right: [0.0; CHUNK],
    };
    let controls = Controls {
        commands: command_sender,
        old,
        clock,
        strengths,
        volume,
        dropouts,
        played: Some(played),
        loads: 0,
        moves: 0,
        length: Duration::ZERO,
        moved_to: Duration::ZERO,
    };
    (ends, controls)
}

/// What the callback does not need any more. It is only here to be freed on the other end.
enum Old {
    Song { _music: Arc<Music> },
    Sound { _clip: Arc<Clip> },
}

struct Ends<S> {
    player: Player<S>,
    clips: ClipPlayer,
    sample_rate: u32,
    commands: Consumer<Command>,
    old: Producer<Old>,
    reports: ReportWriter,
    strengths: StrengthWriter,
    latest: Stretch,
    before: Stretch,
    /// Whether the song moved in the buffer before.
    has_moved: bool,
    /// The jumps of the player that the stretches know about.
    jumps: u64,
    loads: u64,
    moves: u64,
    fader: Fader,
    watch: Watch,
    /// Hears what is played, for whoever compares a microphone with it.
    ear: Ear,
    left: [f32; CHUNK],
    right: [f32; CHUNK],
}

impl<S: Synth> Ends<S> {
    fn render(
        &mut self,
        samples: &mut [f32],
        channels: u16,
        asked_at: Duration,
        heard_at: Duration,
    ) {
        if self.loads == 0 && !self.clips.was_used() {
            // Nothing has sounded yet.
            self.fader.jump();
        }
        self.take_commands();

        let start = self.player.position();
        if self.jumps != self.player.jumps() {
            self.jumps = self.player.jumps();
            self.strengths.clear();
            // The new place shows at once, and waits for its sound.
            self.latest = Stretch {
                from: heard_at,
                position: start,
                heard_at: Duration::ZERO,
                speed: self.player.speed(),
            };
            self.before = self.latest;
        }
        let channels = usize::from(channels.max(1));
        let frames = samples.len().div_ceil(channels) as u64;
        self.watch.asked(asked_at, heard_at, self.length_of(frames));
        // The song starts to move with a buffer, so these are always the first frames.
        let mut moved: u64 = 0;
        let mut done: u64 = 0;
        for part in samples.chunks_mut(CHUNK * channels) {
            let frames = part.len().div_ceil(channels);
            let part_heard_at = heard_at + self.length_of(done);
            let (left, right) = (&mut self.left[..frames], &mut self.right[..frames]);
            let from = self.player.position();
            let part_moved = self.player.render(left, right) as u64;
            if part_moved > 0 {
                let (to, strengths) = (self.player.position(), self.player.strengths());
                self.strengths.write(from, to, strengths);
            }
            moved += part_moved;
            self.clips.mix(left, right);
            self.fader.apply(left, right);
            let both = left
                .iter()
                .zip(&*right)
                .map(|(left, right)| (left + right) / 2.0);
            self.ear.push(both, part_heard_at);
            done += frames as u64;
            for ((frame, left), right) in part.chunks_mut(channels).zip(left).zip(right) {
                write_frame(frame, *left, *right);
            }
        }

        if moved > 0 {
            self.extend(start, heard_at, heard_at + self.length_of(moved));
        }
        self.has_moved = moved > 0;
        self.reports.write(Report {
            latest: self.latest,
            before: self.before,
            jumps: self.jumps,
            loads: self.loads,
            moves: self.moves,
            state: self.player.state(),
        });
    }

    fn take_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            self.loads += u64::from(matches!(command, Command::Load(_)));
            self.moves += u64::from(moves_to(&command).is_some());
            let old = match command {
                Command::Sound(clip) => self.clips.start(clip).map(|_clip| Old::Sound { _clip }),
                _ => self
                    .player
                    .apply(command)
                    .map(|_music| Old::Song { _music }),
            };
            if let Some(old) = old {
                // Freeing memory here could make the sound stop. The queue has room, and if it ever
                // did not, a lost one costs less than a dropout.
                let _ = self.old.push(old).map_err(std::mem::forget);
            }
        }
    }

    fn length_of(&self, frames: u64) -> Duration {
        Duration::from_nanos(frames * 1_000_000_000 / u64::from(self.sample_rate))
    }

    /// Notes that the song moved from `start`, which is heard at `from`, to where it is now, which is heard
    /// at `heard_at`.
    fn extend(&mut self, start: Duration, from: Duration, heard_at: Duration) {
        let speed = self.player.speed();
        let mut latest_from = self.latest.from;
        if !self.has_moved || speed != self.latest.speed {
            self.before = Stretch {
                position: start,
                ..self.latest
            };
            latest_from = from;
        }
        self.latest = Stretch {
            from: latest_from,
            position: self.player.position(),
            heard_at,
            speed,
        };
    }
}

/// The place that a command takes the song to, if it does.
fn moves_to(command: &Command) -> Option<Duration> {
    match command {
        Command::Load(_) | Command::Stop => Some(Duration::ZERO),
        Command::Seek(to) => Some(*to),
        Command::Play
        | Command::Pause
        | Command::Key(_)
        | Command::Speed(_)
        | Command::Mute(..)
        | Command::Melody(_)
        | Command::Sound(_) => None,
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
    old: Consumer<Old>,
    clock: Clock,
    strengths: StrengthReader,
    volume: Knob,
    dropouts: Dropouts,
    played: Option<Heard>,
    /// How many songs were sent. The report is about an older one until it has counted as many.
    loads: u64,
    /// The same for every command that takes the song to another place.
    moves: u64,
    /// Of the song that was sent last.
    length: Duration,
    /// The place that the last of those commands goes to.
    moved_to: Duration,
}

impl Controls {
    /// Asks the player to do something from the next buffer on.
    pub fn send(&mut self, command: Command) -> Result<(), Busy> {
        while self.old.pop().is_ok() {}
        let length = match &command {
            Command::Load(music) => Some(music.duration()),
            _ => None,
        };
        let moves_to = moves_to(&command);
        self.commands.push(command).map_err(|_| Busy)?;
        if let Some(length) = length {
            self.length = length;
            self.loads += 1;
        }
        if let Some(to) = moves_to {
            self.moved_to = to.min(self.length);
            self.moves += 1;
        }
        Ok(())
    }

    /// Makes this song and all that follow this loud, from the next buffer on.
    pub fn set_volume(&mut self, volume: Volume) {
        self.volume.set(volume);
    }

    /// The holes in the sound since this speaker was opened.
    pub fn dropouts(&self) -> &Dropouts {
        &self.dropouts
    }

    /// What the speaker plays, in one channel, with the time at which it is heard. It is given once. What nobody
    /// takes in time is thrown away.
    pub fn take_played(&mut self) -> Option<Heard> {
        self.played.take()
    }

    /// The place in the song that is heard at `now`, on the same clock as the times given to
    /// [`Renderer::render`]. For a device, that is [`crate::Output::now`].
    ///
    /// A song that was just sent is at its start, also while the one before it is still heard. After
    /// a jump that was just sent, it is where that goes.
    pub fn position(&mut self, now: Duration) -> Duration {
        if self.is_waiting_for_move() {
            return self.moved_to;
        }
        self.clock.position(now)
    }

    /// The place in the song that was heard at `time`, which has passed: what a singer heard when they sang
    /// a note. It is on the same clock as for [`Controls::position`], and does not change what that gives.
    ///
    /// Gives `None` when the song stood still then, was at another place than now, or is about to go to
    /// one. Only the last moments are known: back to the change of speed or the pause before the last.
    pub fn place_at(&mut self, time: Duration) -> Option<Duration> {
        if self.is_waiting_for_move() {
            return None;
        }
        self.clock.report().place_at(time)
    }

    /// How strong the instruments are at this place in the song: the one of [`Controls::position`], or one up to a
    /// second from it, as the lyrics have it. A place that was not made yet is as the last one that was.
    pub fn strengths(&mut self, place: Duration) -> Strengths {
        if self.is_waiting_for_move() {
            return Strengths::default();
        }
        let made = self.clock.report().latest.position;
        self.strengths.read(place.min(made))
    }

    /// The state after the last buffer. Paused for a song that was just sent.
    pub fn state(&mut self) -> State {
        if self.is_waiting_for_song() {
            return State::Paused;
        }
        self.clock.report().state
    }

    /// Whether [`Controls::position`] can be another one soon. After a pause or the end, the last
    /// sound still has to be heard.
    pub fn is_moving(&mut self, now: Duration) -> bool {
        self.is_waiting_for_move() || self.clock.report().is_moving(now)
    }

    fn is_waiting_for_move(&mut self) -> bool {
        self.clock.report().moves != self.moves
    }

    fn is_waiting_for_song(&mut self) -> bool {
        self.clock.report().loads != self.loads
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
