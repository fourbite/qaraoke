//! Turns a song into messages for the synthesizer, at the right sample.
//!
//! Everything here runs in the audio callback: no allocation, lock, log or panic.

use std::{sync::Arc, time::Duration};

use qaraoke_song::{Channel, Event, Message, Music};

use crate::{
    clip::Clip,
    instruments::{Meter, Strengths},
};

/// The sustain pedal: at 64 or more, notes ring on after they end.
const HOLD: u8 = 64;
const SOUND_OFF: u8 = 120;
pub(crate) const RESET_CONTROLLERS: u8 = 121;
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
    Load(Arc<Music>),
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
    /// Says which channel is the guide melody, for [`crate::Controls::strengths`].
    Melody(Option<Channel>),
    /// Plays a short sound on top of whatever is on, in the place of the one before, or lets that one fade. It has nothing
    /// to do with the song, which can be paused.
    Sound(Option<Arc<Clip>>),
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
    meter: Meter,
    sample_rate: u32,
    music: Option<Arc<Music>>,
    /// The first event that is not sent yet.
    next: usize,
    /// In hundredths of a frame of the song at its own speed, so that one frame moves it by the
    /// speed in percent. Whole numbers do not drift.
    position: u64,
    /// How many times the position moved without playing.
    jumps: u64,
    state: State,
    key: Key,
    speed: Speed,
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
            meter: Meter::new(sample_rate),
            sample_rate,
            music: None,
            next: 0,
            position: 0,
            jumps: 0,
            state: State::Paused,
            key: Key::default(),
            speed: Speed::default(),
            channels: [ChannelState::START; Channel::COUNT],
        }
    }

    /// Gives back the song before, to be freed somewhere else.
    pub(crate) fn apply(&mut self, command: Command) -> Option<Arc<Music>> {
        match command {
            Command::Load(music) => return self.load(music),
            Command::Play => self.play(),
            Command::Pause => self.pause(),
            Command::Stop => {
                self.state = State::Paused;
                self.seek(Duration::ZERO);
            }
            Command::Seek(to) => self.seek_by_hand(to),
            how => self.tune(how),
        }
        None
    }

    /// What changes how the song sounds, and not where it is.
    fn tune(&mut self, how: Command) {
        match how {
            Command::Key(key) => self.key = key,
            Command::Speed(speed) => self.speed = speed,
            Command::Mute(channel, is_muted) => self.mute(channel, is_muted),
            Command::Melody(channel) => self.meter.set_melody(channel),
            Command::Load(_)
            | Command::Play
            | Command::Pause
            | Command::Stop
            | Command::Seek(_)
            | Command::Sound(_) => {} // untested: neither `apply` nor the renderer hands these on
        }
    }

    fn load(&mut self, music: Arc<Music>) -> Option<Arc<Music>> {
        let old = self.music.replace(music);
        self.state = State::Paused;
        self.key = Key::default();
        self.speed = Speed::default();
        self.channels = [ChannelState::START; Channel::COUNT];
        self.meter.set_melody(None);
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

    /// The only way to the synthesizer, so that the meter hears what people hear.
    fn tell(&mut self, channel: Channel, message: Message) {
        self.synth.send(channel, message);
        self.meter.send(channel, message);
    }

    fn release(&mut self, channel: Channel) {
        let sounding = &mut self.channels[channel.index()].sounding;
        for note in std::mem::replace(sounding, [None; NOTES])
            .into_iter()
            .flatten()
        {
            self.tell(channel, Message::NoteOff { note });
        }
        self.send_hold(channel);
    }

    /// Ends a sounding note, unless another note of the song sounds the same after a key change.
    fn let_go(&mut self, channel: Channel, note: u8) {
        let sounding = &self.channels[channel.index()].sounding;
        if !sounding.contains(&Some(note)) {
            self.tell(channel, Message::NoteOff { note });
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
            self.tell(channel, sound_off);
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
        self.tell(channel, hold);
    }

    /// After the end, the song waits at the new place.
    fn seek_by_hand(&mut self, to: Duration) {
        if self.state == State::Ended {
            self.state = State::Paused;
        }
        self.seek(to);
    }

    /// Jumps without playing what is in between. Every channel gets the instrument, controllers and
    /// pitch bend it has at the new place.
    fn seek(&mut self, to: Duration) {
        self.position = self.position_at(to.min(self.length()));
        self.jumps += 1;

        self.synth.reset();
        self.meter.reset();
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

    fn length(&self) -> Duration {
        self.music.as_ref().map_or(Duration::ZERO, |m| m.duration())
    }

    /// The first position that is not before `time`. Rounding down would leave the song just under
    /// its length after the end.
    fn position_at(&self, time: Duration) -> u64 {
        let hundredths = time.as_nanos() * u128::from(self.sample_rate) * 100;
        u64::try_from(hundredths.div_ceil(1_000_000_000)).unwrap_or(u64::MAX)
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
                self.tell(channel, message);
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
                self.tell(channel, message);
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
        self.meter.advance(left.len());
        moved
    }

    /// How strong the instruments are after the last frame.
    pub(crate) fn strengths(&self) -> Strengths {
        self.meter.strengths()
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

    #[cfg(test)]
    pub(crate) fn synth(&self) -> &S {
        &self.synth
    }

    /// The last frame can reach a little past the end, which does not count.
    pub(crate) fn position(&self) -> Duration {
        self.time_at(self.position).min(self.length())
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
}

#[cfg(test)]
mod tests;
