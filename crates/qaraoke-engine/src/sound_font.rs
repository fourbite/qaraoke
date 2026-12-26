//! Instrument sounds from a SoundFont file, and the synthesizer that plays them.

use std::{
    fmt,
    fs::File,
    io::{self, BufReader, Read},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::Arc,
};

use qaraoke_song::{Channel, Message};
use rustysynth::{
    InstrumentRegion, LoopMode, PresetRegion, Synthesizer, SynthesizerError, SynthesizerSettings,
};

use crate::player::{RESET_CONTROLLERS, Synth};

/// The sounds of all instruments. A clone shares them.
#[derive(Clone)]
pub struct SoundFont(Arc<rustysynth::SoundFont>);

impl SoundFont {
    /// Reads a `.sf2` file. This takes a while: do it outside the interface thread.
    pub fn open(path: &Path) -> Result<Self, SoundFontError> {
        let file = File::open(path).map_err(SoundFontError::File)?;
        Self::read(BufReader::new(file))
    }

    pub fn read(mut reader: impl Read) -> Result<Self, SoundFontError> {
        // The reader of RustySynth panics on some broken files. Nothing of it is used after that.
        let read = AssertUnwindSafe(|| rustysynth::SoundFont::new(&mut reader));
        match catch_unwind(read) {
            Ok(Ok(font)) => Ok(Self(Arc::new(font))),
            Ok(Err(error)) => Err(SoundFontError::Broken(error.to_string())),
            Err(_) => Err(SoundFontError::Broken("it cannot be read".into())),
        }
    }

    pub(crate) fn sounds(&self, sample_rate: u32) -> Result<Sounds, SynthesizerError> {
        let settings = SynthesizerSettings::new(i32::try_from(sample_rate).unwrap_or(i32::MAX));
        Ok(Sounds {
            synthesizer: Synthesizer::new(&self.0, &settings)?,
            headroom: headroom(&self.0, sample_rate),
            bends: [Bend::START; Channel::COUNT],
        })
    }
}

/// The synthesizer, kept away from notes that would break it.
///
/// RustySynth runs out of the sample data, and panics, when one step through a looped sample is
/// longer than the loop. That takes a note so high that nobody can hear it, but a song can ask for
/// one with a wide pitch bend. Such a note is left out.
pub(crate) struct Sounds {
    synthesizer: Synthesizer,
    /// For each note, how many semitones it can go up on every instrument.
    headroom: [u8; 128],
    bends: [Bend; Channel::COUNT],
}

/// How far the notes of a channel can go up, followed from its controllers.
#[derive(Clone, Copy)]
struct Bend {
    /// The setting that "data entry" changes: coarse and fine number.
    setting: (u8, u8),
    is_registered: bool,
    range: u8,
    tuning: u8,
    /// The lowest headroom of the notes that may still sound.
    lowest: u8,
}

impl Bend {
    /// No setting is chosen, and the range is two semitones.
    const START: Self = Self {
        setting: (127, 127),
        is_registered: false,
        range: 2,
        tuning: 0,
        lowest: u8::MAX,
    };
    /// Room for fine tuning, the cents of the range and the modulation wheel.
    const FINE: u8 = 4;

    fn highest(&self) -> u8 {
        self.range + self.tuning + Self::FINE
    }

    fn follow(&mut self, controller: u8, value: u8) {
        match controller {
            101 => (self.setting.0, self.is_registered) = (value, true),
            100 => (self.setting.1, self.is_registered) = (value, true),
            98 | 99 => self.is_registered = false,
            6 if self.is_registered => self.enter(value),
            // The synthesizer forgets the chosen setting too, and keeps its range and tuning.
            RESET_CONTROLLERS => {
                *self = Self {
                    range: self.range,
                    tuning: self.tuning,
                    lowest: self.lowest,
                    ..Self::START
                };
            }
            _ => {}
        }
    }

    fn enter(&mut self, value: u8) {
        match self.setting {
            (0, 0) => self.range = value,
            (0, 2) => self.tuning = value.saturating_sub(64),
            _ => {}
        }
    }
}

impl Sounds {
    fn send_raw(&mut self, channel: Channel, command: i32, first: u8, second: u8) {
        let channel = i32::from(channel.number()) - 1;
        self.synthesizer
            .process_midi_message(channel, command, first.into(), second.into());
    }
}

