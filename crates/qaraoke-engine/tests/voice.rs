//! Finds the notes of voices that are made here. No person was recorded.

mod common;

use std::{f32::consts::TAU, sync::Arc, time::Duration};

use common::{RATE, midi, sound_font_bytes};
use qaraoke_engine::{Command, NoteFinder, SoundFont, Speed, SungNote, connect, listen};
use qaraoke_song::Music;

/// A microphone gives buffers of about 10 ms, and their length does not fit the rhythm of the finder.
const BUFFER: usize = 441;
/// The loudness of a voice near the microphone: the square root of the mean square.
const LOUD: f32 = 0.1;
/// Where the mouth makes a vowel louder, in Hz, and how much.
const AH: [(f32, f32); 3] = [(750.0, 1.0), (1200.0, 0.6), (2600.0, 0.2)];
const EE: [(f32, f32); 3] = [(300.0, 1.0), (2300.0, 0.3), (3000.0, 0.2)];
const OO: [(f32, f32); 3] = [(350.0, 1.0), (800.0, 0.2), (2400.0, 0.03)];
const VOWELS: [[(f32, f32); 3]; 3] = [AH, EE, OO];

/// The same numbers each time, evenly from -1 to 1.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn frequency(note: f32) -> f32 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

fn note(frequency: f32) -> f32 {
    69.0 + 12.0 * (frequency / 440.0).log2()
}

fn tone(frequency: f32, rate: u32, seconds: f32) -> Vec<f32> {
    let turn = |i: usize| (i as f64 * f64::from(frequency) / f64::from(rate)).fract() as f32;
    let length = (seconds * rate as f32) as usize;
    (0..length).map(|i| (turn(i) * TAU).sin() * LOUD).collect()
}

fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Makes the sound this loud.
fn at(loud: f32, mut samples: Vec<f32>) -> Vec<f32> {
    let gain = loud / loudness(&samples);
    samples.iter_mut().for_each(|sample| *sample *= gain);
    samples
}

fn mix(one: &[f32], other: &[f32]) -> Vec<f32> {
    one.iter().zip(other).map(|(a, b)| a + b).collect()
}

/// How loud a vowel makes each overtone up to 5,000 Hz.
fn strengths(frequency: f32, vowel: [(f32, f32); 3]) -> Vec<f32> {
    let overtones = (1..=(5000.0 / frequency) as usize).map(|number| {
        let at = frequency * number as f32;
        let near = |(formant, loud): (f32, f32)| loud / (1.0 + ((at - formant) / 120.0).powi(2));
        (vowel.into_iter().map(near).sum::<f32>() + 0.05) / number as f32
    });
    overtones.collect()
}

/// A voice that sings the note `melody` gives for each second. Its rounds are never quite alike, and there is
/// breath in it.
fn sing(seconds: f32, vowel: [(f32, f32); 3], melody: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut noise = Noise(1);
    let (mut turn, mut waver) = (0.0_f32, 0.0_f32);
    let mut overtones = Vec::new();
    let samples = (0..(seconds * RATE as f32) as usize).map(|i| {
        waver += (noise.next() - waver) * 0.01;
        let frequency = frequency(melody(i as f32 / RATE as f32) + waver);
        if i % 48 == 0 {
            overtones = strengths(frequency, vowel);
        }
        turn = (turn + frequency / RATE as f32).fract();
        // Each overtone follows from the two before it, which is quicker than asking for its sine.
        let (sine, cosine) = (turn * TAU).sin_cos();
        let (mut before, mut now) = (0.0, sine);
        let mut sample = noise.next() * 0.03;
        for strength in &overtones {
            sample += now * strength;
            (before, now) = (now, 2.0 * cosine * now - before);
        }
        sample
    });
    at(LOUD, samples.collect())
}

fn hear(samples: &[f32], rate: u32) -> Vec<SungNote> {
    let mut finder = NoteFinder::new(rate);
    let mut notes = Vec::new();
    for (i, buffer) in samples.chunks(BUFFER).enumerate() {
        let sung_at = Duration::from_secs_f64((i * BUFFER) as f64 / f64::from(rate));
        notes.extend(finder.hear(buffer, sung_at));
    }
    notes
}

