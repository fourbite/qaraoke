use qaraoke_song::{Channel, Message};

use super::*;
use crate::{instruments::Instruments, player::Speed, sounds::midi};

const RATE: u32 = 48_000;

/// Counts frames and remembers when notes start. The left side is 1.0 and the right side 0.5.
#[derive(Default)]
struct Notes {
    frame: u64,
    starts: Vec<u64>,
}

impl Synth for Notes {
    fn send(&mut self, _: Channel, message: Message) {
        if let Message::NoteOn { .. } = message {
            self.starts.push(self.frame);
        }
    }

    fn reset(&mut self) {}

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.frame += left.len() as u64;
        left.fill(1.0);
        right.fill(0.5);
    }
}

fn load(events: &[(u32, &[u8])]) -> Command {
    Command::Load(Arc::new(Music::from_midi(&midi(events)).unwrap()))
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn seconds(frames: u64) -> f64 {
    frames as f64 / f64::from(RATE)
}

/// An audio device with a delay, and a clock that only moves when it plays.
struct Device {
    ends: Ends<Notes>,
    delay: Duration,
    now: Duration,
}

impl Device {
    fn new(delay: Duration) -> (Self, Controls) {
        let (ends, controls) = connect_synth(Notes::default(), RATE);
        let device = Self {
            ends,
            delay,
            now: ms(5),
        };
        (device, controls)
    }

    fn play(&mut self, frames: usize) {
        let heard_at = self.now + self.delay;
        self.ends
            .render(&mut vec![0.0; frames * 2], 2, self.now, heard_at);
        self.now += Duration::from_secs_f64(seconds(frames as u64));
    }
}

#[test]
fn lyrics_stay_with_the_music_for_five_minutes() {
    // A note on every beat of 500 ticks. The tempo changes every 7 beats.
    let tempos: Vec<_> = (0..100)
        .map(|i| {
            let micros = 350_000 + i * 7919 % 500_000;
            let [_, a, b, c] = u32::to_be_bytes(micros);
            (micros, [0xFF, 0x51, 3, a, b, c])
        })
        .collect();
    let mut events: Vec<(u32, &[u8])> = Vec::new();
    let mut beats = Vec::new();
    let mut time = 0.0;
    for (i, (micros, bytes)) in (0..).zip(&tempos) {
        events.push((i * 3500, bytes));
        for beat in 0..7 {
            events.push((i * 3500 + beat * 500, &[0x90, 60, 100]));
            beats.push(time);
            time += f64::from(*micros) / 1e6;
        }
    }

    let (mut device, mut controls) = Device::new(ms(120));
    controls.send(load(&events)).unwrap();
    controls.send(Command::Speed(Speed::new(80))).unwrap();
    controls.send(Command::Play).unwrap();
    let start = device.now + device.delay;

    let mut worst: f64 = 0.0;
    let five_minutes = u64::from(RATE) * 300;
    for size in [512, 480, 37, 1024, 441].into_iter().cycle() {
        if device.ends.player_frames() >= five_minutes {
            break;
        }
        device.play(size);
        assert!(device.now < ms(301_000), "nothing is played");
        let heard = device.now.saturating_sub(start).as_secs_f64() * 0.8;
        let shown = controls.position(device.now).as_secs_f64();
        worst = worst.max((heard - shown).abs());
    }
    // The target is 50 ms. In a test there is nothing that could take even one.
    assert!(worst < 0.001, "the clock is off by {worst} s");

    // The clock could be right and the notes wrong, so they are checked against the same beats.
    let starts = device.ends.player_starts();
    assert!(starts.len() > 350, "only {} notes", starts.len());
    for (start, beat) in starts.iter().zip(&beats) {
        let late = seconds(*start) - beat / 0.8;
        assert!((-0.0001..0.0001).contains(&late), "{late} s at {beat} s");
    }
}

impl Ends<Notes> {
    fn player_frames(&self) -> u64 {
        self.player.synth().frame
    }

    fn player_starts(&self) -> &[u64] {
        &self.player.synth().starts
    }
}

#[test]
fn the_clock_follows_what_is_heard_through_every_change() {
    let (mut device, mut controls) = Device::new(ms(200));
    controls
        .send(load(&[(0, &[0x90, 60, 1]), (60_000, &[0x80, 60, 0])]))
        .unwrap();

    // What each buffer of 10 ms plays, worked out here: the place at its start and the speed.
    let mut place = 0.0;
    let mut heard = Vec::new();
    let mut speed = 0.0;
    for step in 0..400 {
        let command = match step {
            0 => Some((Command::Play, 1.0)),
            50 => Some((Command::Speed(Speed::new(50)), 0.5)),
            100 => Some((Command::Speed(Speed::new(150)), 1.5)),
            150 => Some((Command::Pause, 0.0)),
            160 => Some((Command::Play, 1.5)),
            250 => Some((Command::Seek(ms(30_000)), 1.5)),
            _ => None,
        };
        if let Some((command, new_speed)) = command {
            controls.send(command).unwrap();
            speed = new_speed;
        }
        if step == 250 {
            place = 30.0;
        }
        heard.push(place);
        place += speed * 0.01;
        device.play(480);

        // 20 buffers are on their way to the speaker.
        let Some(at) = (step + 1usize).checked_sub(20) else {
            continue;
        };
        let expected = match heard.get(at) {
            // The new place shows at once and waits for its sound.
            Some(_) if (250..270).contains(&step) => 30.0,
            Some(place) => *place,
            None => continue,
        };
        let shown = controls.position(device.now).as_secs_f64();
        let error = (shown - expected).abs();
        assert!(error < 0.001, "step {step}: {shown} and not {expected}");
    }
}

#[test]
fn the_clock_moves_with_buffers_of_a_single_frame() {
    let (mut device, mut controls) = Device::new(ms(100));
    let song = [(0, &[0x90, 60, 1][..]), (60_000, &[0x80, 60, 0])];
    controls.send(load(&song)).unwrap();
    controls.send(Command::Play).unwrap();
    (0..4800).for_each(|_| device.play(1));
    device.now += ms(50);
    assert_eq!(controls.position(device.now).as_millis(), 50);
}

/// The speaker of a Mac: 2,048 frames in a buffer, which is asked for 44 ms before it is heard.
#[test]
fn the_lyrics_move_smoothly_between_two_large_buffers() {
    for speed in [50, 100, 150] {
        let (mut device, mut controls) = Device::new(ms(44));
        let song = [(0, &[0x90, 60, 1][..]), (60_000, &[0x80, 60, 0])];
        controls.send(load(&song)).unwrap();
        controls.send(Command::Speed(Speed::new(speed))).unwrap();
        controls.send(Command::Play).unwrap();
        let start = device.now + device.delay;
        // A screen asks many times while one buffer lasts.
        let mut now = device.now;
        for _ in 0..200 {
            device.play(2048);
            while now < device.now {
                let heard = now.saturating_sub(start).as_secs_f64() * f64::from(speed) / 100.0;
                let shown = controls.position(now).as_secs_f64();
                assert!((heard - shown).abs() < 0.0001, "{shown} at {heard}");
                now += ms(1);
            }
        }
    }
}

#[test]
fn a_jump_shows_at_once_in_both_directions() {
    let (mut device, mut controls) = Device::new(ms(200));
    let song = [(0, &[0x90, 60, 1][..]), (60_000, &[0x80, 60, 0])];
    controls.send(load(&song)).unwrap();
    controls
        .send(Command::Seek(Duration::from_secs(20)))
        .unwrap();
    device.play(480);
    // Paused, so there is no sound that brings it along.
    assert_eq!(controls.position(device.now), ms(20_000));

    controls.send(Command::Play).unwrap();
    (0..50).for_each(|_| device.play(480));
    assert_eq!(controls.position(device.now), ms(20_300));

    for (to, state) in [(5000, Command::Play), (3000, Command::Pause)] {
        controls.send(state).unwrap();
        controls.send(Command::Seek(ms(to))).unwrap();
        device.play(480);
        assert_eq!(controls.position(device.now), ms(to));
    }
    controls.send(Command::Stop).unwrap();
    device.play(480);
    assert_eq!(controls.position(device.now), ms(0));
}

/// A paused stage draws once after a jump, and a key can come twice between two buffers.
#[test]
fn a_jump_that_was_just_sent_shows_where_it_goes() {
    let (mut device, mut controls) = Device::new(ms(200));
    let song = [(0, &[0x90, 60, 1][..]), (60_000, &[0x80, 60, 0])];
    controls.send(load(&song)).unwrap();
    device.play(480);
    assert!(!controls.is_moving(device.now));
    for (to, place) in [(5000, 5000), (10_000, 10_000), (90_000, 60_000)] {
        controls.send(Command::Seek(ms(to))).unwrap();
        assert_eq!(controls.position(device.now), ms(place));
        assert!(controls.is_moving(device.now));
    }
    device.play(480);
    assert_eq!(controls.position(device.now), ms(60_000));
    assert!(!controls.is_moving(device.now));

    // Only a new song has a state of its own before it is taken.
    controls.send(Command::Seek(ms(1000))).unwrap();
    controls.send(Command::Play).unwrap();
    device.play(480);
    controls.send(Command::Stop).unwrap();
    assert_eq!(controls.position(device.now), ms(0));
    assert_eq!(controls.state(), State::Playing);
}

#[test]
fn the_state_reaches_the_interface() {
    let (mut device, mut controls) = Device::new(ms(0));
    assert_eq!(controls.state(), State::Paused);
    controls
        .send(load(&[(0, &[0x90, 60, 1]), (10, &[0x80, 60, 0])]))
        .unwrap();
    controls.send(Command::Play).unwrap();
    device.play(100);
    assert_eq!(controls.state(), State::Playing);
    device.play(1000);
    assert_eq!(controls.state(), State::Ended);
    // The song ended inside that buffer: later audio does not move the lyrics.
    assert_eq!(controls.position(device.now + ms(1000)), ms(10));
}

/// The lyrics of the new song would show at the place of the old one, or the new one would seem to
/// have ended.
#[test]
fn a_new_song_never_has_the_place_of_the_one_before() {
    let (mut device, mut controls) = Device::new(ms(0));
    let song = || load(&[(0, &[0x90, 60, 1]), (10, &[0x80, 60, 0])]);
    controls.send(song()).unwrap();
    controls.send(Command::Play).unwrap();
    device.play(1000);
    assert_eq!(controls.state(), State::Ended);
    assert_eq!(controls.position(device.now), ms(10));

    controls.send(song()).unwrap();
    controls.send(Command::Play).unwrap();
    assert_eq!(controls.state(), State::Paused);
    assert_eq!(controls.position(device.now), ms(0));
    device.play(48);
    assert_eq!(controls.state(), State::Playing);
    assert_eq!(controls.position(device.now), ms(1));
}

#[test]
fn after_a_pause_the_place_moves_until_the_last_sound_is_heard() {
    let (mut device, mut controls) = Device::new(ms(200));
    assert!(!controls.is_moving(device.now));
    controls
        .send(load(&[(0, &[0x90, 60, 1]), (5000, &[0x80, 60, 0])]))
        .unwrap();
    assert!(controls.is_moving(device.now));
    device.play(480);
    assert!(!controls.is_moving(device.now));
    controls.send(Command::Play).unwrap();
    device.play(4800);
    let end = device.now + ms(200);
    // While it plays, more is always on its way.
    assert!(controls.is_moving(end));
    controls.send(Command::Pause).unwrap();
    device.play(480);
    assert_eq!(controls.state(), State::Paused);
    assert!(controls.is_moving(end - ms(1)));
    assert!(controls.position(end - ms(1)) < ms(100));
    assert!(!controls.is_moving(end));
    assert_eq!(controls.position(end), ms(100));
}

#[test]
fn a_song_that_could_not_be_sent_is_not_waited_for() {
    let (mut device, mut controls) = Device::new(ms(0));
    let song = || load(&[(0, &[0x90, 60, 1]), (10, &[0x80, 60, 0])]);
    controls.send(song()).unwrap();
    for _ in 1..COMMANDS {
        controls.send(Command::Play).unwrap();
    }
    assert_eq!(controls.send(song()), Err(Busy));
    device.play(48);
    assert_eq!(controls.state(), State::Playing);
}

/// The end of a song is seldom a whole frame.
#[test]
fn the_place_after_the_end_is_the_length_of_the_song() {
    // 500,001 microseconds a beat: the last note ends at 100.0002 ms, just after a frame.
    let song: [(u32, &[u8]); 3] = [
        (0, &[0xFF, 0x51, 3, 0x07, 0xA1, 0x21]),
        (0, &[0x90, 60, 1]),
        (100, &[0x80, 60, 0]),
    ];
    let length = Music::from_midi(&midi(&song)).unwrap().duration();
    assert_eq!(length, Duration::from_nanos(100_000_200));
    for speed in [50, 80, 100, 150] {
        // With and without a buffer that stops right before or after the end.
        for frames in [1, 480, 4800, 4801, 20_000] {
            let (mut device, mut controls) = Device::new(ms(0));
            controls.send(load(&song)).unwrap();
            controls.send(Command::Speed(Speed::new(speed))).unwrap();
            controls.send(Command::Play).unwrap();
            while controls.state() != State::Ended {
                device.play(frames);
                assert!(controls.position(device.now) <= length);
                assert!(device.now < ms(1000), "it does not end");
            }
            let place = controls.position(device.now);
            assert_eq!(place, length, "{speed}% in buffers of {frames}");
        }
    }
}

#[test]
fn old_songs_come_back_and_commands_can_run_out() {
    let (mut device, mut controls) = Device::new(ms(0));
    let song = || load(&[(0, &[0x90, 60, 1])]);
    for _ in 0..COMMANDS {
        controls.send(song()).unwrap();
    }
    assert_eq!(controls.send(Command::Play), Err(Busy));
    assert!(Busy.to_string().contains("stopped taking commands"));
    device.play(1);
    // The first one replaced nothing, and the last one is still loaded.
    assert_eq!(controls.old.slots(), COMMANDS - 1);
    controls.send(song()).unwrap();
    assert_eq!(controls.old.slots(), 0);
    device.play(1);
    assert_eq!(controls.old.slots(), 1);
}

#[test]
fn sound_goes_to_the_first_two_speakers() {
    let render = |channels: u16, samples: usize| {
        let (mut ends, _controls) = connect_synth(Notes::default(), RATE);
        let mut buffer = vec![9.0; samples];
        ends.render(&mut buffer, channels, Duration::ZERO, Duration::ZERO);
        buffer
    };
    assert_eq!(render(1, 2), [0.75, 0.75]);
    assert_eq!(render(0, 2), [0.75, 0.75]);
    assert_eq!(render(2, 4), [1.0, 0.5, 1.0, 0.5]);
    assert_eq!(render(4, 4), [1.0, 0.5, 0.0, 0.0]);

    // Longer than the buffers inside.
    let long = render(2, CHUNK * 5);
    assert!(long.chunks(2).all(|frame| frame == [1.0, 0.5]));
}

#[test]
fn a_buffer_that_comes_too_late_is_counted_and_the_others_are_not() {
    let (mut ends, controls) = connect_synth(Notes::default(), RATE);
    // Buffers of 10 ms and of 5 ms, for two speakers and for one.
    let mut at = ms(100);
    for (frames, channels) in [(480, 2), (240, 2), (480, 1), (240, 1)] {
        ends.render(&mut vec![0.0; frames * channels], channels as u16, at, at);
        at += ms(frames as u64 / 48);
    }
    assert_eq!(controls.dropouts().count().late, 0);
    let late = at + ms(10);
    ends.render(&mut [0.0; 480 * 2], 2, late, late);
    assert_eq!(controls.dropouts().count().late, 1);
}

/// A note is sung to the sound that was heard at that moment, whatever happened since then.
#[test]
fn a_moment_that_has_passed_has_its_place() {
    let (mut device, mut controls) = Device::new(ms(100));
    let note: (u32, &[u8]) = (0, &[0x90, 60, 100]);
    controls
        .send(load(&[note, (60_000, &[0x80, 60, 0])]))
        .unwrap();
    // The song waits for its first buffer.
    assert_eq!(controls.place_at(ms(5)), None);
    device.play(480);
    assert_eq!(controls.place_at(ms(5)), None);

    // It starts to be heard at 115.
    controls.send(Command::Play).unwrap();
    for _ in 0..10 {
        device.play(480);
    }
    assert_eq!(controls.place_at(ms(114)), None);
    assert_eq!(controls.place_at(ms(115)), Some(ms(0)));
    assert_eq!(controls.place_at(ms(165)), Some(ms(50)));
    assert_eq!(controls.place_at(ms(215)), Some(ms(100)));
    assert_eq!(controls.place_at(ms(216)), None);

    // Half as fast from 215 on.
    controls.send(Command::Speed(Speed::new(50))).unwrap();
    for _ in 0..10 {
        device.play(480);
    }
    assert_eq!(controls.place_at(ms(165)), Some(ms(50)));
    assert_eq!(controls.place_at(ms(255)), Some(ms(120)));

    // Asking about the past does not hold up the lyrics or move them on.
    assert_eq!(controls.position(ms(115)), ms(0));
    assert_eq!(controls.place_at(ms(315)), Some(ms(150)));
    assert_eq!(controls.position(ms(165)), ms(50));

    // The pause is from 315 to 415. Nothing before the last two stretches is known.
    controls.send(Command::Pause).unwrap();
    for _ in 0..10 {
        device.play(480);
    }
    assert_eq!(controls.place_at(ms(315)), Some(ms(150)));
    assert_eq!(controls.place_at(ms(365)), None);
    controls.send(Command::Play).unwrap();
    for _ in 0..10 {
        device.play(480);
    }
    assert_eq!(
        controls.place_at(ms(314)),
        Some(Duration::from_micros(149_500))
    );
    assert_eq!(controls.place_at(ms(365)), None);
    assert_eq!(controls.place_at(ms(435)), Some(ms(160)));
    assert_eq!(controls.place_at(ms(200)), None);
}

#[test]
fn a_moment_before_a_jump_has_no_place_in_the_new_part() {
    let (mut device, mut controls) = Device::new(ms(0));
    let note: (u32, &[u8]) = (0, &[0x90, 60, 100]);
    controls
        .send(load(&[note, (60_000, &[0x80, 60, 0])]))
        .unwrap();
    controls.send(Command::Play).unwrap();
    // Heard from 5 on.
    for _ in 0..10 {
        device.play(480);
    }
    controls.send(Command::Seek(ms(30_000))).unwrap();
    assert_eq!(controls.place_at(ms(55)), None);
    for _ in 0..5 {
        device.play(480);
    }
    assert_eq!(controls.place_at(ms(104)), None);
    assert_eq!(controls.place_at(ms(105)), Some(ms(30_000)));
    assert_eq!(controls.place_at(ms(125)), Some(ms(30_020)));

    // A change of speed soon after the jump does not make the place before it part of the new one.
    controls.send(Command::Speed(Speed::new(150))).unwrap();
    device.play(480);
    assert_eq!(controls.place_at(ms(104)), None);
    assert_eq!(controls.place_at(ms(125)), Some(ms(30_020)));
    assert_eq!(controls.place_at(ms(165)), Some(ms(30_065)));

    // While the song is paused, a jump makes no sound.
    controls.send(Command::Pause).unwrap();
    device.play(480);
    controls.send(Command::Seek(ms(10_000))).unwrap();
    device.play(480);
    for time in [0, 125, 165, 175, 185] {
        assert_eq!(controls.place_at(ms(time)), None);
    }
}

/// A hit of the drums at 1 second, a silent note of the piano around it, and the same hit much later.
const HITS: [(u32, &[u8]); 6] = [
    (0, &[0x90, 60, 1]),
    (1000, &[0x99, 38, 127]),
    (1100, &[0x89, 38, 0]),
    (30_000, &[0x99, 38, 127]),
    (30_100, &[0x89, 38, 0]),
    (60_000, &[0x80, 60, 0]),
];

fn drums(controls: &mut Controls, place: Duration) -> f32 {
    controls.strengths(place).of(Instruments::Drums)
}

/// The strength comes with the sound, whatever the delay of the speaker and the speed of the song, and as much
/// later as the lyrics are.
#[test]
fn a_hit_is_strong_when_it_is_heard() {
    for (delay, percent) in [(0, 100), (300, 150), (900, 50)] {
        let (mut device, mut controls) = Device::new(ms(delay));
        controls.send(load(&HITS)).unwrap();
        controls.send(Command::Speed(Speed::new(percent))).unwrap();
        controls.send(Command::Play).unwrap();
        let mut hits = [None; 2];
        for _ in 0..600 {
            device.play(480);
            let place = controls.position(device.now);
            let shown = [place, place.saturating_sub(ms(1000))];
            for (hit, shown) in hits.iter_mut().zip(shown) {
                if hit.is_none() && drums(&mut controls, shown) > 0.5 {
                    *hit = Some(place);
                }
            }
        }
        for (hit, expected) in hits.into_iter().zip([ms(1000), ms(2000)]) {
            let hit = hit.expect("the hit is seen");
            // One step of the ring, and what one buffer moves the song.
            assert!(hit.abs_diff(expected) <= ms(35), "{hit:?} at {delay} ms");
        }
    }
}

/// A speaker that says it is slower than it is needs lyrics that are earlier than the clock.
#[test]
fn a_place_that_was_not_made_yet_is_as_the_last_one() {
    let (mut device, mut controls) = Device::new(ms(200));
    controls.send(load(&HITS)).unwrap();
    controls.send(Command::Play).unwrap();
    (0..101).for_each(|_| device.play(480));
    let place = controls.position(device.now);
    assert_eq!(drums(&mut controls, place), 0.0);
    assert!(drums(&mut controls, ms(1000)) > 0.5);
    assert!(drums(&mut controls, place + ms(1000)) > 0.5);
}

#[test]
fn a_jump_a_new_song_and_silence_leave_no_strength() {
    let (mut device, mut controls) = Device::new(ms(0));
    controls.send(load(&HITS)).unwrap();
    controls.send(Command::Play).unwrap();
    (0..105).for_each(|_| device.play(480));
    assert!(drums(&mut controls, ms(1000)) > 0.5);

    // Nothing is known about the new place before the callback has taken it.
    controls.send(Command::Seek(ms(1000))).unwrap();
    assert_eq!(drums(&mut controls, ms(1000)), 0.0);
    device.play(480);
    assert!(drums(&mut controls, ms(1000)) > 0.5);
    controls.send(Command::Seek(ms(500))).unwrap();
    device.play(480);
    assert_eq!(drums(&mut controls, ms(1000)), 0.0);

    let drum_channel = Channel::DRUMS;
    controls.send(Command::Mute(drum_channel, true)).unwrap();
    (0..60).for_each(|_| device.play(480));
    assert_eq!(drums(&mut controls, ms(1000)), 0.0);

    controls.send(Command::Mute(drum_channel, false)).unwrap();
    controls.send(Command::Seek(ms(30_000))).unwrap();
    device.play(480);
    assert!(drums(&mut controls, ms(30_000)) > 0.5);
    controls.send(load(&HITS)).unwrap();
    controls.send(Command::Play).unwrap();
    device.play(480);
    assert_eq!(drums(&mut controls, ms(0)), 0.0);
}

/// The notes are let go and fade then, but the lyrics stay at a moment at which they were strong.
#[test]
fn a_pause_keeps_the_strength_of_its_place() {
    let (mut device, mut controls) = Device::new(ms(0));
    controls.send(load(&HITS)).unwrap();
    controls.send(Command::Play).unwrap();
    (0..102).for_each(|_| device.play(480));
    controls.send(Command::Pause).unwrap();
    (0..200).for_each(|_| device.play(480));
    let place = controls.position(device.now);
    assert_eq!(place, ms(1020));
    assert!(drums(&mut controls, place) > 0.5);
}

#[test]
fn the_guide_melody_is_a_group_of_its_own_until_the_next_song() {
    let (mut device, mut controls) = Device::new(ms(0));
    let song = [(0, &[0x90, 60, 127][..]), (60_000, &[0x80, 60, 0])];
    let melody = Channel::from_number(1);
    for (channel, group) in [(melody, Instruments::Melody), (None, Instruments::Keys)] {
        controls.send(load(&song)).unwrap();
        controls.send(Command::Melody(channel)).unwrap();
        controls.send(Command::Play).unwrap();
        device.play(480);
        let strong = Instruments::ALL.map(|group| controls.strengths(ms(0)).of(group) > 0.5);
        assert_eq!(strong, Instruments::ALL.map(|it| it == group));
    }
    controls.send(Command::Melody(melody)).unwrap();
    controls.send(load(&song)).unwrap();
    controls.send(Command::Play).unwrap();
    device.play(480);
    assert!(controls.strengths(ms(0)).of(Instruments::Keys) > 0.5);
}

#[test]
fn what_is_played_can_be_heard_in_one_channel_with_its_time() {
    let (mut device, mut controls) = Device::new(ms(100));
    let mut played = controls.take_played().unwrap();
    assert!(controls.take_played().is_none());
    assert_eq!(played.sample_rate(), RATE);
    controls.set_volume(Volume::new(50));
    device.play(CHUNK + 44);
    device.play(CHUNK);
    let mut pieces = Vec::new();
    played.take(|samples, at| pieces.push((samples.len(), samples[0], at)));
    let first = ms(105);
    let after =
        |frames: usize| first + Duration::from_nanos(frames as u64 * 1_000_000_000 / 48_000);
    let sound = 0.75 * 0.25;
    let expected = [
        (CHUNK, sound, first),
        (44, sound, after(CHUNK)),
        (CHUNK, sound, after(CHUNK + 44)),
    ];
    assert_eq!(pieces, expected);
}

#[test]
fn a_second_of_large_buffers_waits_until_somebody_takes_it() {
    let (mut device, mut controls) = Device::new(ms(44));
    let mut played = controls.take_played().unwrap();
    let start = device.now + device.delay;
    // The app takes it every 50 ms, and later when the computer is busy.
    let buffers = RATE as usize / 2048;
    (0..buffers).for_each(|_| device.play(2048));
    let mut frames = 0;
    played.take(|samples, at| {
        let expected = start + Duration::from_secs_f64(seconds(frames));
        assert!(at.abs_diff(expected) < Duration::from_micros(1), "{at:?}");
        frames += samples.len() as u64;
    });
    assert_eq!(frames, buffers as u64 * 2048);
}
