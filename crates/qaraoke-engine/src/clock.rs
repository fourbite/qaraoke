//! Where the singer is in the song, from the audio that was played.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering, fence},
    },
    time::Duration,
};

use crate::player::{Speed, State};

/// Audio in which the song moved without a break at one speed, known by its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stretch {
    /// When its first frame is heard.
    pub from: Duration,
    /// The place in the song after its last frame.
    pub position: Duration,
    /// When that frame is heard, on the clock of the audio device.
    pub heard_at: Duration,
    pub speed: Speed,
}

impl Stretch {
    fn heard(&self, now: Duration) -> Duration {
        let ahead = self.heard_at.saturating_sub(now);
        let ahead_in_song = ahead * u32::from(self.speed.percent()) / 100;
        self.position.saturating_sub(ahead_in_song)
    }
}

/// What the audio callback says after each buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Report {
    pub latest: Stretch,
    /// What came before it. With a slow speaker this is still being heard for a moment after a
    /// change of speed or a pause.
    pub before: Stretch,
    /// How many times the song went to another place without playing.
    pub jumps: u64,
    /// How many songs were loaded, so that nobody takes the place in one song for that in the next.
    pub loads: u64,
    /// How many commands took the song to another place, so that nobody takes the place from before
    /// one for the place after it.
    pub moves: u64,
    pub state: State,
}

impl Report {
    /// The place in the song that is heard at `now`.
    fn heard(&self, now: Duration) -> Duration {
        let position = self.latest.heard(now);
        if position < self.before.position {
            return self.before.heard(now);
        }
        position
    }

    /// The place in the song that was heard at `time`, when that is in one of the two stretches.
    pub(crate) fn place_at(&self, time: Duration) -> Option<Duration> {
        [self.latest, self.before]
            .into_iter()
            .find(|stretch| (stretch.from..=stretch.heard_at).contains(&time))
            .map(|stretch| stretch.heard(time))
    }

    pub(crate) fn is_moving(&self, now: Duration) -> bool {
        self.state == State::Playing || now < self.latest.heard_at
    }

    fn to_words(self) -> [u64; WORDS] {
        let nanos = |time: Duration| u64::try_from(time.as_nanos()).unwrap_or(u64::MAX);
        [
            nanos(self.latest.from),
            nanos(self.latest.position),
            nanos(self.latest.heard_at),
            self.latest.speed.percent().into(),
            nanos(self.before.from),
            nanos(self.before.position),
            nanos(self.before.heard_at),
            self.before.speed.percent().into(),
            self.jumps,
            self.loads,
            self.moves,
            self.state as u64,
        ]
    }

    fn from_words(words: [u64; WORDS]) -> Self {
        let stretch = |at: usize| Stretch {
            from: Duration::from_nanos(words[at]),
            position: Duration::from_nanos(words[at + 1]),
            heard_at: Duration::from_nanos(words[at + 2]),
            speed: Speed::new(words[at + 3] as u8),
        };
        Self {
            latest: stretch(0),
            before: stretch(4),
            jumps: words[8],
            loads: words[9],
            moves: words[10],
            state: [State::Paused, State::Playing, State::Ended][words[11] as usize],
        }
    }
}

const WORDS: usize = 12;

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

    fn stretch(position: u64, heard_at: u64, percent: u8) -> Stretch {
        Stretch {
            from: Duration::ZERO,
            position: ms(position),
            heard_at: ms(heard_at),
            speed: Speed::new(percent),
        }
    }

    /// 10 seconds into the song, heard at 1 second on the device clock.
    fn report() -> Report {
        Report {
            latest: stretch(10_000, 1000, 50),
            before: stretch(0, 0, 100),
            jumps: 1,
            loads: 1,
            moves: 1,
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
    fn a_change_counts_from_when_it_is_heard() {
        let (mut writer, mut clock) = report_channel();
        // At 150% up to 9.9 seconds, 50 ms of pause, then 200 ms at 50%.
        writer.write(Report {
            before: stretch(9900, 750, 150),
            ..report()
        });
        assert_eq!(clock.position(ms(650)), ms(9750));
        assert_eq!(clock.position(ms(750)), ms(9900));
        assert_eq!(clock.position(ms(800)), ms(9900));
        assert_eq!(clock.position(ms(900)), ms(9950));
    }

    #[test]
    fn never_goes_back_without_a_jump() {
        let (mut writer, mut clock) = report_channel();
        writer.write(report());
        assert_eq!(clock.position(ms(1000)), ms(10_000));
        writer.write(Report {
            latest: stretch(10_000, 1200, 50),
            ..report()
        });
        assert_eq!(clock.position(ms(1000)), ms(10_000));

        writer.write(Report {
            latest: stretch(3010, 1200, 50),
            before: stretch(3000, 0, 50),
            jumps: 2,
            ..report()
        });
        // The new place waits until it is heard.
        assert_eq!(clock.position(ms(900)), ms(3000));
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
            latest: stretch(n, n, 100),
            before: stretch(n, n, 100),
            jumps: n,
            loads: n,
            moves: n,
            state: State::Playing,
        };
        writer.write(same(1));
        assert_eq!(clock.report(), same(1));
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
    fn every_part_of_a_report_arrives() {
        for state in [State::Paused, State::Playing, State::Ended] {
            let report = Report {
                latest: Stretch {
                    from: ms(5),
                    ..stretch(1, 2, 50)
                },
                before: Stretch {
                    from: ms(8),
                    ..stretch(3, 4, 150)
                },
                jumps: 6,
                loads: 7,
                moves: 9,
                state,
            };
            assert_eq!(Report::from_words(report.to_words()), report);
        }
    }
}
