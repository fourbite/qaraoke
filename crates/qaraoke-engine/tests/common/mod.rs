//! Sounds and songs made for the tests.

#[allow(dead_code)]
pub mod voices;

pub const RATE: u32 = 48_000;
const LOOP: usize = 48;
/// Ticks in a quarter note: with the usual tempo, one tick is a millisecond.
const QUARTER: u16 = 500;

/// Bytes of a SoundFont with one sine wave. Program 0 plays it as it is, program 1 an octave higher,
/// and the drums on key 38 only. Every note is held at full strength until it ends.
pub fn sound_font_bytes() -> Vec<u8> {
    // Ten rounds of 1000 Hz, which is close to the note 83.
    let wave = (0..LOOP * 10).flat_map(|i| {
        let turn = (i % LOOP) as f32 / LOOP as f32 * std::f32::consts::TAU;
        ((turn.sin() * 16_000.0) as i16).to_le_bytes()
    });
    // The format wants 46 empty samples after each one.
    let samples: Vec<u8> = wave.chain([0; 92]).collect();
    let end = (LOOP * 10) as u32;

    let info = list(
        b"INFO",
        &[(b"ifil", words(&[2, 1])), (b"INAM", b"Test\0\0".to_vec())],
    );
    let data = list(b"sdta", &[(b"smpl", samples)]);

    let preset = |name, program, bank, first_zone| {
        [text(name), words(&[program, bank, first_zone]), vec![0; 12]].concat()
    };
    let presets = [
        preset("Sine", 0, 0, 0),
        preset("Octave", 1, 0, 1),
        preset("Drums", 0, 128, 2),
        preset("EOP", 0, 0, 3),
    ];
    let instrument = |name, first_zone| [text(name), words(&[first_zone])].concat();
    let instruments = [
        instrument("Sine", 0),
        instrument("Octave", 1),
        instrument("Drum", 2),
        instrument("EOI", 3),
    ];
    // Each setting is a number and a value: 43 keys, 51 semitones up, 54 loop, 53 sample.
    let zones = [
        words(&[54, 1, 53, 0]),
        words(&[51, 12, 54, 1, 53, 0]),
        words(&[43, 38 << 8 | 38, 54, 1, 53, 0]),
    ];
    let sample = [
        text("Sine"),
        numbers(&[0, end, LOOP as u32, 2 * LOOP as u32, RATE]),
        vec![83, 0],
        words(&[0, 1]),
    ];
    let last_sample = [text("EOS"), vec![0; 26]];
    let parts = list(
        b"pdta",
        &[
            (b"phdr", presets.concat()),
            (b"pbag", words(&[0, 0, 1, 0, 3, 0, 4, 0])),
            (b"pmod", vec![0; 10]),
            // The instrument of each program. The second one has a setting that changes nothing.
            (b"pgen", words(&[41, 0, 52, 0, 41, 1, 41, 2, 0, 0])),
            (b"inst", instruments.concat()),
            (b"ibag", words(&[0, 0, 2, 0, 5, 0, 8, 0])),
            (b"imod", vec![0; 10]),
            (b"igen", [zones.concat(), words(&[0, 0])].concat()),
            (b"shdr", [sample.concat(), last_sample.concat()].concat()),
        ],
    );
    let body = [b"sfbk".to_vec(), info, data, parts].concat();
    chunk(b"RIFF", &body)
}

fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    [name, &(body.len() as u32).to_le_bytes(), body].concat()
}

fn list(name: &[u8; 4], chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let chunks = chunks.iter().flat_map(|(name, body)| chunk(name, body));
    let body: Vec<u8> = name.iter().copied().chain(chunks).collect();
    chunk(b"LIST", &body)
}

fn text(text: &str) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.resize(20, 0);
    bytes
}

fn words(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn numbers(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// Bytes of a MIDI file with these events: a tick and the raw bytes, in any order.
pub fn midi(events: &[(u32, &[u8])]) -> Vec<u8> {
    let mut events = events.to_vec();
    events.sort_by_key(|(tick, _)| *tick);

    let mut body = Vec::new();
    let mut last = 0;
    for (tick, event) in events {
        let distance = tick - last;
        last = tick;
        for shift in [21, 14, 7] {
            body.push((distance >> shift) as u8 | 0x80);
        }
        body.push(distance as u8 & 0x7F);
        body.extend(event);
    }

    let mut bytes = b"MThd\0\0\0\x06\0\0\0\x01".to_vec();
    bytes.extend(QUARTER.to_be_bytes());
    bytes.extend(b"MTrk");
    bytes.extend((body.len() as u32).to_be_bytes());
    bytes.extend(body);
    bytes
}
