use super::*;

const RATE: u32 = 48_000;

/// A `.wav` with this kind of numbers and content.
fn wav(kind: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    let frame = channels * bits / 8;
    let mut format = [kind, channels].map(u16::to_le_bytes).concat();
    format.extend(
        [rate, rate * u32::from(frame)]
            .map(u32::to_le_bytes)
            .concat(),
    );
    format.extend([frame, bits].map(u16::to_le_bytes).concat());
    riff(&[(b"fmt ", &format), (b"data", data)])
}

fn riff(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut body = b"WAVE".to_vec();
    for (name, chunk) in chunks {
        body.extend(*name);
        body.extend((chunk.len() as u32).to_le_bytes());
        body.extend(*chunk);
        body.resize(body.len().next_multiple_of(2), 0);
    }
    [b"RIFF", &(body.len() as u32).to_le_bytes()[..], &body].concat()
}

fn floats(samples: impl IntoIterator<Item = f32>) -> Vec<u8> {
    samples.into_iter().flat_map(f32::to_le_bytes).collect()
}

fn frames(file: &[u8]) -> Vec<[f32; 2]> {
    Clip::read(file).unwrap().frames
}

#[test]
fn every_kind_of_number_is_the_same_sound() {
    // An eighth up and down, quiet enough to stay as it is.
    let expected = [[0.015_625, 0.], [-0.015_625, 0.]];
    let kinds: [(u16, u16, Vec<u8>); 4] = [
        (
            PCM,
            16,
            [512_i16, 0, -512, 0].map(i16::to_le_bytes).concat(),
        ),
        (PCM, 24, vec![0, 0, 2, 0, 0, 0, 0, 0, 0xFE, 0, 0, 0]),
        (
            PCM,
            32,
            [1 << 25, 0, -1 << 25, 0].map(i32::to_le_bytes).concat(),
        ),
        (FLOAT, 32, floats([0.015_625, 0., -0.015_625, 0.])),
    ];
    for (kind, bits, data) in kinds {
        assert_eq!(
            frames(&wav(kind, 2, RATE, bits, &data)),
            expected,
            "{kind} {bits}"
        );
    }
    assert_eq!(
        frames(&wav(PCM, 2, RATE, 8, &[130, 128, 126, 128])),
        expected
    );
}

#[test]
fn one_channel_is_on_both_sides_and_other_chunks_are_skipped() {
    let data = 512_i16.to_le_bytes();
    let mut file = wav(PCM, 1, 8_000, 16, &data);
    assert_eq!(frames(&file), [[0.015_625; 2]]);
    let format = file.drain(20..36).collect::<Vec<_>>();
    let extensible = [
        &EXTENSIBLE.to_le_bytes()[..],
        &format[2..],
        &[22, 0, 16, 0, 0, 0, 0, 0, 1, 0],
        &[0; 14],
    ];
    let file = riff(&[
        (b"LIST", b"odd"),
        (b"fmt ", &extensible.concat()),
        (b"data", &data),
    ]);
    assert_eq!(frames(&file), [[0.015_625; 2]]);
}

#[test]
fn the_last_chunk_can_miss_the_byte_that_makes_it_even() {
    let mut file = wav(1, 1, 8000, 8, &[128, 255, 0]);
    let whole = frames(&file);
    file.pop();
    assert_eq!(frames(&file), whole);
}

#[test]
fn a_sound_has_up_to_10_seconds() {
    let of = |frames: usize| Clip::read(&wav(PCM, 2, 8_000, 16, &vec![0; frames * 4]));
    assert_eq!(of(80_000).unwrap().frames.len(), 80_000);
    assert_eq!(of(80_001), Err(ClipError));
    assert_eq!(of(0), Err(ClipError));
}

#[test]
fn what_is_no_sound_is_refused() {
    let data = [0; 24];
    for (kind, channels, rate, bits) in [
        (2, 1, RATE, 16),
        (PCM, 0, RATE, 16),
        (PCM, 3, RATE, 16),
        (PCM, 1, 7_999, 16),
        (PCM, 1, 192_001, 16),
        (PCM, 1, RATE, 0),
        (PCM, 1, RATE, 12),
        (FLOAT, 1, RATE, 64),
    ] {
        let file = wav(kind, channels, rate, bits, &data);
        assert_eq!(
            Clip::read(&file),
            Err(ClipError),
            "{kind} {channels} {rate} {bits}"
        );
    }
    for wrong in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
        for samples in [[0., wrong], [wrong, 0.]] {
            let file = wav(FLOAT, 2, RATE, 32, &floats(samples));
            assert_eq!(Clip::read(&file), Err(ClipError), "{wrong}");
        }
    }
    let good = wav(PCM, 1, RATE, 16, &data);
    for length in 0..good.len() {
        assert_eq!(Clip::read(&good[..length]), Err(ClipError), "{length}");
    }
    assert_eq!(Clip::read(&riff(&[(b"data", &data)])), Err(ClipError));
    let many = |count| {
        let mut chunks: Vec<(&[u8; 4], &[u8])> = vec![(b"more", b""); count];
        chunks.extend([(b"fmt ", &good[20..36]), (b"data", &data[..])]);
        Clip::read(&riff(&chunks))
    };
    assert!(many(99).is_ok());
    assert_eq!(many(100), Err(ClipError));
    // Half a frame is none.
    assert_eq!(Clip::read(&wav(PCM, 2, RATE, 16, &[0; 2])), Err(ClipError));
}

