//! Plays songs with the real synthesizer into memory, and listens.

mod common;

use std::{path::Path, sync::Arc, time::Duration};

use common::{RATE, midi, sound_font_bytes};
use qaraoke_engine::{
    Clip, Command, Controls, Key, Renderer, SoundFont, SoundFontError, Speed, Volume, connect,
};
use qaraoke_song::{Channel, Music};

struct Band {
    renderer: Renderer,
    controls: Controls,
}

impl Band {
    /// Plays a song from its start.
    fn play(events: &[(u32, &[u8])]) -> Self {
        let (renderer, controls) =
            connect(&SoundFont::read(&sound_font_bytes()[..]).unwrap(), RATE).unwrap();
        let mut band = Self { renderer, controls };
        let music = Music::from_midi(&midi(events)).unwrap();
        band.send(Command::Load(Arc::new(music)));
        band.send(Command::Play);
        band
    }

    fn send(&mut self, command: Command) {
        self.controls.send(command).unwrap();
    }

    /// The left side of the next milliseconds.
    fn listen(&mut self, ms: usize) -> Vec<f32> {
        let mut samples = vec![0.0; ms * RATE as usize / 1000 * 2];
        for buffer in samples.chunks_mut(2 * 480) {
            self.renderer.render(buffer, 2, Duration::ZERO);
        }
        samples.into_iter().step_by(2).collect()
    }
}

/// The pitch as a MIDI note, from how often the wave goes up through zero.
fn note(samples: &[f32]) -> f32 {
    let ups: Vec<_> = (1..samples.len())
        .filter(|i| samples[i - 1] < 0.0 && samples[*i] >= 0.0)
        .collect();
    let rounds = (ups.len() - 1) as f32;
    let frames = (ups[ups.len() - 1] - ups[0]) as f32;
    69.0 + 12.0 * (rounds / frames * RATE as f32 / 440.0).log2()
}

fn loudness(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |most, sample| most.max(sample.abs()))
}

#[track_caller]
fn assert_note(samples: &[f32], expected: f32) {
    let heard = note(samples);
    assert!((heard - expected).abs() < 0.3, "{heard}, not {expected}");
}

#[track_caller]
fn assert_silent(samples: &[f32]) {
    let loudness = loudness(samples);
    assert!(loudness < 0.001, "{loudness}");
}

/// One long note with nothing else.
const NOTE: [(u32, &[u8]); 3] = [
    // No reverb, so that silence is silent.
    (0, &[0xB0, 91, 0]),
    (0, &[0x90, 72, 100]),
    (5000, &[0x80, 72, 0]),
];

#[test]
fn a_note_has_its_pitch_at_every_speed_and_key() {
    for (key, speed) in [(0, 100), (0, 50), (0, 150), (-12, 100), (7, 80), (12, 100)] {
        let mut band = Band::play(&NOTE);
        band.send(Command::Key(Key::new(key)));
        band.send(Command::Speed(Speed::new(speed)));
        assert_note(&band.listen(500), 72.0 + f32::from(key));
    }
}

#[test]
fn a_track_is_heard_when_it_starts_at_a_frame_that_cannot_be_read() {
    let mut band = Band::play(&[
        (0, b"\xFF\x54\x05\x40\0\0\x1D\0"),
        // At 60 beats a minute, a tick takes 2 ms.
        (0, b"\xFF\x51\x03\x0F\x42\x40"),
        (0, &[0xB0, 91, 0]),
        (500, &[0x90, 72, 100]),
        (5000, &[0x80, 72, 0]),
    ]);
    assert_silent(&band.listen(900));
    band.listen(200);
    assert_note(&band.listen(500), 72.0);
}

#[test]
fn the_song_after_a_seek_sounds_like_the_song_played_there() {
    let song: [(u32, &[u8]); 9] = [
        (0, &[0xB0, 91, 0]),
        (0, &[0xC0, 0]),
        (0, &[0xB0, 7, 100]),
        (1000, &[0xC0, 1]),
        (1100, &[0xB0, 7, 50]),
        // Half of the bend range of two semitones.
        (1200, &[0xE0, 0, 96]),
        (2000, &[0x90, 60, 100]),
        (3000, &[0x80, 60, 0]),
        (4000, &[0x80, 60, 0]),
    ];
    let mut played = Band::play(&song);
    played.listen(2000);
    let played = played.listen(500);
    assert_note(&played, 73.0);

    let mut band = Band::play(&song);
    band.listen(3500);
    band.send(Command::Seek(Duration::from_millis(2000)));
    let jumped = band.listen(500);
    assert_note(&jumped, 73.0);
    assert!((loudness(&jumped) - loudness(&played)).abs() < 0.001);
}

