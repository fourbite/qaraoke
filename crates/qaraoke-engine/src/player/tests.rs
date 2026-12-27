use super::*;
use crate::sounds::midi;

/// With this rate, one frame at the song's own speed is one millisecond and one tick.
const RATE: u32 = 1000;

/// Writes down what the synthesizer is told, with the frame it is told at.
#[derive(Default)]
struct Recorder {
    frame: usize,
    log: Vec<(usize, Channel, Message)>,
    resets: usize,
}

impl Synth for Recorder {
    fn send(&mut self, channel: Channel, message: Message) {
        self.log.push((self.frame, channel, message));
    }

    fn reset(&mut self) {
        self.resets += 1;
        self.log.clear();
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        assert!(!left.is_empty() && left.len() == right.len());
        self.frame += left.len();
    }
}

impl Recorder {
    /// The notes that start, with their frame.
    fn starts(&self) -> Vec<(usize, u8)> {
        let start = |entry: &(usize, Channel, Message)| match entry.2 {
            Message::NoteOn { note, .. } => Some((entry.0, note)),
            _ => None,
        };
        self.log.iter().filter_map(start).collect()
    }

    /// The notes that end, with their frame.
    fn ends(&self) -> Vec<(usize, u8)> {
        let end = |entry: &(usize, Channel, Message)| match entry.2 {
            Message::NoteOff { note } => Some((entry.0, note)),
            _ => None,
        };
        self.log.iter().filter_map(end).collect()
    }

    /// The notes that sound on a channel, as the synthesizer sees it: one end is enough for a note
    /// that was started twice.
    fn sounding(&self) -> Vec<(u8, u8)> {
        let mut sounding = Vec::new();
        for (_, channel, message) in &self.log {
            match *message {
                Message::NoteOn { note, .. } => sounding.push((channel.number(), note)),
                Message::NoteOff { note } => sounding.retain(|n| *n != (channel.number(), note)),
                _ => {}
            }
        }
        sounding
    }

    /// The last value of a controller on channel 1.
    fn controller(&self, wanted: u8) -> Option<u8> {
        self.log.iter().rev().find_map(|(_, channel, m)| match *m {
            Message::Controller { controller, value }
                if controller == wanted && channel.number() == 1 =>
            {
                Some(value)
            }
            _ => None,
        })
    }
}

fn player(events: &[(u32, &[u8])]) -> Player<Recorder> {
    let mut player = Player::new(Recorder::default(), RATE);
    let music = Music::from_midi(&midi(events)).unwrap();
    assert!(player.apply(Command::Load(Arc::new(music))).is_none());
    player
}

fn playing(events: &[(u32, &[u8])]) -> Player<Recorder> {
    let mut player = player(events);
    player.apply(Command::Play);
    player
}