impl Synth for Sounds {
    fn send(&mut self, channel: Channel, message: Message) {
        let bend = &mut self.bends[channel.index()];
        match message {
            Message::NoteOff { note } => self.send_raw(channel, 0x80, note, 0),
            Message::NoteOn { note, velocity } => {
                let headroom = self.headroom[usize::from(note)];
                if headroom >= bend.highest() {
                    bend.lowest = bend.lowest.min(headroom);
                    self.send_raw(channel, 0x90, note, velocity);
                }
            }
            Message::Controller { controller, value } => {
                bend.follow(controller, value);
                if bend.lowest < bend.highest() {
                    bend.lowest = u8::MAX;
                    self.synthesizer
                        .note_off_all_channel(channel.index() as i32, true);
                }
                self.send_raw(channel, 0xB0, controller, value);
            }
            Message::Program(program) => self.send_raw(channel, 0xC0, program, 0),
            Message::PitchBend { fine, coarse } => self.send_raw(channel, 0xE0, fine, coarse),
        }
    }

    fn reset(&mut self) {
        self.synthesizer.reset();
        self.bends = [Bend::START; Channel::COUNT];
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.synthesizer.render(left, right);
    }
}

fn headroom(font: &rustysynth::SoundFont, sample_rate: u32) -> [u8; 128] {
    let mut headroom = [u8::MAX; 128];
    for preset in font.get_presets().iter().flat_map(|p| p.get_regions()) {
        let instrument = &font.get_instruments()[preset.get_instrument_id()];
        for region in instrument.get_regions() {
            let Some(top) = highest_pitch(font, preset, region, sample_rate) else {
                continue;
            };
            let first = preset
                .get_key_range_start()
                .max(region.get_key_range_start());
            let last = preset.get_key_range_end().min(region.get_key_range_end());
            for note in first.max(0)..=last.min(127) {
                let room = &mut headroom[note as usize];
                // This conversion stops at 0 and 255, and turns "not a number" into 0.
                *room = (*room).min((top - note as f32) as u8);
            }
        }
    }
    headroom
}

/// The pitch at which one step is as long as the loop. `None` for a sample that ends by itself.
fn highest_pitch(
    font: &rustysynth::SoundFont,
    preset: &PresetRegion,
    region: &InstrumentRegion,
    sample_rate: u32,
) -> Option<f32> {
    let length = region.get_sample_end_loop() - region.get_sample_start_loop();
    if region.get_sample_modes() == LoopMode::NoLoop || length <= 0 {
        return None;
    }
    let sample = &font.get_sample_headers()[region.get_sample_id()];
    let step = sample.get_sample_rate() as f32 / sample_rate as f32;
    let coarse = region.get_coarse_tune() + preset.get_coarse_tune();
    let fine = region.get_fine_tune() + preset.get_fine_tune();
    let tuning = coarse as f32 + fine as f32 / 100.0;
    let scale = (region.get_scale_tuning() + preset.get_scale_tuning()) as f32 / 100.0;
    // What the instrument itself adds, in hundredths.
    let own = [
        region.get_modulation_lfo_to_pitch() + preset.get_modulation_lfo_to_pitch(),
        region.get_vibrato_lfo_to_pitch() + preset.get_vibrato_lfo_to_pitch(),
        region.get_modulation_envelope_to_pitch() + preset.get_modulation_envelope_to_pitch(),
    ];
    let own = own.iter().map(|cents| cents.abs()).sum::<i32>() as f32 / 100.0;
    let room = 12.0 * (length as f32 / step).log2() - tuning;
    if scale < 0.0 {
        // Higher notes sound lower. No real instrument does this, so it stays silent.
        return Some(f32::NEG_INFINITY);
    }
    Some(region.get_root_key() as f32 + room / scale - own)
}

#[derive(Debug)]
pub enum SoundFontError {
    File(io::Error),
    /// The reason is for a log, not for the singer.
    Broken(String),
}

impl fmt::Display for SoundFontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => write!(f, "the SoundFont cannot be opened: {error}"),
            Self::Broken(reason) => write!(f, "not a usable SoundFont: {reason}"),
        }
    }
}

