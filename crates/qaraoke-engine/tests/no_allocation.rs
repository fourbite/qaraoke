//! Proves that the audio callback leaves the memory alone.

mod common;

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::Arc,
    time::Duration,
};

use common::{RATE, midi, sound_font_bytes};
use qaraoke_engine::{Clip, Command, Key, SoundFont, Speed, State, Volume, connect, listen};
use qaraoke_song::{Channel, Music};

/// The memory of the system, with a count of what each thread asks of it.
struct Counting;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    CALLS.with(|calls| calls.set(calls.get() + 1));
}

// SAFETY: every call goes to the system as it came. Counting does not allocate: the counter is made
// at compile time and has nothing to drop.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        count();
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static MEMORY: Counting = Counting;

fn calls(work: impl FnOnce()) -> usize {
    let before = CALLS.get();
    work();
    CALLS.get() - before
}

/// Chords on every channel, more than the synthesizer has voices for, with every kind of event.
fn busy_song() -> Arc<Music> {
    let mut bytes = Vec::new();
    for channel in 0..16 {
        bytes.push((0, vec![0xC0 | channel, channel % 2]));
        bytes.push((0, vec![0xB0 | channel, 93, 100]));
        for beat in 0..20 {
            let start = beat * 100;
            bytes.push((start, vec![0xB0 | channel, 64, (beat % 2 * 127) as u8]));
            bytes.push((start, vec![0xE0 | channel, 0, 60 + beat as u8]));
            for note in [38, 50, 62, 74, 86, 98] {
                bytes.push((start, vec![0x90 | channel, note, 100]));
                bytes.push((start + 90, vec![0x80 | channel, note, 0]));
            }
        }
    }
    let events: Vec<_> = bytes.iter().map(|(tick, b)| (*tick, &b[..])).collect();
    Arc::new(Music::from_midi(&midi(&events)).unwrap())
}

#[test]
fn a_dropout_is_counted_without_memory() {
    let (mut renderer, controls) =
        connect(&SoundFont::read(&sound_font_bytes()[..]).unwrap(), RATE).unwrap();
    // 10 ms of sound, every 30 ms.
    let mut samples = [0.0f32; 2 * RATE as usize / 100];
    let calls = calls(|| {
        for buffer in 0..100 {
            let asked_at = Duration::from_millis(30 * buffer);
            let heard_at = asked_at + Duration::from_millis(5);
            renderer.render_asked(&mut samples, 2, asked_at, heard_at);
        }
    });
    assert_eq!(calls, 0);
    let dropouts = controls.dropouts();
    assert_eq!(dropouts.count().late, 99);
    assert_eq!(dropouts.gaps(98..99), [Duration::from_millis(20)]);
}

/// A quarter of a second, in fewer frames than the speaker has.
fn sound() -> Arc<Clip> {
    let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    file.extend([22_050, 44_100].map(u32::to_le_bytes).concat());
    file.extend(b"\x02\0\x10\0data");
    file.extend(11_024_u32.to_le_bytes());
    file.extend([7; 11_024]);
    Arc::new(Clip::read(&file).unwrap())
}

#[test]
fn the_callback_neither_allocates_nor_frees() {
    assert_eq!(calls(|| drop(std::hint::black_box(Box::new(1)))), 2);
    [512, 2048].into_iter().for_each(play_all_in_buffers_of);
}

fn play_all_in_buffers_of(frames: usize) {
    let (mut renderer, mut controls) =
        connect(&SoundFont::read(&sound_font_bytes()[..]).unwrap(), RATE).unwrap();
    let melody = Channel::from_number(1).unwrap();
    let commands = [
        Command::Play,
        Command::Load(busy_song()),
        Command::Play,
        Command::Key(Key::new(5)),
        Command::Speed(Speed::new(150)),
        Command::Melody(Some(melody)),
        Command::Mute(melody, true),
        Command::Pause,
        Command::Play,
        Command::Mute(melody, false),
        Command::Seek(Duration::from_millis(900)),
        Command::Stop,
        // A second song, so that the first one has to go.
        Command::Load(busy_song()),
        Command::Sound(Some(sound())),
        Command::Play,
        Command::Sound(Some(sound())),
        Command::Sound(None),
        Command::Sound(Some(sound())),
    ];
    let mut samples = vec![0.0f32; 2 * frames];
    let mut now = Duration::ZERO;
    let mut render = |buffers| {
        let calls = calls(|| {
            for _ in 0..buffers {
                renderer.render(&mut samples, 2, now);
                now += Duration::from_millis(10);
            }
        });
        assert_eq!(calls, 0);
    };
    for command in commands {
        controls.send(command).unwrap();
        controls.set_volume(Volume::new(30));
        render(10);
    }
    // To the end of the song and past it.
    render(300);
    assert_eq!(controls.state(), State::Ended);
}

#[test]
fn the_callback_of_a_microphone_neither_allocates_nor_frees() {
    let (mut ear, mut heard) = listen(RATE);
    let samples = [0.1; 2 * 512];
    // More than there is room for, while nobody takes it.
    let calls = calls(|| {
        for buffer in 0..1000 {
            ear.take(&samples, 2, Duration::from_millis(10 * buffer));
        }
    });
    assert_eq!(calls, 0);
    let mut count = 0;
    heard.take(|samples, _| count += samples.len());
    assert!(count > RATE as usize, "{count}");
}