/// How many of a hundred moments of a voice got the right note, and how many got a wrong one. The others
/// got none. A right one is less than half a semitone off.
#[derive(Clone, Copy, Default)]
struct Found {
    right: f32,
    wrong: f32,
}

fn compare(samples: &[f32], melody: impl Fn(f32) -> f32) -> Found {
    let notes = hear(samples, RATE);
    // A steady tone gets a note each time that the finder looks.
    let looks = hear(&tone(220.0, RATE, samples.len() as f32 / RATE as f32), RATE).len() as f32;
    let is_right = |sung: &&SungNote| (sung.note - melody(sung.sung_at.as_secs_f32())).abs() < 0.5;
    let right = notes.iter().filter(is_right).count() as f32;
    Found {
        right: right / looks * 100.0,
        wrong: (notes.len() as f32 - right) / looks * 100.0,
    }
}

/// Sings a melody with each vowel, prints what was found, and gives all of it together.
fn try_voice(name: &str, change: impl Fn(Vec<f32>) -> Vec<f32>, melody: fn(f32) -> f32) -> Found {
    let mut all = Found::default();
    for vowel in VOWELS {
        let found = compare(&change(sing(4.0, vowel, melody)), melody);
        all.right += found.right / VOWELS.len() as f32;
        all.wrong += found.wrong / VOWELS.len() as f32;
    }
    println!("{name}: {:.1}% right, {:.1}% wrong", all.right, all.wrong);
    all
}

/// Half a second for each note, from D3 to D4.
fn tune(second: f32) -> f32 {
    [50, 54, 57, 62, 59, 57, 55, 52][(second * 2.0) as usize % 8] as f32
}

/// Drums, a bass and chords, as the test's SoundFont plays them.
fn music(seconds: usize) -> Vec<f32> {
    let mut events: Vec<(u32, Vec<u8>)> = vec![(0, vec![0xC2, 1])];
    for beat in 0..seconds as u32 * 2 {
        let (start, end) = (beat * 500, beat * 500 + 450);
        let root = [38, 43, 45, 38][beat as usize / 4 % 4];
        let chord = [
            (1, root),
            (0, root + 24),
            (0, root + 28),
            (0, root + 31),
            (2, root + 24),
        ];
        for (channel, note) in chord {
            events.push((start, vec![0x90 | channel, note, 90]));
            events.push((end, vec![0x80 | channel, note, 0]));
        }
        events.push((start, vec![0x99, 38, 60]));
        events.push((start + 60, vec![0x89, 38, 0]));
    }
    let events: Vec<_> = events.iter().map(|(at, event)| (*at, &event[..])).collect();
    let font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
    let (mut renderer, mut controls) = connect(&font, RATE).unwrap();
    let song = Arc::new(Music::from_midi(&midi(&events)).unwrap());
    controls.send(Command::Load(song)).unwrap();
    controls.send(Command::Play).unwrap();
    let mut samples = vec![0.0; seconds * RATE as usize];
    for buffer in samples.chunks_mut(480) {
        renderer.render(buffer, 1, Duration::ZERO);
    }
    samples
}

#[test]
fn a_steady_tone_is_found_at_every_rate() {
    for rate in [8000, 16_000, 22_050, 44_100, 48_000, 96_000, 192_000] {
        for frequency in [78.0, 80.0, 81.7, 110.0, 196.0, 440.0, 622.25, 987.8, 1000.0] {
            let notes = hear(&tone(frequency, rate, 0.5), rate);
            assert!(
                notes.len() >= 20,
                "{} at {frequency} Hz, {rate}",
                notes.len()
            );
            // Three rounds of a low tone are few to compare.
            let limit = if frequency < 100.0 { 0.2 } else { 0.05 };
            for sung in notes {
                let off = sung.note - note(frequency);
                assert!(off.abs() < limit, "{off} at {frequency} Hz, {rate}");
                assert!(
                    sung.sureness > 0.95 && sung.sureness <= 1.0,
                    "{sung:?} {rate}"
                );
            }
        }
    }
}

