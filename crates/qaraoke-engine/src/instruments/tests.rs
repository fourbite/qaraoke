use super::*;

/// One frame is a millisecond.
const RATE: u32 = 1000;

fn channel(number: u8) -> Channel {
    Channel::from_number(number).unwrap()
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn on(note: u8, velocity: u8) -> Message {
    Message::NoteOn { note, velocity }
}

fn off(note: u8) -> Message {
    Message::NoteOff { note }
}

fn set(controller: u8, value: u8) -> Message {
    Message::Controller { controller, value }
}

/// A meter that heard these on channel 1, which is as loud as it can be.
fn heard(messages: &[Message]) -> Meter {
    let mut meter = Meter::new(RATE);
    meter.send(channel(1), set(VOLUME, 127));
    for message in messages {
        meter.send(channel(1), *message);
    }
    meter
}

/// The strengths in the order of the groups, in percent.
fn percent(strengths: Strengths) -> [u8; 5] {
    Instruments::ALL.map(|group| (strengths.of(group) * 100.0).round() as u8)
}

#[test]
fn every_program_moves_its_own_group() {
    let groups = [
        (0, 15, 2),
        (16, 23, 3),
        (24, 31, 2),
        (32, 39, 1),
        (40, 103, 3),
        (104, 108, 2),
        (109, 111, 3),
        (112, 119, 0),
        (120, 127, 3),
    ];
    for (first, last, group) in groups {
        for program in [first, last] {
            let meter = heard(&[Message::Program(program), on(60, 127)]);
            let mut expected = [0; 5];
            expected[group] = 100;
            assert_eq!(percent(meter.strengths()), expected, "program {program}");
        }
    }
}

#[test]
fn the_drum_channel_and_the_melody_need_no_program() {
    let mut meter = Meter::new(RATE);
    meter.set_melody(Some(channel(4)));
    for number in [10, 4] {
        meter.send(channel(number), set(VOLUME, 127));
        meter.send(channel(number), on(38, 127));
    }
    assert_eq!(percent(meter.strengths()), [100, 0, 0, 0, 100]);
    meter.set_melody(None);
    assert_eq!(percent(meter.strengths()), [100, 0, 100, 0, 0]);
}

#[test]
fn velocity_volume_and_expression_make_it_strong() {
    let mut meter = Meter::new(RATE);
    meter.send(channel(1), on(60, 127));
    // The volume that a song starts with is 100 of 127.
    assert_eq!(percent(meter.strengths()), [0, 0, 79, 0, 0]);
    let strength = |messages: &[Message]| percent(heard(messages).strengths())[2];
    assert_eq!(strength(&[on(60, 64)]), 51);
    assert_eq!(strength(&[on(60, 127), set(EXPRESSION, 64)]), 51);
    assert_eq!(strength(&[on(60, 127), set(VOLUME, 64)]), 51);
    // Another controller, and all of them as they were. The volume stays then.
    assert_eq!(strength(&[on(60, 127), set(1, 0)]), 100);
    let back = [
        on(60, 127),
        set(VOLUME, 64),
        set(EXPRESSION, 0),
        set(RESET_CONTROLLERS, 0),
    ];
    assert_eq!(strength(&back), 51);
}

#[test]
fn the_strongest_note_and_the_strongest_channel_count() {
    let mut meter = heard(&[on(60, 127), on(64, 30)]);
    meter.send(channel(2), on(60, 40));
    assert_eq!(percent(meter.strengths()), [0, 0, 100, 0, 0]);
}

#[test]
fn a_struck_note_fades_also_while_it_is_held() {
    let mut meter = heard(&[on(60, 127)]);
    meter.advance(100);
    assert_eq!(percent(meter.strengths())[2], 72);
    meter.advance(200);
    assert_eq!(percent(meter.strengths())[2], 37);
    // A weaker one does not make it weaker.
    meter.send(channel(1), on(62, 10));
    assert_eq!(percent(meter.strengths())[2], 37);
}

#[test]
fn a_held_note_of_strings_stays_and_then_fades() {
    let mut meter = heard(&[Message::Program(48), on(60, 127), on(127, 127)]);
    meter.advance(5000);
    meter.send(channel(1), off(60));
    meter.advance(5000);
    assert_eq!(percent(meter.strengths())[3], 100);
    meter.send(channel(1), off(127));
    meter.advance(300);
    assert_eq!(percent(meter.strengths())[3], 37);
}

#[test]
fn the_end_of_a_note_is_only_about_that_note() {
    let mut meter = heard(&[Message::Program(48), on(60, 127), off(62)]);
    meter.advance(300);
    assert_eq!(percent(meter.strengths())[3], 100);
    meter.send(channel(1), off(60));
    meter.advance(300);
    assert_eq!(percent(meter.strengths())[3], 37);
}

#[test]
fn a_melody_is_held_on_any_instrument() {
    let mut meter = heard(&[on(60, 127)]);
    meter.set_melody(Some(channel(1)));
    meter.advance(5000);
    assert_eq!(percent(meter.strengths())[4], 100);
}

#[test]
fn notes_can_end_all_at_once() {
    let strings = [Message::Program(48), on(60, 127)];
    let mut meter = heard(&strings);
    meter.send(channel(1), set(NOTES_OFF, 0));
    assert_eq!(percent(meter.strengths())[3], 100);
    meter.advance(300);
    assert_eq!(percent(meter.strengths())[3], 37);

    let mut meter = heard(&strings);
    meter.send(channel(1), set(SOUND_OFF, 0));
    assert_eq!(percent(meter.strengths())[3], 0);

    let mut meter = heard(&strings);
    meter.reset();
    assert_eq!(percent(meter.strengths()), [0; 5]);
    // The program is gone too.
    meter.send(channel(1), on(60, 127));
    assert_eq!(percent(meter.strengths()), [0, 0, 79, 0, 0]);
}

fn strengths(first: f32) -> Strengths {
    Strengths::new([first, 0.2, 0.4, 0.6, 1.0])
}

#[test]
fn every_strength_is_found_at_its_place() {
    let (mut writer, reader) = strength_channel();
    writer.write(ms(0), ms(50), strengths(0.8));
    writer.write(ms(50), ms(70), strengths(0.0));
    assert_eq!(percent(reader.read(ms(0))), [80, 20, 40, 60, 100]);
    assert_eq!(reader.read(ms(39)), strengths(0.8));
    // The later one of two in the same step.
    assert_eq!(reader.read(ms(40)), strengths(0.0));
    assert_eq!(reader.read(ms(79)), strengths(0.0));
    assert_eq!(reader.read(ms(80)), Strengths::default());
}

#[test]
fn the_last_five_seconds_are_known_at_the_end_of_the_longest_song() {
    let (mut writer, reader) = strength_channel();
    let end = Duration::from_secs(24 * 60 * 60);
    writer.write(end - ms(5000), end, strengths(0.5));
    assert_eq!(reader.read(end), strengths(0.5));
    assert_eq!(reader.read(end - ms(5000)), strengths(0.5));
    assert_eq!(reader.read(end - ms(5200)), Strengths::default());
    // The same word, one round before.
    assert_eq!(reader.read(end - STEP * 256), Strengths::default());
}

#[test]
fn nothing_is_left_after_a_jump() {
    let (mut writer, reader) = strength_channel();
    writer.write(ms(0), ms(100), strengths(0.5));
    writer.clear();
    for at in [0, 20, 100] {
        assert_eq!(reader.read(ms(at)), Strengths::default());
    }
}
