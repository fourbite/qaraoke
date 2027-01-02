//! A request on its way to the thread of the party.

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        mpsc::{self, Receiver, SyncSender},
    },
    time::Instant,
};

use crate::{
    guests::{Guest, Guests, SONGS},
    http::{Refusal, Response},
    party::{Party, Song},
    wish::{PartyWish, Wish},
};

/// What the guests did, until the server is turned off.
pub(crate) type Open = Arc<Mutex<Option<Guests>>>;

/// Something that a phone wants. One that is dropped tells the phone that the app has no time.
pub enum Ask {
    /// Takes time in a large library, and can be answered on any thread.
    Search(Search),
    /// Belongs on the thread that has the party.
    Party(PartyAsk),
}

pub struct Search {
    text: String,
    phone: Phone,
}

pub struct PartyAsk {
    wish: PartyWish,
    guest: Guest,
    phone: Phone,
}

/// The way back to a phone.
struct Phone {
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
        let phone = Phone {
            open,
            answer,
            waits: Arc::downgrade(&waits),
        };
        let ask = match wish {
            Wish::Search(text) => Self::Search(Search { text, phone }),
            Wish::Party(wish) => Self::Party(PartyAsk { wish, guest, phone }),
        };
        let answer = Answer {
            response,
            _waits: waits,
        };
        (ask, answer)
    }
}

impl Search {
    /// Answers with the songs that have this text and can be sung now, the best first, and not more than it
    /// is told. Without a text, all songs.
    pub fn answer(self, search: impl FnOnce(&str, usize) -> Vec<Song>) {
        if self.phone.waits() {
            // Nobody else waits for this: the guests are asked only when the songs are there.
            let songs = search(&self.text, SONGS);
            self.phone.tell(|guests| Ok(guests.show_songs(&songs)));
        }
    }
}

impl PartyAsk {
    /// Does what the phone wants. It does nothing when the server was turned off since, or when the phone has
    /// waited too long: somebody who saw nothing happen may have asked again.
    pub fn answer(self, party: &mut dyn Party) {
        let (wish, guest) = (self.wish, self.guest);
        self.phone
            .tell(|guests| guests.grant(&wish, guest, Instant::now(), party));
    }
}

impl Phone {
    fn waits(&self) -> bool {
        self.waits.strong_count() > 0
    }

    fn tell(self, answer: impl FnOnce(&mut Guests) -> Result<Response, Refusal>) {
        let mut open = lock(&self.open);
        if let Some(guests) = open.as_mut().filter(|_| self.waits()) {
            let response = answer(guests);
            // Nobody listens when the phone stopped waiting just now.
            let _ = self.answer.send(response.unwrap_or_else(Response::from));
        }
    }
}

/// A panic elsewhere must not become one here, and what these locks guard is whole after every step.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
