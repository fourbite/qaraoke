//! Lets phones on the home network search, see the queue, add songs and take back their own.
//!
//! [`Programs`] is the server for programs on this computer, which is another port with another code.
//!
//! [`Remote`] is the server for phones. It is there from [`Remote::start`] until it is dropped. Its threads refuse what is
//! not allowed, and hand everything else over as an [`Ask`], which the app answers: a search on any thread, and the rest on the
//! one that has its [`Party`]. `docs/remote.md` says who could do harm and what stops them.

mod ask;
mod code;
mod connections;
mod door;
mod guests;
mod home;
mod http;
mod listener;
mod party;
mod programs;
mod server;
mod visitors;
mod websocket;
mod wish;

#[cfg(test)]
mod program_tests;
#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod test_party;
#[cfg(test)]
mod tests;

pub use ask::{Ask, PartyAsk, Search};
pub use home::Home;
pub use party::{Party, Place, Queue, Song};
pub use programs::{ProgramCode, Programs};
pub use server::{Remote, StartError};