#[test]
fn a_tone_that_nobody_sings_is_no_note() {
    for rate in [16_000, 44_100, 48_000] {
        for frequency in [
            20.0, 50.0, 60.0, 70.0, 1100.0, 1250.0, 1500.0, 1730.0, 2100.0, 2700.0, 5000.0, 7900.0,
        ] {
            let notes = hear(&tone(frequency, rate, 0.5), rate);
            assert_eq!(notes, [], "{frequency} Hz, {rate}");
        }
    }
}

/// Only some of the samples are kept, and a high tone must not come back as a low one.
#[test]
fn a_whistle_is_no_note() {
    for rate in [44_100, 48_000, 96_000] {
        for frequency in [10_000.0, 11_800.0, 12_300.0, 14_500.0, 16_600.0, 19_000.0] {
            let notes = hear(&tone(frequency, rate, 0.5), rate);
            assert_eq!(notes, [], "{frequency} Hz, {rate}");
        }
    }
}

/// Two octaves in a second: a hundredth of a second is a quarter of a semitone.
#[test]
fn a_note_has_the_time_at_which_it_was_sung() {
    for lowest in [42.0, 56.0] {
        let melody = |second: f32| lowest + 24.0 * second;
        let mut turn = 0.0;
        let slide: Vec<_> = (0..RATE)
            .map(|i| {
                turn = (turn + frequency(melody(i as f32 / RATE as f32)) / RATE as f32).fract();
                (turn * TAU).sin() * LOUD
            })
            .collect();
        let notes = hear(&slide, RATE);
        assert!(notes.len() >= 45, "{}", notes.len());
        let early = |sung: &SungNote| (sung.note - melody(sung.sung_at.as_secs_f32())) / 24.0;
        let early = notes.iter().map(early).sum::<f32>() / notes.len() as f32;
        println!("{:.2} ms early", early * 1000.0);
        assert!(early.abs() < 0.001, "{early}");
    }
}

#[test]
fn a_twentieth_of_a_second_is_enough() {
    let notes = |seconds| hear(&tone(220.0, RATE, seconds), RATE).len();
    assert_eq!(notes(0.05), 0);
    assert_eq!(notes(0.055), 1);
    // And then 50 times a second.
    assert_eq!(notes(1.055), 51);
}

#[test]
fn silence_and_noise_are_no_note() {
    assert_eq!(hear(&vec![0.0; RATE as usize], RATE), []);
    assert_eq!(hear(&vec![0.5; RATE as usize], RATE), []);

    let mut noise = Noise(7);
    let white: Vec<_> = (0..RATE * 20).map(|_| noise.next()).collect();
    // Each time smoother: a fan, then wind and a table that somebody knocks against.
    let smoother = |samples: &[f32], share: f32| {
        let mut value = 0.0;
        let follow = |sample: &f32| {
            value += (sample - value) * share;
            value
        };
        samples.iter().map(follow).collect::<Vec<_>>()
    };
    let fan = smoother(&white, 0.1);
    let wind = smoother(&white, 0.005);
    for (name, samples) in [("white", white), ("fan", fan), ("wind", wind)] {
        for loud in [0.3, 0.01] {
            let notes = hear(&at(loud, samples.clone()), RATE);
            println!("{name} noise: {} notes in 20 seconds", notes.len());
            assert!(notes.len() <= 1, "{name}: {}", notes.len());
        }
    }
}

#[test]
fn a_sound_that_is_too_quiet_is_no_note() {
    let quiet = |loud| hear(&at(loud, tone(220.0, RATE, 0.5)), RATE).len();
    assert_eq!(quiet(0.0008), 0);
    assert!(quiet(0.0013) >= 20);
}

#[test]
fn a_steady_voice() {
    let found = try_voice("steady", |voice| voice, |_| 57.0);
    assert!(found.right >= 98.0 && found.wrong <= 1.0);
}

#[test]
fn a_voice_that_sings_a_tune() {
    let found = try_voice("a tune", |voice| voice, tune);
    assert!(found.right >= 90.0 && found.wrong <= 5.0);
}

