//! The songs in memory, and the search through them.

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    song::Song,
    store::{Content, Scanned},
    taste::{SongList, Taste},
};

const NIKHAHIT: char = '\u{0E4D}';
const SARA_AA: char = '\u{0E32}';
const SARA_AM: char = '\u{0E33}';
const SARA_E: char = '\u{0E40}';
const SARA_AE: char = '\u{0E41}';

#[derive(Default)]
pub(crate) struct Index {
    songs: HashMap<PathBuf, Arc<Entry>>,
    /// By title. Behind the songs until [`Index::sort`].
    order: Vec<Arc<Entry>>,
    skipped: BTreeMap<PathBuf, String>,
}

/// A song with its texts as [`fold`] gives them.
struct Entry {
    song: Arc<Song>,
    title: String,
    artist: String,
    code: String,
}

impl Entry {
    fn new(song: Song) -> Self {
        let fold = |text: &Option<String>| fold(text.as_deref().unwrap_or_default());
        Self {
            title: self::fold(&song.title),
            artist: fold(&song.artist),
            code: fold(&song.code),
            song: Arc::new(song),
        }
    }

    fn has(&self, word: &str) -> bool {
        [&self.title, &self.artist, &self.code]
            .iter()
            .any(|text| text.contains(word))
    }
}

impl Index {
    pub fn put(&mut self, scanned: Scanned) {
        self.remove(&scanned.path);
        let path = scanned.path.clone();
        match scanned.content {
            Content::Song(details) => {
                let entry = Entry::new(Song {
                    path: scanned.path,
                    title: details.title,
                    artist: details.artist,
                    code: details.code,
                    is_available: scanned.is_available,
                });
                self.songs.insert(path, Arc::new(entry));
            }
            Content::Skipped(reason) => {
                self.skipped.insert(path, reason);
            }
        }
    }

    pub fn remove(&mut self, path: &Path) {
        self.songs.remove(path);
        self.skipped.remove(path);
    }

    /// Gives whether that is a change.
    pub fn set_available(&mut self, path: &Path, is_available: bool) -> bool {
        let entry = self.songs.get_mut(path);
        let Some(entry) = entry.filter(|entry| entry.song.is_available != is_available) else {
            return false;
        };
        let song = Song {
            is_available,
            ..Song::clone(&entry.song)
        };
        *entry = Arc::new(Entry::new(song));
        true
    }

    /// Makes the search show the changes. Apart from them, as it is slow for one song at a time.
    pub fn sort(&mut self) {
        self.order = self.songs.values().cloned().collect();
        self.order
            .sort_by(|a, b| (&a.title, &a.song.path).cmp(&(&b.title, &b.song.path)));
    }

    pub fn song(&self, path: &Path) -> Option<&Arc<Song>> {
        self.songs.get(path).map(|entry| &entry.song)
    }

    /// Where every song is, in no order.
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.songs.keys().map(PathBuf::as_path)
    }

    pub fn skipped(&self) -> impl Iterator<Item = (&Path, &str)> {
        let skipped = self.skipped.iter();
        skipped.map(|(path, reason)| (path.as_path(), reason.as_str()))
    }

    /// The songs of a list that have every word of the text. The one with this code goes first, then
    /// titles that start with it, then the rest, each in the order of the list.
    pub fn search(&self, list: SongList, taste: &Taste, text: &str) -> Vec<Arc<Song>> {
        let listed = self.listed(list, taste);
        let text = fold(text);
        if text.is_empty() {
            return listed.into_iter().map(|entry| entry.song.clone()).collect();
        }
        let words: Vec<_> = text.split(' ').collect();
        let mut ranks = [const { Vec::new() }; 3];
        for entry in listed {
            if words.iter().all(|word| entry.has(word)) {
                let rank = if entry.code == text {
                    0
                } else if entry.title.starts_with(&text) {
                    1
                } else {
                    2
                };
                ranks[rank].push(entry.song.clone());
            }
        }
        ranks.concat()
    }

    fn listed(&self, list: SongList, taste: &Taste) -> Vec<&Entry> {
        let by_title = self.order.iter().map(Arc::as_ref);
        let known = |paths: Vec<&Path>| {
            let entries = paths.into_iter().filter_map(|path| self.songs.get(path));
            entries.map(Arc::as_ref).collect()
        };
        match list {
            SongList::All => by_title.collect(),
            SongList::Favourites => by_title
                .filter(|entry| taste.favourites.contains(&entry.song.path))
                .collect(),
            SongList::Lately => known(taste.lately()),
            SongList::Most => known(taste.most()),
        }
    }
}

