//! How long a test waits in real time for something that has to happen.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// Long enough for a busy computer. Only a broken test waits for all of it.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// How long the other tests wait once one waited in vain. The run has failed by then, and what is broken often
/// breaks many tests: a minute for each of them takes longer than a mutant may. The tests that draw run one after
/// the other, so for them each second of this counts about 30 times.
const PATIENCE_AFTER_THAT: Duration = Duration::from_secs(1);

/// The one that all tests of a run share.
pub static WAITING: Waiting = Waiting::new();

pub struct Waiting {
    was_in_vain: AtomicBool,
}

impl Waiting {
    const fn new() -> Self {
        Self {
            was_in_vain: AtomicBool::new(false),
        }
    }

    /// Fails a test that has waited for too long.
    #[track_caller]
    pub fn check(&self, waited: Duration) {
        if waited >= PATIENCE {
            self.was_in_vain.store(true, Ordering::Relaxed);
            panic!("it never happened");
        }
        assert!(
            !self.was_in_vain.load(Ordering::Relaxed) || waited < PATIENCE_AFTER_THAT,
            "it did not happen in the short time after another test waited in vain"
        );
    }
}

#[test]
fn after_one_test_waited_in_vain_the_others_wait_only_shortly() {
    let waiting = Waiting::new();
    let fails = |waited| std::panic::catch_unwind(|| waiting.check(waited)).is_err();
    let moment = Duration::from_millis(1);
    assert!(!fails(PATIENCE - moment));
    assert!(fails(PATIENCE));
    assert!(!fails(PATIENCE_AFTER_THAT - moment));
    assert!(fails(PATIENCE_AFTER_THAT));
}