#[test]
fn a_voice_that_slides() {
    // An octave up and down again in four seconds.
    let found = try_voice(
        "sliding",
        |voice| voice,
        |second| 50.0 + 12.0 * (1.0 - (second / 2.0 % 2.0 - 1.0).abs()),
    );
    assert!(found.right >= 95.0 && found.wrong <= 2.0);
}

#[test]
fn a_voice_with_vibrato() {
    // A semitone to each side, six times a second.
    let found = try_voice(
        "vibrato",
        |voice| voice,
        |second| 60.0 + (second * 6.0 * TAU).sin(),
    );
    assert!(found.right >= 95.0 && found.wrong <= 2.0);
}

#[test]
fn a_voice_an_octave_higher_and_lower() {
    // The tune starts at D3, and a whole octave lower would go under 80 Hz.
    let higher = try_voice(
        "an octave higher",
        |voice| voice,
        |second| tune(second) + 12.0,
    );
    let highest = try_voice("up to 988 Hz", |voice| voice, |second| tune(second) + 21.0);
    let lower = try_voice("down to 82 Hz", |voice| voice, |second| tune(second) - 10.0);
    for found in [higher, highest, lower] {
        assert!(found.right >= 85.0 && found.wrong <= 6.0);
    }
}

#[test]
fn a_quiet_voice() {
    // 46 dB under the loudest, in a room that is not quite still.
    let mut noise = Noise(3);
    let room: Vec<_> = (0..RATE * 4).map(|_| noise.next() * 0.0005).collect();
    let found = try_voice("quiet", |voice| mix(&at(0.005, voice), &room), tune);
    assert!(found.right >= 90.0 && found.wrong <= 5.0);
}

#[test]
fn a_voice_with_the_music_in_the_background() {
    let music = music(4);
    let mut shares = Vec::new();
    for under in [20.0, 10.0, 6.0, 3.0] {
        let music = at(LOUD * 10.0_f32.powf(-under / 20.0), music.clone());
        let name = format!("with the music {under} dB under the voice");
        shares.push(try_voice(&name, |voice| mix(&voice, &music), tune));
    }
    // Nobody sings: what is found then is the music itself, and nothing here can tell.
    println!(
        "only music: {} notes in 4 seconds",
        hear(&music, RATE).len()
    );
    assert!(shares[0].right >= 85.0 && shares[0].wrong <= 6.0);
    assert!(shares[1].right >= 85.0 && shares[1].wrong <= 6.0);
    assert!(shares[2].right >= 70.0 && shares[2].wrong <= 15.0);
}

#[test]
fn a_broken_microphone_does_no_harm() {
    let voice = tone(220.0, RATE, 0.5);
    let mut finder = NoteFinder::new(RATE);
    for broken in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
    ] {
        finder.hear(&[broken; 1000], Duration::ZERO);
        finder.hear(&[], Duration::ZERO);
        // The first half may still have some of it.
        finder.hear(&voice, Duration::ZERO);
        let notes = finder.hear(&voice, Duration::ZERO);
        assert!(notes.len() >= 20, "after {broken}: {}", notes.len());
        assert!(notes.iter().all(|sung| (sung.note - 57.0).abs() < 0.1));
    }
    // No device has these rates.
    for rate in [0, 1, 100, u32::MAX] {
        NoteFinder::new(rate).hear(&voice, Duration::MAX);
    }
}

/// The microphone went away for a while. Two halves of a note that do not fit are not one note, and the times
/// after the hole are right.
#[test]
fn a_hole_in_the_sound_starts_again() {
    let voice = tone(220.0, RATE, 0.045);
    let second = Duration::from_secs(1);
    let mut finder = NoteFinder::new(RATE);
    assert_eq!(finder.hear(&voice, second), []);
    assert_eq!(finder.hear(&voice, second * 2), []);
    // The clock of a device may shake.
    let sung_at = second * 2 + Duration::from_millis(50);
    let notes = finder.hear(&voice, sung_at);
    assert!(!notes.is_empty());
    assert!(notes.iter().all(|sung| sung.sung_at > second * 2));
}

