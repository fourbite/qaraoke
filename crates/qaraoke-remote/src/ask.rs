//! A request on its way to the thread of the party.

use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError, Weak,
    mpsc::{self, Receiver, SyncSender},
};

use crate::{
    guests::{Guest, Guests},
    http::Response,
    party::Party,
    wish::Wish,
};

/// What the guests did, until the server is turned off.
pub(crate) type Open = Arc<Mutex<Option<Guests>>>;

/// Something that a phone wants. Give it to [`Ask::answer`] on the thread that has the party. One that is
/// dropped tells the phone that the app has no time.
pub struct Ask {
    wish: Wish,
    guest: Guest,
    open: Open,
    answer: SyncSender<Response>,
    /// Gone when the phone does not wait any more.
    waits: Weak<()>,
}

/// The end of the server, which waits for the answer.
pub(crate) struct Answer {
    pub response: Receiver<Response>,
    _waits: Arc<()>,
}

impl Ask {
    pub(crate) fn new(wish: Wish, guest: Guest, open: Open) -> (Self, Answer) {
        let (answer, response) = mpsc::sync_channel(1);
        let waits = Arc::new(());
        let ask = Self {
            wish,
            guest,
            open,
            answer,
            waits: Arc::downgrade(&waits),
        };
        let answer = Answer {
            response,
            _waits: waits,
        };
        (ask, answer)
    }

    /// Does what the phone wants. It does nothing when the server was turned off since, or when the phone has
    /// waited too long: somebody who saw nothing happen may have asked again.
    pub fn answer(self, party: &mut dyn Party) {
        let mut open = lock(&self.open);
        if let Some(guests) = open.as_mut().filter(|_| self.waits.strong_count() > 0) {
            let response = guests.grant(&self.wish, self.guest, party);
            // Nobody listens when the phone stopped waiting just now.
            let _ = self.answer.send(response.unwrap_or_else(Response::from));
        }
    }
}

/// A panic elsewhere must not become one here, and what these locks guard is whole after every step.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