/// The form of a text that search compares: no upper case, single spaces, nothing invisible, and one
/// way to write the Thai vowels that can be typed in two.
pub(crate) fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            c if c.is_whitespace() => {
                if !folded.is_empty() && !folded.ends_with(' ') {
                    folded.push(' ');
                }
            }
            c if is_invisible(c) => {}
            // เเ looks the same as แ.
            SARA_E if folded.ends_with(SARA_E) => {
                folded.pop();
                folded.push(SARA_AE);
            }
            SARA_AA => push_sara_aa(&mut folded),
            c => folded.push(c),
        }
    }
    folded.truncate(folded.trim_end().len());
    folded
}

fn is_invisible(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}'
        )
}

/// ํ and า make ำ, also with a tone mark on either side of the circle.
fn push_sara_aa(folded: &mut String) {
    let tone = folded.chars().next_back();
    let tone = tone.filter(|c| ('\u{0E48}'..='\u{0E4B}').contains(c));
    let before = tone.map_or(folded.as_str(), |tone| folded.trim_end_matches(tone));
    if let Some(consonant) = before.strip_suffix(NIKHAHIT) {
        folded.truncate(consonant.len());
        folded.extend(tone);
        folded.push(SARA_AM);
    } else {
        folded.push(SARA_AA);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::SongDetails;

    fn scanned(path: &str, title: &str, artist: &str, code: &str) -> Scanned {
        let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        Scanned {
            path: path.into(),
            fingerprint: String::new(),
            is_available: true,
            content: Content::Song(SongDetails {
                title: title.to_owned(),
                artist: some(artist),
                code: some(code),
            }),
        }
    }

    fn index(songs: &[(&str, &str, &str)]) -> Index {
        let mut index = Index::default();
        for (number, (title, artist, code)) in songs.iter().enumerate() {
            index.put(scanned(&number.to_string(), title, artist, code));
        }
        index.sort();
        index
    }

    fn titles(index: &Index, text: &str) -> Vec<String> {
        let songs = index.search(SongList::All, &Taste::default(), text);
        songs.iter().map(|song| song.title.clone()).collect()
    }

    #[test]
    fn finds_by_title_artist_and_code() {
        let index = index(&[
            ("รักเธอ", "นักร้องหนึ่ง", "1001"),
            ("Moon River", "Someone", "2002"),
            ("ดวงจันทร์", "", ""),
        ]);
        for (text, expected) in [
            ("รัก", "รักเธอ"),
            ("ธอ", "รักเธอ"),
            ("ร้องหนึ่ง", "รักเธอ"),
            ("1001", "รักเธอ"),
            ("moon", "Moon River"),
            ("SOMEONE", "Moon River"),
            ("river some 20", "Moon River"),
            ("  river\t moon ", "Moon River"),
            ("จัน", "ดวงจันทร์"),
        ] {
            assert_eq!(titles(&index, text), [expected], "{text}");
        }
        assert!(titles(&index, "moon รัก").is_empty());
        assert!(titles(&index, "ไม่มี").is_empty());
        assert_eq!(titles(&index, " ").len(), 3);
    }

    #[test]
    fn the_best_match_goes_first() {
        let index = index(&[
            ("The 12", "", ""),
            ("A 12", "", ""),
            ("12 more", "", ""),
            ("12 days", "", ""),
            ("Zebra", "", "12"),
            ("Another", "", "312"),
        ]);
        assert_eq!(
            titles(&index, "12"),
            ["Zebra", "12 days", "12 more", "A 12", "Another", "The 12"]
        );
    }

    #[test]
    fn the_same_title_keeps_its_order() {
        let mut index = Index::default();
        for path in ["b", "a", "c"] {
            index.put(scanned(path, "Same", "", ""));
        }
        index.sort();
        let songs = index.search(SongList::All, &Taste::default(), "");
        let paths: Vec<_> = songs.iter().map(|s| s.path.clone()).collect();
        assert_eq!(paths, ["a", "b", "c"].map(PathBuf::from));
    }

    #[test]
    fn without_a_text_a_code_changes_nothing() {
        let index = index(&[("B", "", ""), ("A", "", "7"), ("C", "", "")]);
        assert_eq!(titles(&index, ""), ["A", "B", "C"]);
    }

    #[test]
    fn a_list_has_its_own_order_and_is_searched_like_all_songs() {
        let index = index(&[
            ("Sun One", "", ""),
            ("Moon", "Sun", ""),
            ("Sun Two", "", ""),
            ("Star", "", ""),
        ]);
        let mut taste = Taste::default();
        for path in ["3", "0", "not in the library"] {
            taste.toggle_favourite(Path::new(path));
        }
        for path in ["0", "2", "1", "2", "not in the library", "0", "1"] {
            taste.add(Path::new(path));
        }
        let listed = |list, text| {
            let songs = index.search(list, &taste, text);
            songs.iter().map(|s| s.title.clone()).collect::<Vec<_>>()
        };
        use SongList::{All, Favourites, Lately, Most};
        assert_eq!(listed(All, ""), ["Moon", "Star", "Sun One", "Sun Two"]);
        assert_eq!(listed(Favourites, ""), ["Star", "Sun One"]);
        assert_eq!(listed(Lately, ""), ["Moon", "Sun One", "Sun Two"]);
        // Each was sung twice, so the last one goes first.
        assert_eq!(listed(Most, ""), ["Moon", "Sun One", "Sun Two"]);
        assert_eq!(listed(Favourites, "sun"), ["Sun One"]);
        // A title that starts with the text still goes before a singer.
        assert_eq!(listed(Lately, "sun"), ["Sun One", "Sun Two", "Moon"]);
        assert!(listed(Favourites, "moon").is_empty());
    }

    #[test]
    fn thai_can_be_typed_in_two_ways() {
        assert_eq!(fold("เเม่"), "แม่");
        assert_eq!(fold("คํา"), "คำ");
        assert_eq!(fold("นํ้า"), "น้ำ");
        assert_eq!(fold("น้ํา"), "น้ำ");
        assert_eq!(fold("น้ำ"), "น้ำ");
        assert_eq!(fold("ป้า มา า"), "ป้า มา า");
        assert_eq!(fold("เก เ เ"), "เก เ เ");
    }

    #[test]
    fn case_space_and_invisible_characters_do_not_matter() {
        assert_eq!(fold(" \tMoon  \n RIVER "), "moon river");
        assert_eq!(fold("รัก\u{200B}เธอ\u{FEFF}\u{0}"), "รักเธอ");
        assert_eq!(fold("ÉTÉ"), "été");
        assert_eq!(fold(" \u{200B} "), "");
    }

    #[test]
    fn a_song_is_there_once_whatever_became_of_it() {
        let mut index = index(&[("One", "", "")]);
        let path = Path::new("0");
        assert!(!index.set_available(path, true));
        assert!(index.set_available(path, false));
        assert!(!index.song(path).unwrap().is_available);

        let skipped = Scanned {
            content: Content::Skipped("broken".to_owned()),
            ..scanned("0", "", "", "")
        };
        index.put(skipped);
        index.sort();
        assert!(titles(&index, "").is_empty());
        assert_eq!(index.skipped().collect::<Vec<_>>(), [(path, "broken")]);

        index.put(scanned("0", "Two", "", ""));
        index.sort();
        assert_eq!(titles(&index, ""), ["Two"]);
        assert_eq!(index.skipped().count(), 0);
        index.remove(path);
        assert_eq!(index.song(path), None);
    }

    /// N-2 in the SRS. Only a release build says something about the time:
    /// `cargo test --release -p qaraoke-library -- --ignored --nocapture ten_thousand`
    #[test]
    #[ignore = "measures time in a release build"]
    fn ten_thousand_songs_are_searched_in_50_ms() {
        use std::time::{Duration, Instant};

        let words = [
            "รัก",
            "เธอ",
            "ดวงจันทร์",
            "น้ำตา",
            "Moon",
            "River",
            "คิดถึง",
            "ฝน",
        ];
        let word = |number: usize| words[number % words.len()];
        let mut index = Index::default();
        for n in 0..10_000 {
            let title = format!("{}{} {} {n}", word(n), word(n / 8), word(n / 64));
            let artist = format!("นักร้อง {} {}", word(n / 7), n % 500);
            index.put(scanned(
                &format!("/songs/{n}.kar"),
                &title,
                &artist,
                &n.to_string(),
            ));
        }
        // The most work there can be: each of them was sung, and is a favourite.
        let mut taste = Taste::default();
        for n in 0..10_000 {
            let path = PathBuf::from(format!("/songs/{}.kar", n * 7 % 10_000));
            taste.toggle_favourite(&path);
            taste.add(&path);
        }
        let start = Instant::now();
        index.sort();
        println!("sort: {:?}", start.elapsed());
        for text in ["", "ร", "m", "รัก", "น้ำตา moon", "ไม่มีเพลงนี้", "9999"]
        {
            for list in SongList::ALL {
                let start = Instant::now();
                let count = index.search(list, &taste, text).len();
                let time = start.elapsed();
                println!("{text:?} in {list:?}: {count} songs in {time:?}");
                assert!(time < Duration::from_millis(50));
            }
        }
    }
}