#[test]
fn nothing_sounds_after_a_note_is_cut_short() {
    let melody = Channel::from_number(1).unwrap();
    let silence: [fn(Channel) -> Command; 4] = [
        |_| Command::Pause,
        |_| Command::Stop,
        |_| Command::Seek(Duration::from_millis(4999)),
        |channel| Command::Mute(channel, true),
    ];
    for silence in silence {
        // With the pedal down, which would hold the note.
        let mut band = Band::play(&[&NOTE[..], &[(0, &[0xB0, 64, 127])]].concat());
        assert!(loudness(&band.listen(500)) > 0.01);
        band.send(silence(melody));
        band.listen(100);
        assert_silent(&band.listen(500));
    }
}

#[test]
fn the_pedal_does_not_catch_a_note_when_it_comes_back_at_once() {
    let melody = Channel::from_number(1).unwrap();
    let pairs = [
        (Command::Pause, Command::Play),
        (Command::Mute(melody, true), Command::Mute(melody, false)),
    ];
    for (silent, back) in pairs {
        let mut band = Band::play(&[&NOTE[..], &[(0, &[0xB0, 64, 127])]].concat());
        band.listen(500);
        band.send(silent);
        band.send(back);
        band.listen(100);
        assert_silent(&band.listen(500));
    }
}

/// Chooses a wide bend range and bends all the way up, on a high note that goes on.
#[test]
fn a_song_cannot_push_a_note_past_the_sample() {
    let wide: [(u32, &[u8]); 7] = [
        (0, &[0xB0, 101, 0]),
        (0, &[0xB0, 100, 0]),
        (100, &[0xB0, 6, 127]),
        (100, &[0xB0, 100, 2]),
        (100, &[0xB0, 6, 127]),
        (100, &[0xE0, 127, 127]),
        (5000, &[0x80, 127, 0]),
    ];
    // Before the bend, and after it.
    for start in [0, 200] {
        let note: [(u32, &[u8]); 1] = [(start, &[0x90, 127, 100])];
        let mut band = Band::play(&[&wide[..], &note].concat());
        band.listen(4000);
    }

    // The bend that songs use stays: an octave up on a normal note.
    let octave: [(u32, &[u8]); 5] = [
        (0, &[0xB0, 101, 0]),
        (0, &[0xB0, 100, 0]),
        (0, &[0xB0, 6, 12]),
        (0, &[0xE0, 127, 127]),
        (0, &[0x90, 60, 100]),
    ];
    let end: [(u32, &[u8]); 1] = [(1000, &[0x80, 60, 0])];
    assert_note(&Band::play(&[&octave[..], &end].concat()).listen(500), 72.0);
}

/// The highest note, bent all the way up. The song chooses a setting, makes it wide, resets all
/// controllers and then asks for a narrow one. The synthesizer keeps the wide one: the reset makes it
/// forget which setting "data entry" changes, and nothing else.
fn wide_bend_behind_a_reset(setting: u8, wide: u8, narrow: u8) -> Vec<f32> {
    Band::play(&[
        (0, &[0xB0, 91, 0]),
        (0, &[0xB0, 101, 0]),
        (0, &[0xB0, 100, setting]),
        (0, &[0xB0, 6, wide]),
        (0, &[0xB0, 121, 0]),
        (0, &[0xB0, 6, narrow]),
        (0, &[0xE0, 127, 127]),
        (0, &[0x90, 127, 100]),
        (1000, &[0x80, 127, 0]),
    ])
    .listen(500)
}

#[test]
fn a_song_cannot_hide_a_wide_bend_range_behind_a_reset() {
    assert_silent(&wide_bend_behind_a_reset(0, 24, 0));
}

#[test]
fn a_song_cannot_hide_a_high_tuning_behind_a_reset() {
    assert_silent(&wide_bend_behind_a_reset(2, 88, 64));
}

#[test]
fn a_reset_does_not_hide_a_high_note_that_sounds() {
    let mut band = Band::play(&[
        (0, &[0xB0, 91, 0]),
        (0, &[0x90, 127, 100]),
        (100, &[0xB0, 121, 0]),
        (100, &[0xB0, 101, 0]),
        (100, &[0xB0, 100, 0]),
        (100, &[0xB0, 6, 24]),
        (100, &[0xE0, 127, 127]),
        (1000, &[0x80, 127, 0]),
    ]);
    assert!(loudness(&band.listen(100)) > 0.01);
    band.listen(100);
    assert_silent(&band.listen(500));
}

