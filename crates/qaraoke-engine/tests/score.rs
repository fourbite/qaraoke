//! Lets made-up singers sing to a made-up speaker, all the way from the samples to the score.

mod common;

use std::{f32::consts::TAU, sync::Arc, time::Duration};

use common::{
    RATE, midi, sound_font_bytes,
    voices::{LOUD, Noise, VOWELS, at, mix, sing},
};
use qaraoke_engine::{Command, Judge, Key, Singer, SoundFont, Speed, connect, listen};
use qaraoke_song::{Channel, Music};

const BUFFER: usize = 480;
const GUIDE: u8 = 4;
/// Of the song, in halves of a second.
const LENGTH: usize = 48;

/// The guide melody at each half of a second. It rests at the start and after every six seconds.
fn melody(half: usize) -> Option<u8> {
    let tune = [57, 60, 62, 64, 62, 60, 59, 57, 55, 57, 60, 59];
    (half >= 8 && half % 16 >= 4).then(|| tune[half % tune.len()])
}

/// Drums, a bass, chords and the guide melody.
fn song() -> Arc<Music> {
    let mut events: Vec<(u32, Vec<u8>)> = vec![(0, vec![0xC2, 1])];
    let mut play = |channel: u8, note: u8, loud: u8, half: usize| {
        let start = half as u32 * 500;
        events.push((start, vec![0x90 | channel, note, loud]));
        events.push((start + 460, vec![0x80 | channel, note, 0]));
    };
    for half in 0..LENGTH {
        let root = [45, 41, 48, 43][half / 4 % 4];
        play(1, root, 90, half);
        play(2, root + 12, 70, half);
        for over in [12, 16, 19] {
            play(0, root + over, 70, half);
        }
        play(9, 38, 60, half);
        if let Some(note) = melody(half) {
            play(GUIDE - 1, note, 110, half);
        }
    }
    let events: Vec<_> = events.iter().map(|(at, event)| (*at, &event[..])).collect();
    Arc::new(Music::from_midi(&midi(&events)).unwrap())
}

fn guide() -> Channel {
    Channel::from_number(GUIDE).unwrap()
}

/// How a song is sung.
#[derive(Clone, Copy)]
struct Stage {
    /// How many decibels the music is quieter than a voice in the microphone. Without it, the singer has
    /// headphones.
    under: Option<f32>,
    has_guide: bool,
    key: i8,
    speed: u8,
    /// How much later than it says the speaker is, in milliseconds.
    late: usize,
    /// The sockets of the interface with the microphone. It is in the last one.
    channels: u16,
    /// What the sound of the microphone is multiplied by.
    gain: f32,
    /// The frames in a buffer of the speaker and of the microphone.
    buffer: usize,
}

const STAGE: Stage = Stage {
    under: None,
    has_guide: true,
    key: 0,
    speed: 100,
    late: 0,
    channels: 1,
    gain: 1.0,
    buffer: BUFFER,
};

/// What the microphone gets of the music: from a small speaker without a bass, which likes some notes more than
/// others, in a room with echoes.
fn in_the_room(played: &[f32], late: usize) -> Vec<f32> {
    let turn = TAU * 520.0 / RATE as f32;
    let (mut bass, mut ring) = (0.0, [0.0; 2]);
    let speaker = |sample: &f32| {
        bass += (sample - bass) * 0.03;
        let now = sample + 2.0 * 0.98 * turn.cos() * ring[0] - 0.98 * 0.98 * ring[1];
        ring = [now, ring[0]];
        sample - bass + now * 0.005
    };
    let sound: Vec<f32> = played.iter().map(speaker).collect();
    let mut heard = vec![0.0; sound.len()];
    let echoes = [
        (12, 1.0),
        (31, 0.6),
        (47, -0.5),
        (90, 0.4),
        (170, -0.25),
        (260, 0.12),
    ];
    for (after, loud) in echoes {
        let after = (after + late) * RATE as usize / 1000;
        for (heard, sound) in heard[after..].iter_mut().zip(&sound) {
            *heard += sound * loud;
        }
    }
    heard
}

/// The sound of somebody who sings this note at each place in the song, in halves of a second, or nothing.
fn voice(seconds: f32, speed: f32, sings: &dyn Fn(f32) -> Option<f32>) -> Vec<f32> {
    let half = |second: f32| second * speed * 2.0;
    let sung = sing(seconds, VOWELS[0], |second| {
        sings(half(second)).unwrap_or(60.0)
    });
    let mut open = 0.0;
    let mouth = |(i, sample): (usize, f32)| {
        let is_open = sings(half(i as f32 / RATE as f32)).is_some();
        // It opens and closes in a hundredth of a second.
        open += (f32::from(u8::from(is_open)) - open) * 0.005;
        sample * open
    };
    let mut noise = Noise(5);
    let sung = sung.into_iter().enumerate().map(mouth);
    sung.map(|sample| sample + noise.next() * 0.0005).collect()
}

