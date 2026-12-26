//! Turns a song into messages for the synthesizer, at the right sample.
//!
//! Everything here runs in the audio callback: no allocation, lock, log or panic.

use std::time::Duration;

use crate::music::{Channel, Event, Message, Music};

/// The sustain pedal: at 64 or more, notes ring on after they end.
const HOLD: u8 = 64;
const SOUND_OFF: u8 = 120;
const RESET_CONTROLLERS: u8 = 121;
const NOTES: usize = 128;

/// What the player needs from a synthesizer.
pub(crate) trait Synth {
    fn send(&mut self, channel: Channel, message: Message);
    /// Silence at once, and every channel as it was at the start.
    fn reset(&mut self);
    fn render(&mut self, left: &mut [f32], right: &mut [f32]);
}

/// Semitones to move every note by, except the drums.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Key(i8);

impl Key {
    /// Goes to the nearest key it can: one octave down to one octave up.
    pub fn new(semitones: i8) -> Self {
        Self(semitones.clamp(-12, 12))
    }

    pub fn semitones(self) -> i8 {
        self.0
    }

    fn apply(self, channel: Channel, note: u8) -> u8 {
        if channel == Channel::DRUMS {
            return note;
        }
        match note.checked_add_signed(self.0) {
            None => note.wrapping_add_signed(self.0 + 12),
            Some(moved) if usize::from(moved) >= NOTES => moved - 12,
            Some(moved) => moved,
        }
    }
}

/// How fast the song goes, in percent of its own speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speed(u8);

impl Speed {
    /// Goes to the nearest speed it can: 50 to 150 percent.
    pub fn new(percent: u8) -> Self {
        Self(percent.clamp(50, 150))
    }

    pub fn percent(self) -> u8 {
        self.0
    }
}

impl Default for Speed {
    fn default() -> Self {
        Self(100)
    }
}

/// What the interface asks of the player.
#[derive(Debug)]
pub enum Command {
    /// A new song, paused at its start, in its own key and speed and with every channel on.
    Load(Box<Music>),
    /// Goes on, or starts again after the end.
    Play,
    Pause,
    /// Silence at once, and back to the start.
    Stop,
    Seek(Duration),
    Key(Key),
    Speed(Speed),
    /// Turns a channel off (`true`) or on, for the guide melody.
    Mute(Channel, bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Paused,
    Playing,
    /// The last note has ended.
    Ended,
}

pub(crate) struct Player<S> {
    synth: S,
    sample_rate: u32,
    music: Option<Box<Music>>,
    /// The first event that is not sent yet.
    next: usize,
    /// In hundredths of a frame of the song at its own speed, so that one frame moves it by the
    /// speed in percent. Whole numbers do not drift.
    position: u64,
    /// Where the last jump went, and how many there were.
    jump_target: u64,
    jumps: u64,
    state: State,
    key: Key,
    speed: Speed,
    /// Where the speed last changed, and what it was before.
    speed_change: (u64, Speed),
    channels: [ChannelState; Channel::COUNT],
}

#[derive(Clone, Copy)]
struct ChannelState {
    is_muted: bool,
    /// The sustain pedal as the song has it.
    hold: u8,
    /// For each note of the song that is on, the note that sounds. The key may change before it
    /// ends.
    sounding: [Option<u8>; NOTES],
}

impl ChannelState {
    const START: Self = Self {
        is_muted: false,
        hold: 0,
        sounding: [None; NOTES],
    };
}

impl<S: Synth> Player<S> {
    pub(crate) fn new(synth: S, sample_rate: u32) -> Self {
        Self {
            synth,
            sample_rate,
            music: None,
            next: 0,
            position: 0,
            jump_target: 0,
            jumps: 0,
            state: State::Paused,
            key: Key::default(),
            speed: Speed::default(),
            speed_change: (0, Speed::default()),
            channels: [ChannelState::START; Channel::COUNT],
        }
    }