#[test]
fn only_a_note_without_room_is_left_out() {
    // The highest note has room for 11 semitones, and 4 of them are kept free.
    for (range, is_heard) in [(7, true), (8, false)] {
        let range = [0xB0, 6, range];
        for (start, bend_at) in [(100, 0), (0, 100)] {
            let mut band = Band::play(&[
                (0, &[0xB0, 91, 0]),
                (0, &[0xB0, 101, 0]),
                (0, &[0xB0, 100, 0]),
                (bend_at, &range),
                (start, &[0x90, 127, 100]),
                (1000, &[0x80, 127, 0]),
            ]);
            band.listen(200);
            let loudness = loudness(&band.listen(200));
            assert_eq!(loudness > 0.01, is_heard, "{range:?} at {bend_at}");
        }
    }
}

#[test]
fn a_broken_sound_font_gives_an_error() {
    let whole = sound_font_bytes();
    assert!(SoundFont::read(&whole[..]).is_ok());
    for bytes in [
        &b""[..],
        b"RIFF",
        b"not a SoundFont",
        &whole[..whole.len() / 2],
    ] {
        assert!(matches!(
            SoundFont::read(bytes),
            Err(SoundFontError::Broken(_))
        ));
    }
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test.sf2");
    std::fs::write(&path, &whole).unwrap();
    assert!(SoundFont::open(&path).is_ok());
    let missing = SoundFont::open("no such file.sf2".as_ref());
    assert!(matches!(missing, Err(SoundFontError::File(_))));
}

#[test]
fn a_rate_the_synthesizer_cannot_follow_gives_an_error() {
    assert!(connect(&SoundFont::read(&sound_font_bytes()[..]).unwrap(), 8000).is_err());
    assert!(connect(&SoundFont::read(&sound_font_bytes()[..]).unwrap(), u32::MAX).is_err());
}

#[test]
fn sound_font_errors_say_what_is_wrong() {
    let file = SoundFont::open("no such file.sf2".as_ref()).err().unwrap();
    let start = "the SoundFont cannot be opened: ";
    assert!(file.to_string().starts_with(start), "{file}");
    let broken = SoundFont::read(&b""[..]).err().unwrap();
    let start = "not a usable SoundFont: ";
    assert!(broken.to_string().starts_with(start), "{broken}");
}

#[test]
fn a_damaged_sound_font_never_breaks_the_player() {
    let whole = sound_font_bytes();
    // The settings of the instruments are at the end, after the samples.
    let settings = whole.len() - 760;
    let song: [(u32, &[u8]); 4] = [
        (0, &[0x90, 60, 100]),
        (0, &[0x90, 127, 100]),
        (0, &[0x99, 38, 100]),
        (30, &[0x80, 60, 0]),
    ];
    let music = Music::from_midi(&midi(&song)).unwrap();
    // Plays the SoundFont with one byte changed. Gives whether it could be read.
    let play = |at: usize, value| {
        let mut bytes = whole.clone();
        bytes[at] = value;
        let Ok(font) = SoundFont::read(&bytes[..]) else {
            return false;
        };
        let (mut renderer, mut controls) = connect(&font, RATE).unwrap();
        controls
            .send(Command::Load(Arc::new(music.clone())))
            .unwrap();
        controls.send(Command::Play).unwrap();
        renderer.render(&mut [0.0; 2 * 256], 2, Duration::ZERO);
        true
    };
    let bytes: Vec<_> = (0..64).chain(settings..whole.len()).collect();
    std::thread::scope(|scope| {
        for part in bytes.chunks(bytes.len().div_ceil(4)) {
            scope.spawn(|| {
                let changes = part.iter().flat_map(|at| [(*at, 0x7F), (*at, 0xFF)]);
                let playable = changes.filter(|(at, value)| play(*at, *value)).count();
                assert!(playable > 50, "only {playable} could be played");
            });
        }
    });
}