impl std::error::Error for SoundFontError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::{RATE, sound_font_bytes};

    /// The bytes of the SoundFont of the tests with another setting in place of this one.
    fn replace(bytes: &mut [u8], (setting, value): (u8, i16), new: (u8, i16)) {
        let bytes_of = |(setting, value): (u8, i16)| {
            let [low, high] = value.to_le_bytes();
            [setting, 0, low, high]
        };
        let old = bytes_of((setting, value));
        let at = bytes.windows(4).position(|b| b == old).unwrap();
        bytes[at..at + 4].copy_from_slice(&bytes_of(new));
    }

    const OCTAVE: (u8, i16) = (51, 12);

    /// The room of the note 60 when program 1 has these settings, one in its instrument in place of
    /// its octave and one in the program. Program 0 always leaves 90 semitones.
    fn room_of(instrument: (u8, i16), program: (u8, i16)) -> u8 {
        let mut bytes = sound_font_bytes();
        replace(&mut bytes, OCTAVE, instrument);
        replace(&mut bytes, (52, 0), program);
        headroom(&SoundFont::read(&bytes[..]).unwrap().0, RATE)[60]
    }

    fn room_with(setting: u8, value: i16) -> u8 {
        room_of((setting, value), (52, 0))
    }

    #[test]
    fn a_note_can_go_up_until_a_step_is_as_long_as_the_loop() {
        // A loop of 48 samples is 67 semitones, and the sample was recorded at the note 83.
        assert_eq!(room_with(51, 0), 90);
        assert_eq!(room_with(51, 12), 78);
        assert_eq!(room_with(52, 50), 89);
        assert_eq!(room_with(52, 0), 90);
        // Two semitones for each key.
        assert_eq!(room_with(56, 200), 56);
        assert_eq!(room_with(56, 0), 90);
        assert_eq!(room_with(56, -100), 0);
        // What the instrument does by itself, up or down: two waves and an envelope.
        for own in [5, 6, 7] {
            assert_eq!(room_with(own, 300), 87);
            assert_eq!(room_with(own, -300), 87);
        }

        // The settings of a program come on top.
        assert_eq!(room_of(OCTAVE, (51, 5)), 73);
        assert_eq!(room_of((52, 50), (52, 60)), 88);
        assert_eq!(room_of(OCTAVE, (56, 100)), 50);
        for own in [5, 6, 7] {
            assert_eq!(room_of((own, 300), (own, 300)), 84);
        }

        let font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
        let room = headroom(&font.0, RATE);
        assert_eq!([room[0], room[38], room[127]], [138, 100, 11]);
        assert_eq!(headroom(&font.0, RATE * 2)[127], 23);
    }

    #[test]
    fn a_sample_without_a_loop_has_no_limit() {
        let mut bytes = sound_font_bytes();
        for _ in 0..3 {
            replace(&mut bytes, (54, 1), (54, 0));
        }
        let font = SoundFont::read(&bytes[..]).unwrap();
        assert_eq!(headroom(&font.0, RATE), [u8::MAX; 128]);
    }

    #[test]
    fn an_empty_loop_is_no_loop() {
        let room = |end: u8| {
            let mut bytes = sound_font_bytes();
            let from_48_to_96 = [48, 0, 0, 0, 96, 0, 0, 0];
            let at = bytes.windows(8).position(|b| b == from_48_to_96).unwrap();
            bytes[at + 4] = end;
            headroom(&SoundFont::read(&bytes[..]).unwrap().0, RATE)[60]
        };
        assert_eq!([room(47), room(48)], [u8::MAX; 2]);
        // One sample: program 1 can go up 11 semitones, from 60 to 71.
        assert_eq!(room(49), 11);
    }

    #[test]
    fn follows_the_bend_range_and_the_tuning() {
        let mut bend = Bend::START;
        let mut highest = |controllers: &[(u8, u8)]| {
            for (controller, value) in controllers {
                bend.follow(*controller, *value);
            }
            bend.highest() - Bend::FINE
        };
        // Nothing is chosen yet.
        assert_eq!(highest(&[(6, 50)]), 2);
        assert_eq!(highest(&[(101, 0), (100, 0), (6, 12)]), 12);
        assert_eq!(highest(&[(100, 2), (6, 70)]), 18);
        // Tuning down gives no room for more bend: the bend can come first.
        assert_eq!(highest(&[(6, 10)]), 12);
        // Fine tuning, other controllers, and the settings of the maker of an instrument.
        assert_eq!(highest(&[(100, 1), (6, 127), (7, 127)]), 12);
        assert_eq!(highest(&[(100, 0), (99, 0), (6, 127)]), 12);
        assert_eq!(highest(&[(101, 0), (98, 0), (6, 127)]), 12);
        assert_eq!(highest(&[(101, 0), (6, 127)]), 127);
        // A reset keeps both, and the setting has to be chosen again.
        let tuned = [(6, 20), (100, 2), (6, 70), (121, 0), (6, 64)];
        assert_eq!(highest(&tuned), 26);
        assert_eq!(highest(&[(100, 0), (6, 0)]), 26);
        assert_eq!(highest(&[(101, 0), (6, 0)]), 6);
    }
}
