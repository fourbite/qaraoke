//! Where the singer is in the song, from the audio that was played.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering, fence},
    },
    time::Duration,
};

use crate::player::{Speed, State};

/// What the audio callback says after each buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Report {
    /// The place in the song after the last frame that moved it.
    pub position: Duration,
    /// When that frame is heard, on the clock of the audio device.
    pub heard_at: Duration,
    /// Where the last jump went, and how many there were.
    pub jump_target: Duration,
    pub jumps: u64,
    pub speed: Speed,
    /// Where the speed last changed, and what it was before.
    pub speed_change: (Duration, Speed),
    pub state: State,
}

impl Report {
    /// The place in the song that is heard at `now`.
    fn heard(&self, now: Duration) -> Duration {
        let ahead = self.heard_at.saturating_sub(now);
        let (changed_at, speed_before) = self.speed_change;
        // How long ago, on the way to the speaker, the speed changed.
        let since_change =
            self.position.saturating_sub(changed_at) * 100 / self.speed.percent().into();
        let position = match ahead.checked_sub(since_change) {
            None => self.position.saturating_sub(in_song(ahead, self.speed)),
            Some(before) => changed_at.saturating_sub(in_song(before, speed_before)),
        };
        position.max(self.jump_target)
    }

    fn to_words(self) -> [u64; WORDS] {
        let nanos = |time: Duration| u64::try_from(time.as_nanos()).unwrap_or(u64::MAX);
        [
            nanos(self.position),
            nanos(self.heard_at),
            nanos(self.jump_target),
            self.jumps,
            self.speed.percent().into(),
            nanos(self.speed_change.0),
            self.speed_change.1.percent().into(),
            self.state as u64,
        ]
    }

    fn from_words(words: [u64; WORDS]) -> Self {
        let [
            position,
            heard_at,
            jump_target,
            jumps,
            speed,
            changed_at,
            speed_before,
            state,
        ] = words;
        Self {
            position: Duration::from_nanos(position),
            heard_at: Duration::from_nanos(heard_at),
            jump_target: Duration::from_nanos(jump_target),
            jumps,
            speed: Speed::new(speed as u8),
            speed_change: (
                Duration::from_nanos(changed_at),
                Speed::new(speed_before as u8),
            ),
            state: [State::Paused, State::Playing, State::Ended][state as usize],
        }
    }
}

const WORDS: usize = 8;

/// How far the song goes in `time`.
fn in_song(time: Duration, speed: Speed) -> Duration {
    time * u32::from(speed.percent()) / 100
}

/// The latest report, for one writer and one reader. Neither ever waits for the other.
#[derive(Default)]
struct Board {
    /// Odd while the words are being written.
    version: AtomicU64,
    words: [AtomicU64; WORDS],
}

pub(crate) struct ReportWriter(Arc<Board>);

impl ReportWriter {
    pub(crate) fn write(&mut self, report: Report) {
        let Board { version, words } = &*self.0;
        let before = version.load(Ordering::Relaxed);
        version.store(before + 1, Ordering::Relaxed);
        fence(Ordering::Release);
        for (word, value) in words.iter().zip(report.to_words()) {
            word.store(value, Ordering::Relaxed);
        }
        version.store(before + 2, Ordering::Release);
    }
}

/// Estimates the place in the song between two reports.
pub(crate) struct Clock {
    board: Arc<Board>,
    report: Report,
    /// The jump count and the place at the last question.
    last: (u64, Duration),
}

pub(crate) fn report_channel() -> (ReportWriter, Clock) {
    let board = Arc::new(Board::default());
    let clock = Clock {
        board: Arc::clone(&board),
        report: Report::default(),
        last: (0, Duration::ZERO),
    };
    (ReportWriter(board), clock)
}

impl Clock {
    /// The latest report, or the one before when a new one is just being written.
    pub(crate) fn report(&mut self) -> Report {
        let Board { version, words } = &*self.board;
        let before = version.load(Ordering::Acquire);
        let values = std::array::from_fn(|i| words[i].load(Ordering::Relaxed));
        fence(Ordering::Acquire);
        if before != 0 && before % 2 == 0 && before == version.load(Ordering::Relaxed) {
            self.report = Report::from_words(values);
        }
        self.report
    }