fn score(stage: Stage, sings: impl Fn(f32) -> Option<f32>) -> Option<u8> {
    let font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
    let (mut renderer, mut controls) = connect(&font, RATE).unwrap();
    let mut played = controls.take_played().unwrap();
    assert!(controls.take_played().is_none(), "it is given once");
    let song = song();
    let commands = [
        Command::Load(song.clone()),
        Command::Key(Key::new(stage.key)),
        Command::Speed(Speed::new(stage.speed)),
        Command::Mute(guide(), !stage.has_guide),
        Command::Play,
    ];
    for command in commands {
        controls.send(command).unwrap();
    }
    let speed = f32::from(stage.speed) / 100.0;
    let seconds = LENGTH as f32 / 2.0 / speed;
    let time = |i: usize| Duration::from_secs_f64((i * stage.buffer) as f64 / f64::from(RATE));

    // The music is there before anybody hears it, and the loudness of the room is known only at the end.
    let mut music = vec![0.0; (seconds * RATE as f32) as usize];
    let mut pieces = Vec::new();
    for (i, buffer) in music.chunks_mut(stage.buffer).enumerate() {
        renderer.render(buffer, 1, time(i));
        played.take(|samples, at| pieces.push((samples.to_vec(), at)));
    }
    let mut sound = voice(seconds, speed, &sings);
    if let Some(under) = stage.under {
        let loud = LOUD * 10.0_f32.powf(-under / 20.0);
        sound = mix(&sound, &at(loud, in_the_room(&music, stage.late)));
    }

    let (mut ear, mut heard) = listen(RATE);
    let mut singer = Singer::new(heard.sample_rate());
    let mut judge = Judge::new(&song, guide());
    let mut pieces = pieces.into_iter().peekable();
    let key = Key::new(stage.key);
    for (i, buffer) in sound.chunks(stage.buffer).enumerate() {
        while let Some((samples, at)) = pieces.next_if(|(_, at)| *at <= time(i + 1)) {
            singer.hear_music(&samples, played.sample_rate(), at);
        }
        let channels = usize::from(stage.channels);
        let mut frames = vec![0.0; buffer.len() * channels];
        for (frame, sample) in frames.chunks_mut(channels).zip(buffer) {
            frame[channels - 1] = *sample * stage.gain;
        }
        ear.take(&frames, stage.channels, time(i));
        heard.take(|samples, at| {
            for moment in singer.hear(samples, at) {
                judge.hear(moment.at.mul_f32(speed), moment.note, key);
            }
        });
    }
    judge.score()
}

fn perfect(half: f32) -> Option<f32> {
    melody(half as usize).map(f32::from)
}

fn an_octave_off(half: f32) -> Option<f32> {
    perfect(half).map(|note| note - 12.0)
}

fn half_of_the_notes(half: f32) -> Option<f32> {
    perfect(half).filter(|_| (half as usize).is_multiple_of(2))
}

fn silent(_: f32) -> Option<f32> {
    None
}

/// Syllables that fall, four or five in a second.
fn speaking(half: f32) -> Option<f32> {
    let syllable = half * 2.3;
    let start = 49.0 + (syllable.floor() * 2.7).sin() * 4.0;
    let is_open = syllable.fract() < 0.75 && melody(half as usize).is_some();
    is_open.then_some(start - 3.0 * syllable.fract())
}

/// Checks what each of the singers gets, from the best one to the ones without a score.
fn check(name: &str, stage: Stage) {
    let singers = [perfect, an_octave_off, half_of_the_notes, silent, speaking];
    let scores = singers.map(|sings| score(stage, sings));
    println!("{name}: {scores:?}");
    assert!(scores.is_sorted_by(|one, next| one >= next), "{scores:?}");
    let [perfect, octave, half, silent, speaking] = scores;
    assert!(perfect >= Some(90) && octave >= Some(80), "{scores:?}");
    assert!((Some(35)..=Some(70)).contains(&half), "{scores:?}");
    assert_eq!((silent, speaking), (None, None));
}

#[test]
fn singers_with_headphones_come_in_order() {
    check("headphones", STAGE);
}

#[test]
fn singers_beside_a_speaker_come_in_order() {
    let under = Some(12.0);
    check("speaker", Stage { under, ..STAGE });
}

#[test]
fn singers_beside_a_speaker_without_the_guide_melody_come_in_order() {
    let stage = Stage {
        under: Some(12.0),
        has_guide: false,
        ..STAGE
    };
    check("no guide melody", stage);
}

/// The guide melody is in the music, so without care the speaker would get a good score.
#[test]
fn the_speaker_is_no_singer() {
    for (under, late) in [(0.0, 0), (5.0, 0), (10.0, 0), (0.0, 250)] {
        let stage = Stage {
            under: Some(under),
            late,
            ..STAGE
        };
        assert_eq!(score(stage, silent), None, "{under} dB, {late} ms");
    }
}

#[test]
fn a_speaker_that_is_late_leaves_the_score() {
    let stage = Stage {
        under: Some(12.0),
        late: 200,
        ..STAGE
    };
    assert!(score(stage, perfect) >= Some(90));
}

#[test]
fn the_key_and_the_speed_belong_to_the_song() {
    for (key, speed) in [(5, 100), (-3, 130), (0, 70)] {
        let stage = Stage {
            key,
            speed,
            ..STAGE
        };
        let in_key = |half| perfect(half).map(|note| note + f32::from(key));
        assert!(score(stage, in_key) >= Some(90), "{key} {speed}");
    }
    let stage = Stage { key: 5, ..STAGE };
    assert_eq!(score(stage, perfect), None, "the notes of the other key");
}

#[test]
fn a_little_late_costs_little() {
    // A tenth of a second, which is a fifth of each note.
    let late = |half: f32| perfect((half - 0.2).max(0.0));
    assert!(score(STAGE, late) >= Some(90));
}

/// The voice is on one of eight sockets. The average of all of them would be too quiet to be a voice.
#[test]
fn a_big_interface_leaves_the_score() {
    let quiet = Stage {
        gain: 0.03,
        channels: 8,
        ..STAGE
    };
    assert!(score(quiet, perfect) >= Some(90));
}

/// As the speaker of a Mac has them, and a microphone in the same interface too.
#[test]
fn large_buffers_leave_the_score() {
    let stage = Stage {
        buffer: 2048,
        under: Some(10.0),
        ..STAGE
    };
    assert!(score(stage, perfect) >= Some(90));
    assert_eq!(score(stage, |_| None), None, "nobody sings");
}