    /// Gives back the song before, to be freed somewhere else.
    pub(crate) fn apply(&mut self, command: Command) -> Option<Box<Music>> {
        match command {
            Command::Load(music) => return self.load(music),
            Command::Play => self.play(),
            Command::Pause => self.pause(),
            Command::Stop => {
                self.state = State::Paused;
                self.seek(Duration::ZERO);
            }
            Command::Seek(to) => {
                if self.state == State::Ended {
                    self.state = State::Paused;
                }
                self.seek(to);
            }
            Command::Key(key) => self.key = key,
            Command::Speed(speed) => {
                self.speed_change = (self.position, self.speed);
                self.speed = speed;
            }
            Command::Mute(channel, is_muted) => self.mute(channel, is_muted),
        }
        None
    }

    fn load(&mut self, music: Box<Music>) -> Option<Box<Music>> {
        let old = self.music.replace(music);
        self.state = State::Paused;
        self.key = Key::default();
        self.speed = Speed::default();
        self.channels = [ChannelState::START; Channel::COUNT];
        self.seek(Duration::ZERO);
        old
    }

    fn play(&mut self) {
        if self.music.is_none() || self.state == State::Playing {
            return;
        }
        if self.state == State::Ended {
            self.seek(Duration::ZERO);
        }
        self.state = State::Playing;
        Channel::all().for_each(|channel| self.restore_hold(channel));
    }

    fn pause(&mut self) {
        if self.state == State::Playing {
            self.halt(State::Paused);
        }
    }

    /// Lets go of every note. They fade as they would on the instrument.
    fn halt(&mut self, state: State) {
        self.state = state;
        Channel::all().for_each(|channel| self.release(channel));
    }

    fn mute(&mut self, channel: Channel, is_muted: bool) {
        let state = &mut self.channels[channel.index()];
        if state.is_muted == is_muted {
            return;
        }
        state.is_muted = is_muted;
        if is_muted {
            self.release(channel);
        } else {
            self.restore_hold(channel);
        }
    }

    fn release(&mut self, channel: Channel) {
        let sounding = &mut self.channels[channel.index()].sounding;
        for note in std::mem::replace(sounding, [None; NOTES])
            .into_iter()
            .flatten()
        {
            self.synth.send(channel, Message::NoteOff { note });
        }
        self.send_hold(channel);
    }

    /// Ends a sounding note, unless another note of the song sounds the same after a key change.
    fn let_go(&mut self, channel: Channel, note: u8) {
        let sounding = &self.channels[channel.index()].sounding;
        if !sounding.contains(&Some(note)) {
            self.synth.send(channel, Message::NoteOff { note });
        }
    }

    fn is_heard(&self, channel: Channel) -> bool {
        self.state == State::Playing && !self.channels[channel.index()].is_muted
    }

    /// Gives the song its pedal back. The synthesizer looks at the pedal only now and then, so notes
    /// that were let go a moment ago could be caught by it and never end.
    fn restore_hold(&mut self, channel: Channel) {
        if self.is_heard(channel) && self.channels[channel.index()].hold >= 64 {
            let sound_off = Message::Controller {
                controller: SOUND_OFF,
                value: 0,
            };
            self.synth.send(channel, sound_off);
        }
        self.send_hold(channel);
    }

    /// Notes that were let go ring on while the pedal is down, so a channel that should be silent
    /// has it up. The song gets its pedal back when the channel is heard again.
    fn send_hold(&mut self, channel: Channel) {
        let value = if self.is_heard(channel) {
            self.channels[channel.index()].hold
        } else {
            0
        };
        let hold = Message::Controller {
            controller: HOLD,
            value,
        };
        self.synth.send(channel, hold);
    }

    /// Jumps without playing what is in between. Every channel gets the instrument, controllers and
    /// pitch bend it has at the new place.
    fn seek(&mut self, to: Duration) {
        let end = self.music.as_ref().map_or(Duration::ZERO, |m| m.duration());
        self.position = self.position_at(to.min(end));
        self.jump_target = self.position;
        self.speed_change = (self.position, self.speed);
        self.jumps += 1;

        self.synth.reset();
        for channel in &mut self.channels {
            channel.hold = 0;
            channel.sounding = [None; NOTES];
        }
        self.next = 0;
        while let Some(event) = self.next_event_before(self.position) {
            if !event.message.is_note() {
                self.send(event);
            }
        }
    }

