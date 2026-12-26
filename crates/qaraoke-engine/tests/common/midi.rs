//! Makes songs for the tests.

/// Ticks in a quarter note: with the usual tempo, one tick is a millisecond.
const QUARTER: u16 = 500;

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
