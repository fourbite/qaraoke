//! The songs that wait to be sung, and whose turn it is.

use std::path::{Path, PathBuf};

use crate::singers::{Singers, known_as};

/// One place in the queue. The same song can have several.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueueEntry {
    /// Stays with the entry until the app closes.
    pub id: u64,
    pub path: PathBuf,
    /// Who sings it, when somebody said so.
    pub singer: Option<String>,
    /// Somebody put it where it is, so singers who take turns leave it there.
    pub(crate) is_placed: bool,
    /// Its file could not be reached since the last song started.
    is_out_of_reach: bool,
}

impl QueueEntry {
    pub(crate) fn saved(path: PathBuf, singer: Option<String>, is_placed: bool) -> Self {
        Self {
            path,
            singer,
            is_placed,
            ..Self::default()
        }
    }
}

/// The first entry is the song on the stage, so that it is still first after a crash.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    entries: Vec<QueueEntry>,
    next_id: u64,
    /// For the next songs, until another one is chosen.
    singer: Option<String>,
    takes_turns: bool,
    /// Who sings now or sang last, which can be somebody without a name. `None` before the first song.
    sang_last: Option<Option<String>>,
}

impl Queue {
    pub(crate) fn new(entries: Vec<QueueEntry>, singer: Option<String>, takes_turns: bool) -> Self {
        let mut queue = Self {
            next_id: entries.len() as u64,
            entries,
            singer,
            takes_turns,
            sang_last: None,
        };
        for (id, entry) in (0..).zip(&mut queue.entries) {
            entry.id = id;
        }
        queue
    }

    pub fn entries(&self) -> &[QueueEntry] {
        &self.entries
    }

    /// Who sings the songs that are added next.
    pub fn singer(&self) -> Option<&str> {
        self.singer.as_deref()
    }

    pub fn takes_turns(&self) -> bool {
        self.takes_turns
    }

    /// Puts a song at the end and gives the id of its entry.
    pub fn add(&mut self, path: &Path) -> u64 {
        self.put(self.entries.len(), path, self.singer.clone(), false)
    }

    /// The same for one singer, who does not sing the songs that are added next.
    pub(crate) fn add_for(&mut self, path: &Path, singer: Option<String>) -> u64 {
        self.put(self.entries.len(), path, singer, false)
    }

    /// Puts a song at a place, or at the end when there are fewer entries. It stays there.
    pub fn insert(&mut self, place: usize, path: &Path) -> u64 {
        let place = place.min(self.entries.len());
        self.put(place, path, self.singer.clone(), true)
    }