    fn position_at(&self, time: Duration) -> u64 {
        let hundredths = time.as_nanos() * u128::from(self.sample_rate) * 100;
        u64::try_from(hundredths / 1_000_000_000).unwrap_or(u64::MAX)
    }

    fn time_at(&self, position: u64) -> Duration {
        let nanos = u128::from(position) * 1_000_000_000 / (u128::from(self.sample_rate) * 100);
        Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
    }

    /// Takes the next event if it comes before `position`.
    fn next_event_before(&mut self, position: u64) -> Option<Event> {
        let event = *self.music.as_ref()?.events().get(self.next)?;
        if self.position_at(event.time) >= position {
            return None;
        }
        self.next += 1;
        Some(event)
    }

    fn send(
        &mut self,
        Event {
            channel, message, ..
        }: Event,
    ) {
        let state = &mut self.channels[channel.index()];
        match message {
            Message::NoteOn { note, velocity } => {
                if state.is_muted {
                    return;
                }
                let moved = self.key.apply(channel, note);
                let before = state.sounding[usize::from(note)].replace(moved);
                // Struck again in another key: its one note-off ends only the new one.
                if let Some(before) = before {
                    self.let_go(channel, before);
                }
                let message = Message::NoteOn {
                    note: moved,
                    velocity,
                };
                self.synth.send(channel, message);
            }
            Message::NoteOff { note } => {
                if let Some(note) = state.sounding[usize::from(note)].take() {
                    self.let_go(channel, note);
                }
            }
            Message::Controller {
                controller: HOLD,
                value,
            } => {
                state.hold = value;
                self.send_hold(channel);
            }
            _ => {
                if let Message::Controller {
                    controller: RESET_CONTROLLERS,
                    ..
                } = message
                {
                    state.hold = 0;
                }
                self.synth.send(channel, message);
            }
        }
    }

    /// Fills both sides, which have the same length. Gives the number of frames in which the song
    /// moved: fewer than all of them when it is paused or ends.
    pub(crate) fn render(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        let mut moved = 0;
        let mut done = 0;
        while done < left.len() {
            let rest = left.len() - done;
            let frames = self.send_due().map_or(rest, |frames| frames.min(rest));
            let part = done..done + frames;
            self.synth.render(&mut left[part.clone()], &mut right[part]);
            done += frames;
            if self.state == State::Playing {
                self.position += frames as u64 * u64::from(self.speed.0);
                moved = done;
            }
        }
        moved
    }

    /// Sends the events of this moment. Gives the frames until the next one, at least 1, while the
    /// song plays.
    fn send_due(&mut self) -> Option<usize> {
        if self.state != State::Playing {
            return None;
        }
        while let Some(event) = self.next_event_before(self.position + 1) {
            self.send(event);
        }
        let Some(next) = self.music.as_ref()?.events().get(self.next) else {
            self.halt(State::Ended);
            return None;
        };
        let distance = self.position_at(next.time) - self.position;
        Some(distance.div_ceil(self.speed.0.into()) as usize)
    }

    pub(crate) fn position(&self) -> Duration {
        self.time_at(self.position)
    }

    pub(crate) fn jump_target(&self) -> Duration {
        self.time_at(self.jump_target)
    }

    pub(crate) fn jumps(&self) -> u64 {
        self.jumps
    }

    pub(crate) fn state(&self) -> State {
        self.state
    }

    pub(crate) fn speed(&self) -> Speed {
        self.speed
    }

    pub(crate) fn speed_change(&self) -> (Duration, Speed) {
        (self.time_at(self.speed_change.0), self.speed_change.1)
    }
}

#[cfg(test)]
mod tests;
