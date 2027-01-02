//! A party that is only in memory.

use std::path::Path;

use crate::{Ask, Message, Panel, Party, Place, Queue, Song};

pub(crate) struct TestParty {
    pub songs: Vec<Song>,
    pub queue: Queue,
    pub panels: Vec<Panel>,
    /// What the panels were told.
    pub told: Vec<Message>,
    /// The panels have no time.
    pub is_busy: bool,
    next_id: u64,
}

impl TestParty {
    pub fn new(songs: usize) -> Self {
        let song = |number| Song {
            path: format!("/secret/{number}.kar").into(),
            title: format!("Song {number}"),
            artist: Some("Artist".to_owned()),
        };
        Self {
            songs: (0..songs).map(song).collect(),
            queue: Queue::default(),
            panels: Vec::new(),
            told: Vec::new(),
            is_busy: false,
            next_id: 0,
        }
    }

    pub fn add_at_computer(&mut self, title: &str) {
        self.put(title.to_owned(), None);
    }

    fn put(&mut self, title: String, singer: Option<String>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.queue.waiting.push(Place {
            id,
            title,
            artist: Some("Artist".to_owned()),
            singer,
        });
        id
    }

    pub fn start_next(&mut self) {
        self.queue.on = Some(self.queue.waiting.remove(0));
    }

    pub fn search(&self, text: &str) -> Vec<Song> {
        let songs = self.songs.iter();
        songs
            .filter(|song| song.title.starts_with(text))
            .cloned()
            .collect()
    }

    pub fn answer(&mut self, ask: Ask) {
        match ask {
            // Gives more than was asked for, because the server must not count on that.
            Ask::Search(search) => search.answer(|text, _| self.search(text)),
            Ask::Party(ask) => ask.answer(self),
        }
    }

    /// The song on the stage first.
    pub fn titles(&self) -> Vec<&str> {
        let places = self.queue.on.iter().chain(&self.queue.waiting);
        places.map(|place| &*place.title).collect()
    }
}

impl Party for TestParty {
    fn queue(&self) -> Queue {
        self.queue.clone()
    }

    fn add(&mut self, song: &Path, singer: &str) -> Option<u64> {
        let song = self.songs.iter().find(|it| it.path == song)?;
        Some(self.put(song.title.clone(), Some(singer.to_owned())))
    }

    fn remove(&mut self, id: u64) {
        self.queue.waiting.retain(|place| place.id != id);
    }

    fn panels(&self) -> Vec<Panel> {
        self.panels.clone()
    }

    fn tell(&mut self, message: &Message) -> bool {
        if !self.is_busy {
            self.told.push(message.clone());
        }
        !self.is_busy
    }
}
