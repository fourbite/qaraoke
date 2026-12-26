//! Instrument sounds from a SoundFont file, and the synthesizer that plays them.

use std::{
    fmt,
    fs::File,
    io::{self, BufReader, Read},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::Arc,
};

use crate::music::{Channel, Message};
use rustysynth::{
    InstrumentRegion, LoopMode, PresetRegion, Synthesizer, SynthesizerError, SynthesizerSettings,
};

use crate::player::Synth;

/// The sounds of all instruments. Copies share the same memory.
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
            Ok(Ok(font)) if !font.get_presets().is_empty() => Ok(Self(Arc::new(font))),
            Ok(Ok(_)) => Err(SoundFontError::Broken("it has no instruments".into())),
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
            6 if self.is_registered && self.setting == (0, 0) => self.range = value,
            6 if self.is_registered && self.setting == (0, 2) => {
                self.tuning = value.saturating_sub(64);
            }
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
