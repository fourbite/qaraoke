//! How many phones there are, and how much each may ask.

use std::{
    collections::HashMap,
    net::Ipv4Addr,
    time::{Duration, Instant},
};

use crate::http::Refusal;

const PHONES: usize = 30;

/// A phone that asks nothing for this long is gone. The page asks every few seconds while it shows.
const STAYS: Duration = Duration::from_secs(120);

/// Time to pay for a request that costs one, and how much may be asked at once.
struct Budget {
    pays_one_in: Duration,
    at_once: u32,
}

const FOR_EACH: Budget = Budget {
    pays_one_in: Duration::from_millis(200),
    at_once: 40,
};
/// The app answers between two frames, and searches next to them, so this is what keeps the lyrics smooth.
const FOR_ALL: Budget = Budget {
    pays_one_in: Duration::from_millis(25),
    at_once: 200,
};

/// The moment until which everything that was asked is paid for.
#[derive(Clone, Copy)]
struct Debt(Instant);

impl Debt {
    /// Whether a request with this cost fits in now. Only then it counts.
    fn add(&mut self, cost: u32, budget: &Budget, now: Instant) -> bool {
        let until = self.0.max(now) + budget.pays_one_in * cost;
        let fits = until - now <= budget.pays_one_in * budget.at_once;
        if fits {
            self.0 = until;
        }
        fits
    }
}

struct Visitor {
    asked: Instant,
    debt: Debt,
}

/// A phone is its address here, because it could make up anything else anew for each request.
pub(crate) struct Visitors {
    phones: HashMap<Ipv4Addr, Visitor>,
    debt: Debt,
}

impl Visitors {
    pub fn new(now: Instant) -> Self {
        Self {
            phones: HashMap::new(),
            debt: Debt(now),
        }
    }

    pub fn count(&self, now: Instant) -> usize {
        let phones = self.phones.values();
        phones.filter(|phone| phone.is_there(now)).count()
    }

    /// Lets a phone ask something with this cost, or says why not.
    pub fn ask(&mut self, address: Ipv4Addr, cost: u32, now: Instant) -> Result<(), Refusal> {
        self.phones.retain(|_, phone| phone.is_there(now));
        if self.phones.len() >= PHONES && !self.phones.contains_key(&address) {
            return Err(Refusal::Phones);
        }
        let new = Visitor {
            asked: now,
            debt: Debt(now),
        };
        let phone = self.phones.entry(address).or_insert(new);
        phone.asked = now;
        // One that asks too much uses up nothing of what is for all.
        let fits = phone.debt.add(cost, &FOR_EACH, now) && self.debt.add(cost, &FOR_ALL, now);
        if fits { Ok(()) } else { Err(Refusal::Often) }
    }
}

impl Visitor {
    fn is_there(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.asked) < STAYS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFTEN: Result<(), Refusal> = Err(Refusal::Often);

    fn phone(number: u8) -> Ipv4Addr {
        Ipv4Addr::new(192, 168, 1, number)
    }

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn a_phone_that_asks_too_often_waits() {
        let start = Instant::now();
        let mut visitors = Visitors::new(start);
        for _ in 0..40 {
            assert_eq!(visitors.ask(phone(1), 1, start), Ok(()));
        }
        assert_eq!(visitors.ask(phone(1), 1, start), OFTEN);
        // Others do not wait with it.
        assert_eq!(visitors.ask(phone(2), 1, start), Ok(()));
        // Asking in vain costs nothing.
        assert_eq!(visitors.ask(phone(1), 1, start + ms(199)), OFTEN);
        assert_eq!(visitors.ask(phone(1), 1, start + ms(200)), Ok(()));
        assert_eq!(visitors.ask(phone(1), 1, start + ms(200)), OFTEN);
        // After a while it can ask as much at once as in the beginning, and not more.
        let later = start + ms(100_000);
        assert_eq!(visitors.ask(phone(1), 41, later), OFTEN);
        assert_eq!(visitors.ask(phone(1), 40, later), Ok(()));
        assert_eq!(visitors.ask(phone(1), 1, later), OFTEN);
    }

    #[test]
    fn all_phones_together_have_a_limit() {
        let start = Instant::now();
        let mut visitors = Visitors::new(start);
        for number in 1..=5 {
            assert_eq!(visitors.ask(phone(number), 40, start), Ok(()));
        }
        assert_eq!(visitors.ask(phone(6), 1, start), OFTEN);
        assert_eq!(visitors.ask(phone(7), 4, start + ms(99)), OFTEN);
        assert_eq!(visitors.ask(phone(8), 4, start + ms(100)), Ok(()));
        assert_eq!(visitors.ask(phone(9), 1, start + ms(100)), OFTEN);
    }

    /// When a plugin asks everybody something. Each page looks at the queue at the same time.
    #[test]
    fn all_phones_can_send_a_message_at_once() {
        let start = Instant::now();
        let mut visitors = Visitors::new(start);
        for number in 1..=30 {
            for cost in [1, 2] {
                assert_eq!(visitors.ask(phone(number), cost, start), Ok(()));
            }
        }
    }

    #[test]
    fn what_a_greedy_phone_does_not_get_is_left_for_others() {
        let start = Instant::now();
        let mut visitors = Visitors::new(start);
        assert_eq!(visitors.ask(phone(1), 40, start), Ok(()));
        for _ in 0..1000 {
            assert_eq!(visitors.ask(phone(1), 40, start), OFTEN);
        }
        for number in 2..=5 {
            assert_eq!(visitors.ask(phone(number), 40, start), Ok(()));
        }
    }

    #[test]
    fn there_is_room_again_when_a_phone_is_gone() {
        let start = Instant::now();
        let mut visitors = Visitors::new(start);
        assert_eq!(visitors.count(start), 0);
        for number in 1..=30 {
            assert_eq!(visitors.ask(phone(number), 1, start), Ok(()));
        }
        assert_eq!(visitors.count(start), 30);
        let full = Err(Refusal::Phones);
        assert_eq!(visitors.ask(phone(31), 1, start), full);
        // The ones that are there already can go on.
        let later = start + ms(119_999);
        assert_eq!(visitors.ask(phone(1), 1, later), Ok(()));
        assert_eq!(visitors.count(later), 30);
        assert_eq!(visitors.ask(phone(31), 1, later), full);
        let gone = start + STAYS;
        assert_eq!(visitors.count(gone), 1);
        assert_eq!(visitors.ask(phone(31), 1, gone), Ok(()));
        assert_eq!(visitors.count(gone), 2);
    }
}
