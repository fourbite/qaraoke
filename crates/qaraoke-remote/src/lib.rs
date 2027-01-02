//! Lets phones on the home network search, see the queue, add songs and take back their own.
//!
//! [`Remote`] is the server. It is there from [`Remote::start`] until it is dropped. Its threads refuse what is
//! not allowed, and hand everything else over as an [`Ask`], which the app answers: a search on any thread, and the rest on the
//! one that has its [`Party`]. `docs/remote.md` says who could do harm and what stops them.

mod ask;
mod code;
mod connections;
mod door;
mod guests;
mod home;
mod http;
mod nearby;
mod party;
mod server;
mod visitors;
mod wish;

#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod test_party;
#[cfg(test)]
mod tests;

pub use ask::{Ask, PartyAsk, Search};
pub use home::Home;
pub use nearby::Nearby;
pub use party::{Party, Place, Queue, Song};
pub use server::{Remote, StartError};
