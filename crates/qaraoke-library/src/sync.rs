//! The same favourites, history, names and settings of songs on several computers, through a folder that a person
//! syncs already. `docs/sync.md` says why it is made like this.

mod file;
mod folder;
mod local;
mod shared;
#[cfg(test)]
mod tests;