/// A slow speaker and a slow microphone, and a singer who sings the note that they hear.
#[test]
fn a_note_belongs_to_the_place_in_the_song_that_the_singer_heard() {
    const SPEAKER: Duration = Duration::from_millis(150);
    const MICROPHONE: Duration = Duration::from_millis(80);
    let frames = RATE as usize / 100;
    let length = Duration::from_millis(10);

    let font = SoundFont::read(&sound_font_bytes()[..]).unwrap();
    // One tick is a millisecond: a new note every half second.
    let mut events: Vec<(u32, Vec<u8>)> = Vec::new();
    for i in 0..8 {
        let note = tune(i as f32 / 2.0) as u8;
        events.push((i * 500, vec![0x90, note, 100]));
        events.push((i * 500 + 500, vec![0x80, note, 0]));
    }
    let events: Vec<_> = events.iter().map(|(at, event)| (*at, &event[..])).collect();
    let song = Arc::new(Music::from_midi(&midi(&events)).unwrap());

    for speed in [100, 150, 50] {
        let (mut renderer, mut controls) = connect(&font, RATE).unwrap();
        controls.send(Command::Load(Arc::clone(&song))).unwrap();
        controls.send(Command::Speed(Speed::new(speed))).unwrap();
        controls.send(Command::Play).unwrap();
        let mut finder = NoteFinder::new(RATE);
        // What the singer sang and nobody has worked on yet.
        let mut on_the_way = std::collections::VecDeque::new();
        let (mut right, mut all) = (0, 0);
        for i in 0..240 {
            let now = Duration::from_secs(5) + length * i;
            let mut sound = vec![0.0; frames];
            renderer.render(&mut sound, 1, now + SPEAKER);
            on_the_way.push_back((now + SPEAKER, sound));
            // The sound reaches the singer, and comes in from the microphone after its delay.
            while on_the_way
                .front()
                .is_some_and(|(sung, _)| *sung + MICROPHONE <= now)
            {
                let (_, sound) = on_the_way.pop_front().unwrap();
                for sung in finder.hear(&sound, now - MICROPHONE) {
                    let place = controls.place_at(sung.sung_at).unwrap().as_secs_f32();
                    all += 1;
                    right += u32::from((sung.note - tune(place)).abs() < 0.5);
                }
            }
        }
        println!("at {speed}%: {right} of {all}");
        assert!(all > 80, "{all}");
        // Only the moments at which one note goes over to the next may be wrong.
        assert!(right * 100 >= all * 93, "{right} of {all} at {speed}%");
    }
}

/// The whole way from the callback of a microphone with two channels to the notes.
#[test]
fn the_sound_of_a_microphone_gives_notes_with_their_times() {
    let voice = tone(220.0, RATE, 1.0);
    let (mut ear, mut heard) = listen(RATE);
    let mut finder = NoteFinder::new(heard.sample_rate());
    let start = Duration::from_secs(5);
    let mut notes = Vec::new();
    for (number, buffer) in voice.chunks(BUFFER).enumerate() {
        let both: Vec<f32> = buffer.iter().flat_map(|sample| [*sample; 2]).collect();
        let late = Duration::from_secs_f64((number * BUFFER) as f64 / f64::from(RATE));
        ear.take(&both, 2, start + late);
        heard.take(|samples, sung_at| notes.extend(finder.hear(samples, sung_at)));
    }
    assert!(notes.len() >= 45, "{}", notes.len());
    assert!(notes.iter().all(|sung| (sung.note - 57.0).abs() < 0.1));
    let second = start..start + Duration::from_secs(1);
    assert!(notes.iter().all(|sung| second.contains(&sung.sung_at)));
}

/// Only a release build says something about the time:
/// `cargo test --release -p qaraoke-engine --test voice -- --ignored --nocapture`
#[test]
#[ignore = "measures time in a release build"]
fn uses_less_than_a_twentieth_of_a_core() {
    let voice = sing(60.0, AH, tune);
    let start = std::time::Instant::now();
    let notes = hear(&voice, RATE).len();
    let share = start.elapsed().as_secs_f64() / 60.0 * 100.0;
    println!("{notes} notes in a minute, with {share:.3}% of one core");
    assert!(share < 5.0);
}