#[test]
fn the_volume_changes_the_sound_without_a_click() {
    let mut band = Band::play(&[(0, &[0x90, 83, 100]), (5000, &[0x80, 83, 0])]);
    band.listen(200);
    let full = loudness(&band.listen(200));
    // The two sides are not the same, because of the echo.
    let right_side = |band: &mut Band| {
        let mut both = [0.0; 2 * 480];
        band.renderer.render(&mut both, 2, Duration::ZERO);
        let right: Vec<f32> = both.iter().skip(1).step_by(2).copied().collect();
        loudness(&right)
    };
    let full_right = right_side(&mut band);
    band.controls.set_volume(Volume::new(50));
    let heard = band.listen(200);
    // A quarter of the wave.
    let quiet = loudness(&heard[heard.len() / 2..]);
    assert!((quiet / full - 0.25).abs() < 0.01, "{quiet} of {full}");
    let quiet_right = right_side(&mut band);
    assert!((quiet_right / full_right - 0.25).abs() < 0.01);
    // The biggest step from one sample to the next is not bigger than in the sound itself.
    band.controls.set_volume(Volume::new(100));
    band.listen(200);
    let step = |heard: &[f32]| {
        let steps = heard.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        steps.fold(0.0_f32, f32::max)
    };
    let usual = step(&band.listen(200));
    // A buffer has whole waves, and at their start a jump would not click. So go to the top of one.
    let mut top = [0.0; 2 * 12];
    band.renderer.render(&mut top, 2, Duration::ZERO);
    band.controls.set_volume(Volume::new(0));
    // With the last sample before the change, where the jump would be.
    let end = [&top[22..23], &band.listen(200)].concat();
    assert!(step(&end) < usual * 1.1);
    assert_eq!(loudness(&end[end.len() / 2..]), 0.0);
}

#[test]
fn a_volume_from_before_the_first_song_counts_from_its_first_sample() {
    let (renderer, controls) =
        connect(&SoundFont::read(&sound_font_bytes()[..]).unwrap(), RATE).unwrap();
    let mut band = Band { renderer, controls };
    band.controls.set_volume(Volume::new(0));
    let music = Music::from_midi(&midi(&[(0, &[0x90, 83, 100]), (1000, &[0x80, 83, 0])])).unwrap();
    band.send(Command::Load(Arc::new(music)));
    band.send(Command::Play);
    assert_eq!(loudness(&band.listen(500)), 0.0);
}

/// A second of a square wave as loud as a file can have it.
fn loudest_sound() -> Arc<Clip> {
    let samples = (0..RATE).map(|at| if at / 24 % 2 == 0 { i16::MAX } else { i16::MIN });
    let samples: Vec<u8> = samples.flat_map(i16::to_le_bytes).collect();
    let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    file.extend([RATE, 2 * RATE].map(u32::to_le_bytes).concat());
    file.extend(b"\x02\0\x10\0data");
    file.extend((samples.len() as u32).to_le_bytes());
    file.extend(samples);
    Arc::new(Clip::read(&file).unwrap())
}

fn strength(samples: &[f32]) -> f32 {
    let squares: f32 = samples.iter().map(|sample| sample * sample).sum();
    (squares / samples.len() as f32).sqrt()
}

#[test]
fn the_loudest_sound_is_quieter_than_one_note_of_a_song() {
    let mut band = Band::play(&[(0, &[0x90, 60, 100]), (3000, &[0x80, 60, 0])]);
    let song = band.listen(500);
    band.send(Command::Pause);
    band.listen(500);
    band.send(Command::Sound(Some(loudest_sound())));
    let sound = band.listen(500);
    assert!(strength(&sound) > 0.015, "{}", strength(&sound));
    assert!(
        strength(&sound) < strength(&song),
        "{} and {}",
        strength(&sound),
        strength(&song)
    );
}

#[test]
fn a_sound_follows_the_volume_and_leaves_the_song_where_it_is() {
    let mut band = Band::play(&[(0, &[0x90, 60, 100]), (9000, &[0x80, 60, 0])]);
    band.listen(100);
    band.send(Command::Pause);
    band.listen(1000);
    let place = band.controls.position(Duration::ZERO);
    band.send(Command::Sound(Some(loudest_sound())));
    let loud = strength(&band.listen(300));
    band.controls.set_volume(Volume::new(50));
    band.listen(20);
    let half = strength(&band.listen(300));
    assert!((half / loud - 0.25).abs() < 0.01, "{half} and {loud}");
    band.send(Command::Sound(None));
    band.listen(20);
    assert_eq!(loudness(&band.listen(100)), 0.0);
    assert_eq!(band.controls.position(Duration::ZERO), place);
}

/// The volume was set before anything sounded, so the first sound has it from its start.
#[test]
fn a_sound_before_the_first_song_starts_with_the_volume() {
    let (renderer, controls) =
        connect(&SoundFont::read(&sound_font_bytes()[..]).unwrap(), RATE).unwrap();
    let mut band = Band { renderer, controls };
    band.controls.set_volume(Volume::new(0));
    band.send(Command::Sound(Some(loudest_sound())));
    assert_eq!(loudness(&band.listen(10)), 0.0);
    // From then on it changes without a jump.
    band.controls.set_volume(Volume::new(100));
    let first = band.listen(1)[..10].to_vec();
    assert!(loudness(&first) < 0.002, "{}", loudness(&first));
}