    fn put(&mut self, place: usize, path: &Path, singer: Option<String>, is_placed: bool) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let entry = QueueEntry::saved(path.to_owned(), singer, is_placed);
        self.entries.insert(place, QueueEntry { id, ..entry });
        self.take_turns();
        id
    }

    /// Does nothing when the entry is gone.
    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|entry| entry.id != id);
        self.take_turns();
    }

    /// Moves an entry to a place, or to the end when there are fewer. It stays there when singers take
    /// turns. Does nothing when the entry is gone or there already.
    pub fn move_to(&mut self, id: u64, place: usize) {
        let place = place.min(self.entries.len().saturating_sub(1));
        if let Some(from) = self.place(id).filter(|from| *from != place) {
            let entry = self.entries.remove(from);
            self.entries.insert(place, entry);
            self.entries[place].is_placed = true;
            self.take_turns();
        }
    }

    /// The song of this entry is on the stage now. It is the first one, and stays that when it is cut off.
    pub fn start(&mut self, id: u64) {
        self.move_to(id, 0);
        if let Some(first) = self.entries.first_mut().filter(|entry| entry.id == id) {
            first.is_placed = true;
            self.sang_last = Some(first.singer.clone());
        }
        for entry in &mut self.entries {
            entry.is_out_of_reach = false;
        }
        self.take_turns();
    }

    /// The song could not be reached, so it is nobody's turn until the next song starts. It keeps its place.
    pub fn pass_over(&mut self, id: u64) {
        if let Some(place) = self.place(id) {
            self.entries[place].is_out_of_reach = true;
            self.take_turns();
        }
    }

    /// Whether singers take turns from now on. The order stays as it is when they stop.
    pub fn set_takes_turns(&mut self, takes_turns: bool) {
        self.takes_turns = takes_turns;
        self.take_turns();
    }

    /// Gives a song its singer, who also sings the next songs. Gives whether the entry is there.
    pub(crate) fn name(&mut self, id: u64, singer: Option<String>) -> bool {
        let place = self.place(id);
        if let Some(place) = place {
            self.entries[place].singer.clone_from(&singer);
            self.singer = singer;
            self.take_turns();
        }
        place.is_some()
    }

    /// The songs of this singer have none any more, in whatever way the name is written there.
    pub(crate) fn forget_singer(&mut self, name: &str) {
        let name = known_as(name);
        for singer in self.singers() {
            singer.take_if(|singer| known_as(singer) == name);
        }
        self.take_turns();
    }

    /// Writes each name as it is written here, because two ways to write one would be two singers who take turns.
    pub(crate) fn write_names_as(&mut self, here: &Singers) {
        for singer in self.singers().flatten() {
            let known = known_as(singer);
            if let Some(name) = here.written(&known).filter(|_| !known.is_empty()) {
                name.clone_into(singer);
            }
        }
        self.take_turns();
    }

    /// Everywhere that a name can be.
    fn singers(&mut self) -> impl Iterator<Item = &mut Option<String>> {
        let singers = self.entries.iter_mut().map(|entry| &mut entry.singer);
        singers.chain([&mut self.singer]).chain(&mut self.sang_last)
    }

    fn place(&self, id: u64) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    /// Puts the songs in the order of turns: each place goes to the first song of the singer whose last turn
    /// is the longest ago. Singers without a turn yet go first, in the order of their songs.
    ///
    /// Doing it again changes nothing, and neither does the first song when it goes.
    fn take_turns(&mut self) {
        if !self.takes_turns {
            return;
        }
        let is_fixed = |entry: &QueueEntry| entry.is_placed || entry.is_out_of_reach;
        let entries = std::mem::take(&mut self.entries);
        let length = entries.len();
        let (fixed, mut free): (Vec<_>, Vec<_>) =
            (0..).zip(entries).partition(|(_, entry)| is_fixed(entry));
        let mut fixed = fixed.into_iter().peekable();
        // Everybody who had a turn, the last one at the end.
        let mut turns: Vec<_> = self.sang_last.iter().cloned().collect();
        for place in 0..length {
            let last_turn = |entry: &QueueEntry| turns.iter().position(|it| *it == entry.singer);
            let next = fixed.next_if(|(fixed, _)| *fixed == place);
            let (_, entry) = next.unwrap_or_else(|| {
                let free_songs = free.iter().enumerate();
                let next = free_songs.min_by_key(|(_, (_, entry))| last_turn(entry));
                let (next, _) = next.expect("a place that is not fixed has a song");
                free.remove(next)
            });
            if !entry.is_out_of_reach {
                turns.retain(|singer| *singer != entry.singer);
                turns.push(entry.singer.clone());
            }
            self.entries.push(entry);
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

    fn queue<const N: usize>(paths: [&str; N]) -> Queue {
        let entry = |path: &str| QueueEntry::saved(path.into(), None, false);
        Queue::new(paths.map(entry).to_vec(), None, false)
    }

    /// Singers take turns with these songs. The singer is the letter, and `!` is a song that was moved.
    fn turns(songs: &str) -> Queue {
        let entry = |song: &str| {
            let name = song.trim_end_matches('!');
            let singer = name.trim_end_matches(|c: char| c.is_ascii_digit());
            let singer = (singer != "-").then(|| singer.to_owned());
            QueueEntry::saved(name.into(), singer, song != name)
        };
        Queue::new(songs.split(' ').map(entry).collect(), None, true)
    }

    fn id(queue: &Queue, song: &str) -> u64 {
        let mut entries = queue.entries().iter();
        entries
            .find(|entry| entry.path == Path::new(song))
            .unwrap()
            .id
    }

    fn add(queue: &mut Queue, song: &str, singer: &str) {
        let id = queue.add(Path::new(song));
        queue.name(id, Some(singer.to_owned()));
    }

    /// The first song is sung to its end.
    fn sing(queue: &mut Queue) {
        let first = queue.entries()[0].id;
        queue.start(first);
        queue.remove(first);
    }

    #[test]
    fn singers_take_turns() {
        for (songs, order) in [
            ("a1", "a1"),
            ("a1 a2 a3 b1 b2 c1", "a1 b1 c1 a2 b2 a3"),
            // Songs without a name are those of one singer.
            ("-1 -2 a1 -3 a2", "-1 a1 -2 a2 -3"),
            ("a1 a2! a3 b1 b2", "a1 a2 b1 a3 b2"),
            ("a1 b1 b2 b3! c1", "a1 b1 c1 b3 b2"),
            ("a1! a2! b1! a3", "a1 a2 b1 a3"),
        ] {
            let mut queue = turns(songs);
            queue.set_takes_turns(true);
            assert_eq!(paths(&queue).join(" "), order, "{songs}");
        }
    }

    #[test]
    fn without_turns_the_order_is_the_one_of_the_keys() {
        let mut queue = turns("a1 a2 b1");
        queue.set_takes_turns(false);
        queue.move_to(id(&queue, "b1"), 0);
        add(&mut queue, "b2", "b");
        assert_eq!(paths(&queue), ["b1", "a1", "a2", "b2"]);
        queue.set_takes_turns(true);
        queue.set_takes_turns(false);
        assert_eq!(paths(&queue), ["b1", "a1", "b2", "a2"]);
    }

    #[test]
    fn nobody_sings_twice_while_another_one_waits() {
        // Somebody comes while the song is on.
        let mut queue = turns("a1 a2");
        queue.start(id(&queue, "a1"));
        add(&mut queue, "b1", "b");
        assert_eq!(paths(&queue), ["a1", "b1", "a2"]);
        // And here it is over already.
        let mut queue = turns("a1 a2");
        sing(&mut queue);
        add(&mut queue, "b1", "b");
        assert_eq!(paths(&queue), ["b1", "a2"]);
        // A song without a name was a turn too.
        let mut queue = turns("-1 -2");
        sing(&mut queue);
        add(&mut queue, "b1", "b");
        assert_eq!(paths(&queue), ["b1", "-2"]);
    }

    #[test]
    fn a_song_that_was_moved_stays_and_one_at_the_end_does_not_become_one() {
        let mut queue = turns("a1 b1 a2 b2");
        queue.start(id(&queue, "a1"));
        queue.move_to(id(&queue, "a2"), 1);
        assert_eq!(paths(&queue), ["a1", "a2", "b1", "b2"]);
        // Nothing moves here.
        queue.move_to(id(&queue, "b2"), 9);
        add(&mut queue, "c1", "c");
        assert_eq!(paths(&queue), ["a1", "a2", "b1", "c1", "b2"]);
    }

    #[test]
    fn a_song_that_starts_is_first_and_stays_that_when_it_is_cut_off() {
        let mut queue = turns("a1 b1 a2 b2");
        queue.start(id(&queue, "b2"));
        assert_eq!(paths(&queue), ["b2", "a1", "b1", "a2"]);
        // Its speaker is gone, and somebody else wants to sing.
        add(&mut queue, "c1", "c");
        assert_eq!(paths(&queue), ["b2", "a1", "c1", "b1", "a2"]);
        // Also when it was the first one before.
        let mut queue = turns("a1 b1");
        queue.start(id(&queue, "a1"));
        add(&mut queue, "c1", "c");
        assert_eq!(paths(&queue), ["a1", "b1", "c1"]);
        queue.start(99);
        assert_eq!(paths(&queue), ["a1", "b1", "c1"]);
    }

    #[test]
    fn a_song_out_of_reach_is_no_turn_for_its_singer() {
        let mut queue = turns("a1 b1 a2 b2 a3 b3");
        let mut sung = Vec::new();
        while queue.entries().len() > 1 {
            if queue.entries()[0].path == Path::new("a1") {
                queue.pass_over(id(&queue, "a1"));
                assert_eq!(queue.entries()[0].path, Path::new("a1"));
            }
            let mut entries = queue.entries().iter();
            let next = entries.find(|entry| entry.path != Path::new("a1"));
            let next = next.unwrap().clone();
            queue.start(next.id);
            queue.remove(next.id);
            sung.push(next.path);
        }
        assert_eq!(sung, ["b1", "a2", "b2", "a3", "b3"].map(PathBuf::from));
        queue.pass_over(99);
        // It is a song like any other once another one has started.
        add(&mut queue, "c1", "c");
        queue.start(id(&queue, "c1"));
        add(&mut queue, "b4", "b");
        add(&mut queue, "a4", "a");
        assert_eq!(paths(&queue), ["c1", "a1", "b4", "a4"]);
    }

    #[test]
    fn a_name_that_is_forgotten_leaves_a_song_without_one() {
        let mut queue = turns("a1 b1");
        sing(&mut queue);
        queue.forget_singer("a");
        // The turn before was one of somebody without a name.
        queue.singer = None;
        queue.add(Path::new("-1"));
        assert_eq!(paths(&queue), ["b1", "-1"]);
        queue.forget_singer("b");
        assert!(queue.entries().iter().all(|entry| entry.singer.is_none()));
        // The app may have closed before the queue got the way to write the name that stayed.
        let mut queue = turns("A\u{202e}1 b1");
        queue.forget_singer("a");
        let singers = queue.entries().iter().map(|entry| entry.singer.as_deref());
        assert_eq!(singers.collect::<Vec<_>>(), [None, Some("b")]);
    }

    /// Every queue of up to five songs by three singers, each of them moved by hand or not.
    #[test]
    fn turns_keep_their_rules_in_every_small_queue() {
        const KINDS: [&str; 6] = ["a", "b", "-", "a!", "b!", "-!"];
        for length in 1..=5 {
            for number in 0..KINDS.len().pow(length) {
                let kind = |place: u32| KINDS[number / KINDS.len().pow(place) % KINDS.len()];
                let song = |place| {
                    let (singer, mark) = kind(place).split_at(1);
                    format!("{singer}{place}{mark}")
                };
                let songs: Vec<_> = (0..length).map(song).collect();
                let before = turns(&songs.join(" "));
                let mut queue = before.clone();
                queue.set_takes_turns(true);
                let order = queue.entries().to_vec();

                for (place, entry) in before.entries().iter().enumerate() {
                    assert!(!entry.is_placed || order[place] == *entry, "{songs:?}");
                }
                for singer in [Some("a"), Some("b"), None] {
                    let songs_of = |entries: &[QueueEntry]| -> Vec<u64> {
                        let free = entries.iter().filter(|entry| !entry.is_placed);
                        let own = free.filter(|entry| entry.singer.as_deref() == singer);
                        own.map(|entry| entry.id).collect()
                    };
                    assert_eq!(songs_of(&order), songs_of(before.entries()), "{songs:?}");
                }
                // The order does not change by itself, also while its songs are sung one by one.
                queue.set_takes_turns(true);
                assert_eq!(queue.entries(), order, "{songs:?}");
                for sung in 1..=order.len() {
                    sing(&mut queue);
                    assert_eq!(queue.entries(), &order[sung..], "{songs:?}");
                }
            }
        }
    }

    #[test]
    fn songs_go_where_they_are_put() {
        let mut queue = queue(["a", "b"]);
        queue.insert(0, Path::new("first"));
        queue.insert(99, Path::new("last"));
        queue.add(Path::new("a"));
        assert_eq!(paths(&queue), ["first", "a", "b", "last", "a"]);
    }

    #[test]
    fn an_entry_is_removed_and_the_same_song_stays() {
        let mut queue = queue(["a", "b"]);
        let id = queue.add(Path::new("a"));
        queue.remove(id);
        assert_eq!(paths(&queue), ["a", "b"]);
        queue.remove(id);
        assert_eq!(paths(&queue), ["a", "b"]);
        assert_ne!(queue.add(Path::new("c")), id);
    }

    #[test]
    fn an_entry_moves_both_ways() {
        let mut queue = queue(["a", "b", "c"]);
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
