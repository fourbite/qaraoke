//! Catches panics, and says so before they happen: a panic hook runs before anybody knows whether the
//! panic is caught. This is here because every crate that catches one depends on this one.

use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
};

/// Who goes on after a panic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Catcher {
    /// The audio callback. A panic hook must not wait, write or allocate there.
    AudioCallback,
    Background,
}

thread_local! {
    static CATCHER: Cell<Option<Catcher>> = const { Cell::new(None) };
}

/// Gives `None` when the work panics. What it was working on may be left half done.
pub fn catch<T>(catcher: Catcher, work: impl FnOnce() -> T) -> Option<T> {
    let before = CATCHER.replace(Some(catcher));
    let result = catch_unwind(AssertUnwindSafe(work));
    CATCHER.set(before);
    result.ok()
}

/// Who catches the panic that a panic hook is called for. It is for one panic only: another one before
/// the first is caught, as from a destructor, ends the process.
pub fn take_catcher() -> Option<Catcher> {
    CATCHER.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_caught_by_the_nearest_one() {
        let outer = catch(Catcher::Background, || {
            let inner = catch(Catcher::AudioCallback, || {
                assert_eq!(take_catcher(), Some(Catcher::AudioCallback));
                // Nobody catches a second one.
                assert_eq!(take_catcher(), None);
                panic!("made by the test")
            });
            assert_eq!(inner, None::<()>);
            take_catcher()
        });
        assert_eq!(outer, Some(Some(Catcher::Background)));
        assert_eq!(take_catcher(), None);
    }
}