fn render(player: &mut Player<Recorder>, frames: usize) -> usize {
    player.render(&mut vec![0.0; frames], &mut vec![0.0; frames])
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// One note of 100 ms on channel 1, then one of 100 ms on the drums, then silence to 1 second.
const SONG: [(u32, &[u8]); 6] = [
    (100, &[0x90, 60, 100]),
    (200, &[0x80, 60, 0]),
    (300, &[0x99, 38, 100]),
    (400, &[0x89, 38, 0]),
    (900, &[0x90, 62, 100]),
    (1000, &[0x80, 62, 0]),
];

#[test]
fn notes_start_and_end_at_their_frame() {
    let mut player = playing(&SONG);
    // Whatever the size of the buffers.
    for frames in [1, 99, 1, 150, 349, 500] {
        render(&mut player, frames);
    }
    assert_eq!(player.synth.starts(), [(100, 60), (300, 38), (900, 62)]);
    assert_eq!(player.synth.ends(), [(200, 60), (400, 38), (1000, 62)]);
}

#[test]
fn speed_moves_the_notes_and_not_the_key() {
    for (percent, frames) in [(50, [200, 600, 1800]), (150, [67, 200, 600])] {
        let mut player = playing(&SONG);
        player.apply(Command::Speed(Speed::new(percent)));
        render(&mut player, 2000);
        let expected = [(frames[0], 60), (frames[1], 38), (frames[2], 62)];
        assert_eq!(player.synth.starts(), expected);
    }
}

#[test]
fn speed_changes_while_playing() {
    let mut player = playing(&SONG);
    render(&mut player, 500);
    player.apply(Command::Speed(Speed::new(50)));
    assert_eq!(player.speed(), Speed::new(50));
    render(&mut player, 100);
    assert_eq!(player.position(), ms(550));
    render(&mut player, 1000);
    assert_eq!(player.synth.starts().last(), Some(&(1300, 62)));
}

#[test]
fn key_moves_every_note_except_the_drums() {
    for (key, first, last) in [(-12, 48, 50), (3, 63, 65), (12, 72, 74)] {
        let mut player = playing(&SONG);
        player.apply(Command::Key(Key::new(key)));
        render(&mut player, 1100);
        assert_eq!(
            player.synth.starts(),
            [(100, first), (300, 38), (900, last)]
        );
        assert!(player.synth.sounding().is_empty());
    }
}

#[test]
fn a_note_out_of_range_moves_by_an_octave() {
    let channel = Channel::from_number(1).unwrap();
    let moved = |key, note| Key::new(key).apply(channel, note);
    assert_eq!([moved(-1, 0), moved(-12, 11), moved(-12, 12)], [11, 11, 0]);
    assert_eq!(
        [moved(1, 127), moved(12, 116), moved(12, 115)],
        [116, 116, 127]
    );
    assert_eq!(Key::new(-12).apply(Channel::DRUMS, 5), 5);
}

#[test]
fn key_and_speed_stay_in_their_range() {
    let keys = [-128, -13, -12, 12, 13, 127].map(|key| Key::new(key).semitones());
    assert_eq!(keys, [-12, -12, -12, 12, 12, 12]);
    let speeds = [0, 49, 50, 150, 151, 255].map(|speed| Speed::new(speed).percent());
    assert_eq!(speeds, [50, 50, 50, 150, 150, 150]);
}

#[test]
fn a_note_ends_in_the_key_it_started_in() {
    let mut player = playing(&SONG);
    render(&mut player, 150);
    player.apply(Command::Key(Key::new(5)));
    render(&mut player, 100);
    assert_eq!(player.synth.ends(), [(200, 60)]);
}

#[test]
fn a_note_struck_again_in_another_key_leaves_nothing_behind() {
    let mut player = playing(&[
        (0, &[0x90, 60, 100]),
        (100, &[0x90, 60, 100]),
        (200, &[0x80, 60, 0]),
        (300, &[0x80, 60, 0]),
    ]);
    render(&mut player, 50);
    player.apply(Command::Key(Key::new(2)));
    render(&mut player, 100);
    assert_eq!(player.synth.sounding(), [(1, 62)]);
    render(&mut player, 100);
    assert!(player.synth.sounding().is_empty());
}

#[test]
fn a_note_goes_on_while_another_with_the_same_sound_ends() {
    let mut player = playing(&[
        (0, &[0x90, 62, 100]),
        (100, &[0x90, 60, 100]),
        (200, &[0x80, 62, 0]),
        (300, &[0x80, 60, 0]),
        (400, &[0x80, 60, 0]),
    ]);
    render(&mut player, 50);
    // Now 60 sounds as 62 as well.
    player.apply(Command::Key(Key::new(2)));
    render(&mut player, 300);
    assert_eq!(player.synth.ends(), [(300, 62)]);
}

#[test]
fn nothing_sticks_whatever_changes_and_whenever() {
    let changes = [
        || Command::Key(Key::new(7)),
        || Command::Pause,
        || Command::Stop,
        || Command::Seek(ms(150)),
        || Command::Seek(ms(950)),
        || Command::Mute(Channel::from_number(1).unwrap(), true),
        || Command::Speed(Speed::new(150)),
    ];
    for change in changes {
        for at in [50, 100, 150, 200, 350, 950] {
            let mut player = playing(&SONG);
            render(&mut player, at);
            player.apply(change());
            render(&mut player, 2000);
            assert!(player.synth.sounding().is_empty(), "{:?} at {at}", change());
        }
    }
}

/// Programs, controllers and bends on two channels, with a note in between.
const SETUP: [(u32, &[u8]); 11] = [
    (0, &[0xC0, 5]),
    (0, &[0xB0, 7, 80]),
    (10, &[0xC1, 40]),
    (100, &[0x90, 60, 100]),
    (150, &[0xE0, 1, 70]),
    (200, &[0x80, 60, 0]),
    (250, &[0xC0, 6]),
    (300, &[0xB0, 7, 90]),
    (350, &[0xB0, 64, 127]),
    (400, &[0x90, 64, 100]),
    (500, &[0x80, 64, 0]),
];

#[test]
fn a_seek_gives_every_channel_what_it_would_have_there() {
    for to in [0, 5, 200, 260, 350, 351, 400] {
        let mut there = playing(&SETUP);
        render(&mut there, to as usize);

        // From the end, so that it goes back.
        let mut jumped = playing(&SETUP);
        render(&mut jumped, 450);
        jumped.apply(Command::Seek(ms(to)));

        let settings = |player: &Player<Recorder>| -> Vec<_> {
            let is_setting = |entry: &&(usize, Channel, Message)| !entry.2.is_note();
            let log = player.synth.log.iter().filter(is_setting);
            log.map(|(_, channel, message)| (*channel, *message))
                .collect()
        };
        // Starting to play sends the pedal of each channel, which a seek does not need.
        assert_eq!(settings(&jumped), settings(&there)[16..], "to {to}");
        assert!(jumped.synth.starts().is_empty());
        assert_eq!(jumped.position(), ms(to));
        assert_eq!(jumped.state(), State::Playing);
    }
}

#[test]
fn a_seek_plays_on_from_its_place() {
    let mut player = playing(&SONG);
    render(&mut player, 950);
    let jumps = player.jumps();
    player.apply(Command::Seek(ms(300)));
    assert_eq!(player.jumps(), jumps + 1);
    render(&mut player, 200);
    // A note right at the new place is played.
    assert_eq!(player.synth.starts(), [(950, 38)]);
}

#[test]
fn a_seek_past_the_end_goes_to_the_end() {
    let mut player = playing(&SONG);
    player.apply(Command::Seek(Duration::MAX));
    assert_eq!(player.position(), ms(1000));
    render(&mut player, 10);
    assert_eq!(player.state(), State::Ended);
}

#[test]
fn pause_keeps_the_place_and_lets_go_of_the_notes() {
    let mut player = playing(&SONG);
    render(&mut player, 150);
    player.apply(Command::Pause);
    assert_eq!(player.state(), State::Paused);
    assert_eq!(player.synth.ends(), [(150, 60)]);
    assert_eq!(render(&mut player, 500), 0);
    assert_eq!(player.position(), ms(150));

    player.apply(Command::Play);
    assert_eq!(render(&mut player, 200), 200);
    assert_eq!(player.position(), ms(350));
    assert_eq!(player.synth.starts().last(), Some(&(800, 38)));
}

#[test]
fn stop_is_silent_at_once_and_goes_to_the_start() {
    let mut player = playing(&SONG);
    render(&mut player, 150);
    let resets = player.synth.resets;
    player.apply(Command::Stop);
    assert_eq!(player.synth.resets, resets + 1);
    assert_eq!(player.state(), State::Paused);
    assert_eq!(player.position(), Duration::ZERO);
}

#[test]
fn the_end_comes_with_the_last_note() {
    let mut player = playing(&SONG);
    assert_eq!(render(&mut player, 990), 990);
    assert_eq!(player.state(), State::Playing);
    // Only 10 of these frames belong to the song.
    assert_eq!(render(&mut player, 100), 10);
    assert_eq!(player.state(), State::Ended);
    assert_eq!(player.position(), ms(1000));

    player.apply(Command::Pause);
    assert_eq!(player.state(), State::Ended);
    player.apply(Command::Seek(ms(500)));
    assert_eq!(player.state(), State::Paused);
    assert_eq!(player.position(), ms(500));

    player.apply(Command::Play);
    render(&mut player, 1000);
    assert_eq!(player.state(), State::Ended);
    player.apply(Command::Play);
    assert_eq!(player.state(), State::Playing);
    assert_eq!(player.position(), Duration::ZERO);
}

#[test]
fn a_song_that_forgets_to_end_a_note_does_not_hold_it() {
    let mut player = playing(&[(0, &[0xB0, 64, 127]), (100, &[0x90, 60, 100])]);
    render(&mut player, 200);
    assert_eq!(player.state(), State::Ended);
    assert!(player.synth.sounding().is_empty());
    assert_eq!(player.synth.controller(HOLD), Some(0));
}

#[test]
fn a_muted_channel_is_silent_and_keeps_its_settings() {
    let melody = Channel::from_number(1).unwrap();
    let mut player = playing(&SETUP);
    render(&mut player, 150);
    player.apply(Command::Mute(melody, true));
    assert_eq!(player.synth.ends(), [(150, 60)]);
    render(&mut player, 300);
    // The second note was not played, but the volume and the program went through.
    assert_eq!(player.synth.starts(), [(100, 60)]);
    assert_eq!(player.synth.controller(7), Some(90));
    let program = (250, melody, Message::Program(6));
    assert!(player.synth.log.contains(&program));

    player.apply(Command::Seek(ms(380)));
    player.apply(Command::Mute(melody, false));
    render(&mut player, 50);
    assert_eq!(player.synth.starts(), [(470, 64)]);
}

#[test]
fn the_pedal_is_up_while_a_channel_is_silent() {
    let melody = Channel::from_number(1).unwrap();
    let silent_and_back = [
        (Command::Pause, Command::Play),
        (Command::Mute(melody, true), Command::Mute(melody, false)),
    ];
    for (silent, back) in silent_and_back {
        let mut player = playing(&SETUP);
        render(&mut player, 450);
        assert_eq!(player.synth.controller(HOLD), Some(127));
        player.apply(silent);
        assert_eq!(player.synth.controller(HOLD), Some(0));
        assert_eq!(player.synth.controller(SOUND_OFF), None);
        player.apply(back);
        assert_eq!(player.synth.controller(HOLD), Some(127));
        assert_eq!(player.synth.controller(SOUND_OFF), Some(0));

        // Before the song first uses the pedal, it is all the way up.
        player.apply(Command::Seek(ms(10)));
        player.apply(Command::Pause);
        player.apply(Command::Play);
        assert_eq!(player.synth.controller(HOLD), Some(0));
    }
}

#[test]
fn the_pedal_is_down_from_the_middle_of_its_way() {
    for (value, sound_off) in [(63, None), (64, Some(0))] {
        let pedal = [0xB0, 64, value];
        let mut player = playing(&[(0, &pedal), (100, &[0x90, 60, 100])]);
        render(&mut player, 50);
        player.apply(Command::Pause);
        player.apply(Command::Play);
        assert_eq!(player.synth.controller(SOUND_OFF), sound_off);
        assert_eq!(player.synth.controller(HOLD), Some(value));
    }
}

#[test]
fn the_song_can_reset_its_pedal() {
    let mut player = playing(&[
        (0, &[0xB0, 64, 127]),
        (10, &[0xB0, 121, 0]),
        (100, &[0x90, 60, 100]),
    ]);
    render(&mut player, 50);
    player.apply(Command::Pause);
    player.apply(Command::Play);
    assert_eq!(player.synth.controller(HOLD), Some(0));
    assert_eq!(player.synth.controller(SOUND_OFF), None);
    assert_eq!(player.synth.controller(RESET_CONTROLLERS), Some(0));
}

#[test]
fn asking_for_what_is_already_so_changes_nothing() {
    let melody = Channel::from_number(1).unwrap();
    let mut player = playing(&SETUP);
    render(&mut player, 450);
    let sent = player.synth.log.len();
    player.apply(Command::Play);
    player.apply(Command::Mute(melody, false));
    assert_eq!(player.synth.log.len(), sent);
}

#[test]
fn a_new_song_starts_paused_with_nothing_changed() {
    let mut player = playing(&SONG);
    player.apply(Command::Key(Key::new(4)));
    player.apply(Command::Speed(Speed::new(50)));
    player.apply(Command::Mute(Channel::from_number(1).unwrap(), true));
    render(&mut player, 500);

    let music = Music::from_midi(&midi(&SETUP)).unwrap();
    let old = player.apply(Command::Load(Arc::new(music))).unwrap();
    assert_eq!(old.duration(), ms(1000));
    assert_eq!(player.state(), State::Paused);
    assert_eq!(player.position(), Duration::ZERO);
    player.apply(Command::Play);
    render(&mut player, 150);
    assert_eq!(player.synth.starts(), [(600, 60)]);
}

#[test]
fn without_a_song_there_is_silence() {
    let mut player = Player::new(Recorder::default(), RATE);
    for command in [Command::Play, Command::Seek(ms(5)), Command::Stop] {
        player.apply(command);
        assert_eq!(render(&mut player, 100), 0);
        assert_eq!(player.state(), State::Paused);
        assert_eq!(player.position(), Duration::ZERO);
    }
}
