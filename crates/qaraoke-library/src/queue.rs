//! The songs that wait to be sung.

use std::path::{Path, PathBuf};

/// One place in the queue. The same song can have several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueEntry {
    /// Stays with the entry until the app closes.
    pub id: u64,
    pub path: PathBuf,
}

/// The first entry is the song on the stage, so that it is still first after a crash.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    entries: Vec<QueueEntry>,
    next_id: u64,
}

impl Queue {
    pub(crate) fn new(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut queue = Self::default();
        for path in paths {
            queue.add(&path);
        }
        queue
    }

    pub fn entries(&self) -> &[QueueEntry] {
        &self.entries
    }

    /// Puts a song at the end and gives the id of its entry.
    pub fn add(&mut self, path: &Path) -> u64 {
        self.insert(self.entries.len(), path)
    }

    /// Puts a song at a place, or at the end when there are fewer entries.
    pub fn insert(&mut self, place: usize, path: &Path) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let path = path.to_owned();
        let place = place.min(self.entries.len());
        self.entries.insert(place, QueueEntry { id, path });
        id
    }

    /// Does nothing when the entry is gone.
    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|entry| entry.id != id);
    }

    /// Moves an entry to a place, or to the end when there are fewer. Does nothing when it is gone.
    pub fn move_to(&mut self, id: u64, place: usize) {
        if let Some(from) = self.entries.iter().position(|entry| entry.id == id) {
            let entry = self.entries.remove(from);
            self.entries.insert(place.min(self.entries.len()), entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(queue: &Queue) -> Vec<&str> {
        let paths = queue.entries().iter().map(|entry| entry.path.to_str());
        paths.map(Option::unwrap).collect()
    }

    #[test]
    fn songs_go_where_they_are_put() {
        let mut queue = Queue::new(["a".into(), "b".into()]);
        queue.insert(0, Path::new("first"));
        queue.insert(99, Path::new("last"));
        queue.add(Path::new("a"));
        assert_eq!(paths(&queue), ["first", "a", "b", "last", "a"]);
    }

    #[test]
    fn an_entry_is_removed_and_the_same_song_stays() {
        let mut queue = Queue::new(["a".into(), "b".into()]);
        let id = queue.add(Path::new("a"));
        queue.remove(id);
        assert_eq!(paths(&queue), ["a", "b"]);
        queue.remove(id);
        assert_eq!(paths(&queue), ["a", "b"]);
        assert_ne!(queue.add(Path::new("c")), id);
    }

    #[test]
    fn an_entry_moves_both_ways() {
        let mut queue = Queue::new(["a".into(), "b".into(), "c".into()]);
        let [a, _, c] = [0, 1, 2].map(|place| queue.entries()[place].id);
        queue.move_to(c, 0);
        assert_eq!(paths(&queue), ["c", "a", "b"]);
        queue.move_to(c, 1);
        assert_eq!(paths(&queue), ["a", "c", "b"]);
        queue.move_to(a, 99);
        assert_eq!(paths(&queue), ["c", "b", "a"]);
        queue.remove(a);
        queue.move_to(a, 0);
        assert_eq!(paths(&queue), ["c", "b"]);
    }
}