fn strength(samples: &[[f32; 2]]) -> f32 {
    let squares: f32 = samples.iter().flatten().map(|sample| sample * sample).sum();
    (squares / (2 * samples.len()) as f32).sqrt()
}

#[test]
fn a_loud_sound_gets_quieter_and_a_quiet_one_stays() {
    // A square wave, and one click in silence.
    let square = (0..RATE).map(|at| if at / 50 % 2 == 0 { 1. } else { -1. });
    let square = frames(&wav(FLOAT, 1, RATE, 32, &floats(square)));
    assert!((strength(&square) - STRONGEST).abs() < 1e-4);
    let click = (0..RATE).map(|at| if at == 9 { 5. } else { 0. });
    let click = frames(&wav(FLOAT, 1, RATE, 32, &floats(click)));
    assert!((click[9][0] - HIGHEST).abs() < 1e-6);
    // Loud for a moment only.
    let short = (0..RATE).map(|at| if (4800..7200).contains(&at) { 0.1 } else { 0. });
    let short = frames(&wav(FLOAT, 1, RATE, 32, &floats(short)));
    assert!((short[5000][0] - STRONGEST).abs() < 1e-4);
    let quiet = frames(&wav(FLOAT, 1, RATE, 32, &floats([0.01; 5000])));
    assert_eq!(quiet, [[0.01; 2]; 5000]);
    let silence = frames(&wav(FLOAT, 1, RATE, 32, &floats([0.; 50])));
    assert_eq!(silence, [[0.; 2]; 50]);
}

fn clip(rate: u32, frames: &[f32]) -> Arc<Clip> {
    let frames = frames.iter().map(|sample| [*sample, -*sample]).collect();
    Arc::new(Clip { rate, frames })
}

fn mixed(player: &mut ClipPlayer, frames: usize) -> Vec<f32> {
    let (mut left, mut right) = (vec![1.; frames], vec![1.; frames]);
    player.mix(&mut left, &mut right);
    let is_mirrored = left
        .iter()
        .zip(&right)
        .all(|(left, right)| (left + right - 2.).abs() < 1e-6);
    assert!(is_mirrored);
    left.into_iter().map(|sample| sample - 1.).collect()
}

#[test]
fn a_sound_is_added_once_at_the_speed_of_the_speaker() {
    let mut player = ClipPlayer::new(RATE);
    assert_eq!(mixed(&mut player, 2), [0., 0.]);
    assert!(!player.was_used());
    assert_eq!(player.start(Some(clip(RATE, &[0.5, 0.25]))), None);
    assert!(player.was_used());
    assert_eq!(mixed(&mut player, 1), [0.5]);
    assert_eq!(mixed(&mut player, 3), [0.25, 0., 0.]);
    // Half as many frames, with one between each two.
    let half = clip(RATE / 2, &[0.5, 0.25]);
    assert!(player.start(Some(half.clone())).is_some());
    assert_eq!(mixed(&mut player, 5), [0.5, 0.375, 0.25, 0.125, 0.]);
    // Twice as many: each second one.
    assert_eq!(
        player.start(Some(clip(RATE * 2, &[0.5, 0.1, 0.25]))),
        Some(half)
    );
    assert_eq!(mixed(&mut player, 3), [0.5, 0.25, 0.]);
}

#[test]
fn a_sound_that_is_taken_away_fades_without_a_jump() {
    let mut player = ClipPlayer::new(RATE);
    let long = clip(RATE, &[0.5; 2000]);
    player.start(Some(long.clone()));
    mixed(&mut player, 100);
    // It is given back only when the next one comes.
    assert_eq!(player.start(None), None);
    let end = mixed(&mut player, 1000);
    let mut before = 0.5;
    for sample in &end {
        assert!(
            (0. ..=0.0011).contains(&(before - sample)),
            "{before} {sample}"
        );
        before = *sample;
    }
    assert!(end[470] > 0. && end[481] == 0., "{} {}", end[470], end[481]);
    assert_eq!(player.start(Some(clip(RATE, &[0.5]))), Some(long));
    assert_eq!(mixed(&mut player, 1), [0.5]);
}

#[test]
fn the_size_is_in_frames_and_not_in_samples() {
    for channels in [1, 2] {
        let data = floats(vec![0.01; 300 * usize::from(channels)]);
        let clip = Clip::read(&wav(FLOAT, channels, RATE, 32, &data)).unwrap();
        assert_eq!(clip.size(), 300);
    }
}