    /// The place in the song that is heard at `now`. Only a jump moves it back.
    pub(crate) fn position(&mut self, now: Duration) -> Duration {
        let report = self.report();
        let mut position = report.heard(now);
        if self.last.0 == report.jumps {
            position = position.max(self.last.1);
        }
        self.last = (report.jumps, position);
        position
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// 10 seconds into the song, heard at 1 second on the device clock.
    fn report() -> Report {
        Report {
            position: ms(10_000),
            heard_at: ms(1000),
            jump_target: ms(0),
            jumps: 1,
            speed: Speed::new(50),
            speed_change: (ms(0), Speed::new(100)),
            state: State::Playing,
        }
    }

    #[test]
    fn counts_back_from_what_is_still_to_be_heard() {
        let (mut writer, mut clock) = report_channel();
        writer.write(report());
        assert_eq!(clock.position(ms(800)), ms(9900));
        assert_eq!(clock.position(ms(900)), ms(9950));
        assert_eq!(clock.position(ms(1000)), ms(10_000));
        // Nothing is known after the end of the audio.
        assert_eq!(clock.position(ms(5000)), ms(10_000));
    }

    #[test]
    fn a_new_speed_counts_from_when_it_is_heard() {
        let (mut writer, mut clock) = report_channel();
        // The song went from 150% to 50% at 9.9 seconds, 200 ms before the end of the audio.
        writer.write(Report {
            speed_change: (ms(9900), Speed::new(150)),
            ..report()
        });
        assert_eq!(clock.position(ms(700)), ms(9750));
        assert_eq!(clock.position(ms(800)), ms(9900));
        assert_eq!(clock.position(ms(900)), ms(9950));
    }

    #[test]
    fn never_goes_back_without_a_jump() {
        let (mut writer, mut clock) = report_channel();
        writer.write(report());
        assert_eq!(clock.position(ms(1000)), ms(10_000));
        let late = Report {
            heard_at: ms(1200),
            ..report()
        };
        writer.write(late);
        assert_eq!(clock.position(ms(1000)), ms(10_000));

        writer.write(Report {
            position: ms(3010),
            jump_target: ms(3000),
            jumps: 2,
            ..late
        });
        // The new place waits until it is heard.
        assert_eq!(clock.position(ms(1000)), ms(3000));
        assert_eq!(clock.position(ms(1190)), ms(3005));
    }

    #[test]
    fn keeps_the_last_report_while_a_new_one_is_written() {
        let (mut writer, mut clock) = report_channel();
        assert_eq!(clock.report(), Report::default());
        writer.write(report());
        assert_eq!(clock.report(), report());

        writer.0.version.fetch_add(1, Ordering::Relaxed);
        writer.0.words[0].store(1, Ordering::Relaxed);
        assert_eq!(clock.report(), report());
    }

    #[test]
    fn a_report_is_never_half_old_and_half_new() {
        let (mut writer, mut clock) = report_channel();
        let same = |n: u64| Report {
            position: Duration::from_nanos(n),
            heard_at: Duration::from_nanos(n),
            jump_target: Duration::from_nanos(n),
            jumps: n,
            ..report()
        };
        writer.write(same(1));
        std::thread::scope(|scope| {
            scope.spawn(move || (2..200_000).for_each(|n| writer.write(same(n))));
            let mut last = 0;
            while last < 199_999 {
                let report = clock.report();
                assert_eq!(report, same(report.jumps));
                assert!(report.jumps >= last);
                last = report.jumps;
            }
        });
    }

    #[test]
    fn every_state_and_speed_arrives() {
        for state in [State::Paused, State::Playing, State::Ended] {
            for percent in [50, 100, 150] {
                let report = Report {
                    state,
                    speed: Speed::new(percent),
                    speed_change: (ms(7), Speed::new(200 - percent)),
                    ..report()
                };
                assert_eq!(Report::from_words(report.to_words()), report);
            }
        }
    }
}
