//! The two clocks of a script: the one on the wall, and the time that its thread has worked.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Tests bring their own.
#[derive(Clone)]
pub struct Clock {
    pub wall: Arc<dyn Fn() -> Instant + Send + Sync>,
    /// Of the thread that asks.
    pub worked: Arc<dyn Fn() -> Duration + Send + Sync>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            wall: Arc::new(Instant::now),
            worked: Arc::new(worked),
        }
    }
}

/// How roughly the system counts it. A script gets this much on top, because it can be counted without having worked.
#[cfg(windows)]
pub const ROUGHLY: Duration = Duration::from_millis(16);
#[cfg(not(windows))]
pub const ROUGHLY: Duration = Duration::ZERO;

#[cfg(unix)]
fn worked() -> Duration {
    use rustix::time::{ClockId, clock_gettime};
    let time = clock_gettime(ClockId::ThreadCPUTime);
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[cfg(windows)]
fn worked() -> Duration {
    use windows::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentThread, GetThreadTimes},
    };
    let [mut created, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: the handle of the own thread is always there, and each place is for one of the four times.
    let result = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &raw mut created,
            &raw mut ended,
            &raw mut kernel,
            &raw mut user,
        )
    };
    // Without an answer the clock on the wall counts, so that a script still ends.
    if result.is_err() {
        static BEGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        return BEGIN.get_or_init(Instant::now).elapsed();
    }
    let ticks =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) + u64::from(time.dwLowDateTime);
    Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
}

#[cfg(test)]
mod tests {
    use std::{hint, thread};

    use super::*;

    #[test]
    fn only_work_counts_and_not_waiting() {
        let clock = Clock::default();
        let start = (clock.worked)();
        thread::sleep(Duration::from_millis(100));
        let waited = (clock.worked)() - start;
        assert!(waited <= Duration::from_millis(30), "{waited:?}");
        let begin = Instant::now();
        while (clock.worked)() - start < Duration::from_millis(60) {
            hint::spin_loop();
            assert!(begin.elapsed() < Duration::from_secs(60), "it stands still");
        }
    }
}
