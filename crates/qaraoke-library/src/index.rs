//! The songs in memory, and the search through them.

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    lyrics::Lyrics,
    scan::had_helper,
    song::Song,
    store::{Content, Scanned},
    taste::{Now, SongList, Taste},
};

const KO_KAI: char = '\u{0E01}';
const HO_NOKHUK: char = '\u{0E2E}';
const NIKHAHIT: char = '\u{0E4D}';
const SARA_AA: char = '\u{0E32}';
const SARA_AM: char = '\u{0E33}';
const SARA_E: char = '\u{0E40}';
const SARA_AE: char = '\u{0E41}';
const SARA_AI_MAIMALAI: char = '\u{0E44}';

/// In how many songs of a list to look for a line to guess, at most. The thread that draws waits for it.
const MOST_LOOKS: usize = 50;

#[derive(Default)]
pub(crate) struct Index {
    songs: HashMap<PathBuf, Arc<Entry>>,
    /// By title. Behind the songs until [`Index::sort`].
    order: Songs,
    skipped: BTreeMap<PathBuf, Skipped>,
}

struct Skipped {
    reason: String,
    /// Out of reach, one that needed a helper is not listed: its helper may be gone. One on a drive that is away is.
    had_helper: bool,
    is_available: bool,
}

/// All songs as they were at one moment, for a search on another thread. A copy costs nothing.
#[derive(Clone, Default)]
pub struct Songs(Arc<Vec<Arc<Entry>>>);

impl Songs {
    /// The songs with every word of the text that can be sung, in the order of [`Library::search`], and not
    /// more than `most`.
    ///
    /// [`Library::search`]: crate::Library::search
    pub fn search(&self, text: &str, most: usize) -> Vec<Arc<Song>> {
        let entries = self.0.iter().map(Arc::as_ref);
        let mut songs = search(entries.filter(|entry| entry.song.is_available), text);
        songs.truncate(most);
        songs
    }
}

/// A song with its texts as [`fold`] gives them.
#[derive(Clone)]
struct Entry {
    song: Arc<Song>,
    /// The title as [`order_key`] gives it.
    order: String,
    title: String,
    artist: String,
    code: String,
    lyrics: Arc<Lyrics>,
}

impl Entry {
    fn new(song: Song, lyrics: String) -> Self {
        let fold = |text: &Option<String>| fold(text.as_deref().unwrap_or_default());
        let title = self::fold(&song.title);
        Self {
            order: order_key(&title),
            title,
            artist: fold(&song.artist),
            code: fold(&song.code),
            lyrics: Arc::new(Lyrics::new(lyrics)),
            song: Arc::new(song),
        }
    }

    /// Titles with the same key differ in their marks, and one without a mark goes first.
    fn place(&self) -> (&str, &str, &Path) {
        (&self.order, &self.title, &self.song.path)
    }

    fn has(&self, word: &str) -> bool {
        [&self.title, &self.artist, &self.code]
            .iter()
            .any(|text| text.contains(word))
    }

    fn lines_to_guess(&self) -> impl Iterator<Item = &str> {
        #[cfg(test)]
        tests::LOOKS.set(tests::LOOKS.get() + 1);
        self.lyrics.lines_to_guess(&self.title)
    }

    /// The words that only the lyrics can have.
    fn missing<'a>(&self, words: &[&'a str]) -> Vec<&'a str> {
        let words = words.iter().copied();
        words.filter(|word| !self.has(word)).collect()
    }

    /// Which group of the results the song belongs to, or `None` when it is no result.
    fn rank(&self, text: &str, words: &[&str]) -> Option<usize> {
        let missing = self.missing(words);
        if missing.is_empty() {
            Some(if self.code == text {
                0
            } else if self.title.starts_with(text) {
                1
            } else {
                2
            })
        } else if !missing.iter().all(|word| self.lyrics.has(word)) {
            None
        } else if self.lyrics.has_line_with(&missing) {
            Some(3)
        } else {
            Some(4)
        }
    }
}

impl Index {
    pub fn put(&mut self, scanned: Scanned) {
        self.remove(&scanned.path);
        let path = scanned.path.clone();
        match scanned.content {
            Content::Song(details) => {
                let song = Song {
                    path: scanned.path,
                    title: details.title,
                    artist: details.artist,
                    code: details.code,
                    is_available: scanned.is_available,
                };
                let entry = Entry::new(song, details.lyrics);
                self.songs.insert(path, Arc::new(entry));
            }
            Content::Skipped(reason) => {
                let skipped = Skipped {
                    reason,
                    had_helper: had_helper(&scanned.fingerprint),
                    is_available: scanned.is_available,
                };
                self.skipped.insert(path, skipped);
            }
        }
    }

    /// Gives whether there was something to remove.
    pub fn remove_all(&mut self, paths: &[PathBuf]) -> bool {
        paths.iter().for_each(|path| self.remove(path));
        !paths.is_empty()
    }

    fn remove(&mut self, path: &Path) {
        self.songs.remove(path);
        self.skipped.remove(path);
    }

    /// Gives whether that is a change.
    pub fn set_available(&mut self, path: &Path, is_available: bool) -> bool {
        if let Some(skipped) = self.skipped.get_mut(path) {
            return std::mem::replace(&mut skipped.is_available, is_available) != is_available;
        }
        let entry = self.songs.get_mut(path);
        let Some(entry) = entry.filter(|entry| entry.song.is_available != is_available) else {
            return false;
        };
        let song = Song {
            is_available,
            ..Song::clone(&entry.song)
        };
        *entry = Arc::new(Entry {
            song: Arc::new(song),
            ..Entry::clone(entry)
        });
        true
    }

    /// Makes the search show the changes. Apart from them, as it is slow for one song at a time.
    pub fn sort(&mut self) {
        let mut order: Vec<_> = self.songs.values().cloned().collect();
        order.sort_by(|a, b| a.place().cmp(&b.place()));
        self.order = Songs(Arc::new(order));
    }

    pub fn all(&self) -> &Songs {
        &self.order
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
        let here = skipped.filter(|(_, skipped)| skipped.is_available || !skipped.had_helper);
        here.map(|(path, skipped)| (path.as_path(), skipped.reason.as_str()))
    }

    /// The songs of a list that have every word of the text. The one with this code goes first, then
    /// titles that start with it, then the rest, and last the ones that need their lyrics: first those with
    /// one line for all that is missing. Each group is in the order of the list.
    pub fn search(&self, list: SongList, taste: &Taste, text: &str, now: Now) -> Vec<Arc<Song>> {
        search(self.listed(list, taste, now).into_iter(), text)
    }

    /// The line of a song that has the most of the words that its title, artist and code do not have.
    /// `None` when they have all, or when the song is no result.
    pub fn lyric_line(&self, path: &Path, text: &str) -> Option<&str> {
        let entry = self.songs.get(path)?;
        let text = fold(text);
        let words: Vec<_> = text.split_terminator(' ').collect();
        let missing = Some(entry.missing(&words)).filter(|words| !words.is_empty())?;
        entry.lyrics.best_line(&missing)
    }

    /// In turns from the songs that were never sung and those that were not sung for long.
    pub fn suggestion(&self, taste: &Taste, number: usize, now: Now) -> Option<Arc<Song>> {
        let lists = [SongList::Never, SongList::LongAgo];
        let lists = lists.map(|list| self.available(list, taste, now));
        let (songs, number) = in_turns(lists, number);
        let place = number.checked_rem(songs.len())?;
        Some(songs[place].song.clone())
    }

    /// A song with one of its lines that somebody can guess it by, in the same turns. When every song was sung
    /// lately, it is one of all of them. A song that comes again has its next line. `None` also when a large
    /// library has no such line in the songs it looks at.
    pub fn puzzle(&self, taste: &Taste, number: usize, now: Now) -> Option<(Arc<Song>, &str)> {
        let to_guess = |list| {
            let mut songs = self.available(list, taste, now);
            // In a small list each song has as many turns as the others. A large one has no time for that.
            if songs.len() <= MOST_LOOKS {
                songs.retain(|entry| entry.lines_to_guess().next().is_some());
            }
            songs
        };
        let mut lists = [SongList::Never, SongList::LongAgo].map(to_guess);
        if lists.iter().all(Vec::is_empty) {
            lists[0] = to_guess(SongList::All);
        }
        let (songs, number) = in_turns(lists, number);
        // Not the next song: it has the next turn, and would be there twice in a row.
        let far = songs.len().div_ceil(MOST_LOOKS).max(1);
        let mut looks = (number..number + songs.len()).step_by(far).enumerate();
        looks.find_map(|(look, place)| {
            let entry = songs[place % songs.len()];
            let lines: Vec<_> = entry.lines_to_guess().collect();
            // Another line than in the song's own turn, which comes soon.
            let line = (number / songs.len() + look).checked_rem(lines.len())?;
            Some((entry.song.clone(), lines[line]))
        })
    }

    /// The songs of a list that can be sung now.
    fn available(&self, list: SongList, taste: &Taste, now: Now) -> Vec<&Entry> {
        let mut songs = self.listed(list, taste, now);
        songs.retain(|entry| entry.song.is_available);
        songs
    }

    fn listed(&self, list: SongList, taste: &Taste, now: Now) -> Vec<&Entry> {
        let by_title = self.order.0.iter().map(Arc::as_ref);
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
            SongList::Never => mixed(now, by_title, |path| taste.was_never_sung(path)),
            SongList::LongAgo => mixed(now, by_title, |path| taste.was_sung_long_ago(path, now)),
        }
    }
}

fn search<'a>(listed: impl Iterator<Item = &'a Entry>, text: &str) -> Vec<Arc<Song>> {
    let text = fold(text);
    if text.is_empty() {
        return listed.map(|entry| entry.song.clone()).collect();
    }
    let words: Vec<_> = text.split(' ').collect();
    let mut ranks = [const { Vec::new() }; 5];
    for entry in listed {
        if let Some(rank) = entry.rank(&text, &words) {
            ranks[rank].push(entry.song.clone());
        }
    }
    ranks.concat()
}

/// The list whose turn it is, and which of its turns this is. An empty list has none.
fn in_turns<T>([first, second]: [Vec<T>; 2], number: usize) -> (Vec<T>, usize) {
    match (first.is_empty(), second.is_empty()) {
        (false, false) if number.is_multiple_of(2) => (first, number / 2),
        (false, false) => (second, number / 2),
        (true, _) => (second, number),
        (_, true) => (first, number),
    }
}

/// Some of the songs, in the order of the day.
fn mixed<'a>(
    now: Now,
    songs: impl Iterator<Item = &'a Entry>,
    is_in: impl Fn(&Path) -> bool,
) -> Vec<&'a Entry> {
    let mut songs: Vec<_> = songs.filter(|entry| is_in(&entry.song.path)).collect();
    songs.sort_by_cached_key(|entry| now.place(&entry.song.path));
    songs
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

/// What decides the place of a [`fold`]ed title, as in a Thai dictionary: a vowel that is written before its
/// consonant counts behind it, and the marks do not count. Unicode has everything else in that order.
fn order_key(folded: &str) -> String {
    let mut key = String::with_capacity(folded.len());
    let mut letters = folded.chars().filter(|c| !is_mark(*c)).peekable();
    while let Some(c) = letters.next() {
        if (SARA_E..=SARA_AI_MAIMALAI).contains(&c) {
            key.extend(letters.next_if(|next| (KO_KAI..=HO_NOKHUK).contains(next)));
        }
        key.push(c);
    }
    key
}

/// From ็ over the tone marks and ์ to ๎.
fn is_mark(c: char) -> bool {
    ('\u{0E47}'..='\u{0E4E}').contains(&c)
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
    use std::cell::Cell;

    use super::*;
    use crate::{song::SongDetails, taste::LONG_AGO};

    thread_local! {
        /// At how many songs this test looked for a line to guess.
        pub static LOOKS: Cell<usize> = const { Cell::new(0) };
    }

    const NOW: Now = Now { seconds: 0, day: 0 };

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
                lyrics: String::new(),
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
        let songs = index.search(SongList::All, &Taste::default(), text, NOW);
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
    fn a_copy_finds_the_songs_that_can_be_sung_as_they_were() {
        let mut index = index(&[("Moon", "", ""), ("Star", "", ""), ("Sun", "Moon", "")]);
        index.set_available(Path::new("1"), false);
        index.sort();
        let copy = index.all().clone();
        index.remove(Path::new("0"));
        index.sort();
        let titles = |songs: &Songs, text, most| {
            let found = songs.search(text, most);
            let titles = found.iter().map(|song| song.title.clone());
            titles.collect::<Vec<_>>()
        };
        assert_eq!(titles(&copy, "", 9), ["Moon", "Sun"]);
        assert_eq!(titles(&copy, "moon", 9), ["Moon", "Sun"]);
        assert_eq!(titles(&copy, "moon", 1), ["Moon"]);
        assert!(titles(&copy, "star", 9).is_empty());
        assert_eq!(titles(index.all(), "", 9), ["Sun"]);
    }

    #[test]
    fn the_same_title_keeps_its_order() {
        let mut index = Index::default();
        for path in ["b", "a", "c"] {
            index.put(scanned(path, "Same", "", ""));
        }
        index.sort();
        let songs = index.search(SongList::All, &Taste::default(), "", NOW);
        let paths: Vec<_> = songs.iter().map(|s| s.path.clone()).collect();
        assert_eq!(paths, ["a", "b", "c"].map(PathBuf::from));
    }

    #[test]
    fn without_a_text_a_code_changes_nothing() {
        let index = index(&[("B", "", ""), ("A", "", "7"), ("C", "", "")]);
        assert_eq!(titles(&index, ""), ["A", "B", "C"]);
    }

    #[test]
    fn thai_titles_are_in_the_order_of_the_dictionary() {
        for expected in [
            &[
                "12 ราตรี",
                "Moon River",
                "Zebra",
                "ก๋วยเตี๋ยวชามโต",
                "ไก่ย่าง",
                "ฝากแมวไว้",
                "แมวส้ม",
                "ร้องดัง ๆ",
                "เสียงแมว",
                "ฮัมเพลง",
            ][..],
            // The vowels behind one consonant.
            &["มา", "มือ", "เมฆ", "แมว", "โมง", "ใหม่", "ไหม"],
            // The marks decide only when nothing else does.
            &["กา", "ก่า", "ก้า", "กาง", "ก่าง", "การ", "การ์", "การ์ด", "การะ"],
            &["เกง", "เก็ง", "เก่ง", "เก้ง", "เก๋ง", "เกม"],
            // Nothing to stand behind.
            &["ก", "เ", "เ เ", "ไ1"],
        ] {
            let songs: Vec<_> = expected
                .iter()
                .rev()
                .map(|title| (*title, "", ""))
                .collect();
            assert_eq!(titles(&index(&songs), ""), expected);
        }
    }

    #[test]
    fn each_group_of_the_results_is_in_the_order_of_the_dictionary() {
        let index = index(&[
            ("ฮัมแมว", "", ""),
            ("แมวส้ม", "", ""),
            ("เสียงแมว", "", ""),
            ("แมวเก่า", "", ""),
            ("ฝากแมวไว้", "", ""),
            ("ไก่", "", "แมว"),
            ("แมงมุม", "", ""),
        ]);
        let expected = ["ไก่", "แมวเก่า", "แมวส้ม", "ฝากแมวไว้", "เสียงแมว", "ฮัมแมว"];
        assert_eq!(titles(&index, "แมว"), expected);
        // What is typed is still compared as it is written.
        assert_eq!(titles(&index, "แม").len(), 7);
        assert!(titles(&index, "มแว").is_empty());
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
            taste.add(Path::new(path), 0);
        }
        let listed = |list, text| {
            let songs = index.search(list, &taste, text, NOW);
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

    /// Songs with a title, a singer and lyrics.
    fn with_lyrics(songs: &[(&str, &str, &str)]) -> Index {
        let mut index = Index::default();
        for (number, (title, artist, lyrics)) in songs.iter().enumerate() {
            let mut song = scanned(&number.to_string(), title, artist, "");
            if let Content::Song(details) = &mut song.content {
                details.lyrics = (*lyrics).to_owned();
            }
            index.put(song);
        }
        index.sort();
        index
    }

    #[test]
    fn finds_words_anywhere_in_the_lyrics() {
        let index = with_lyrics(&[
            ("One", "", "Twinkle twinkle\nLittle  STAR"),
            ("สอง", "มาลี", "คืนนี้ฟ้าสวย\nเดินไปด้วยกันที่ริมนํ้า"),
        ]);
        for (text, expected) in [
            ("little star", "One"),
            ("STAR twinkle", "One"),
            ("inkle", "One"),
            ("ริมน้ำ", "สอง"),
            ("ด้วยกัน", "สอง"),
            ("ฟ้าสวย ริมน้ำ", "สอง"),
            // Some of the words can be in the title or be the singer.
            ("one star", "One"),
            ("มาลี ฟ้า", "สอง"),
        ] {
            assert_eq!(titles(&index, text), [expected], "{text}");
        }
        assert!(titles(&index, "star ฟ้า").is_empty());
        // The end of one line and the start of the next make no word.
        assert!(titles(&index, "twinklelittle").is_empty());
    }

    #[test]
    fn a_song_found_by_its_lyrics_goes_behind_the_others() {
        let index = with_lyrics(&[
            ("A", "", "the moon\nis up"),
            ("B", "", "moon is down"),
            ("Full Moon is", "", ""),
            ("C", "Moon Is", ""),
            ("Moon Is Up", "", "moon is up"),
        ]);
        // One line with all of the words goes before words here and there.
        let expected = ["Moon Is Up", "C", "Full Moon is", "B", "A"];
        assert_eq!(titles(&index, "moon is"), expected);
    }

    #[test]
    fn the_line_with_most_of_the_words_is_shown() {
        let index = with_lyrics(&[(
            "Night",
            "Malee",
            "Moon\nThe MOON  is up\nมองดวงจันทร์ในนํ้า\nmoon is",
        )]);
        let line = |text| index.lyric_line(Path::new("0"), text);
        assert_eq!(line("moon"), Some("Moon"));
        assert_eq!(line("moon is"), Some("The MOON  is up"));
        assert_eq!(line("up moon จันทร์"), Some("The MOON  is up"));
        assert_eq!(line("ในน้ำ"), Some("มองดวงจันทร์ในนํ้า"));
        // Only what the title and the singer do not have.
        assert_eq!(line("night malee is"), Some("The MOON  is up"));
        for text in ["night", "malee", "", " ", "sun", "moon sun"] {
            assert_eq!(line(text), None, "{text}");
        }
        assert_eq!(index.lyric_line(Path::new("1"), "moon"), None);
    }

    #[test]
    fn the_lyrics_stay_when_a_song_is_away() {
        let mut index = with_lyrics(&[("One", "", "little star")]);
        assert!(index.set_available(Path::new("0"), false));
        index.sort();
        assert_eq!(titles(&index, "star"), ["One"]);
    }

    fn twenty_songs() -> Index {
        let titles: Vec<_> = (10..30).map(|number| number.to_string()).collect();
        let songs: Vec<_> = titles
            .iter()
            .map(|title| (title.as_str(), "", ""))
            .collect();
        index(&songs)
    }

    #[test]
    fn a_list_to_choose_from_has_another_order_each_day() {
        let mut index = twenty_songs();
        let taste = Taste::default();
        let on = |index: &Index, day| {
            let songs = index.search(SongList::Never, &taste, "", Now { seconds: 0, day });
            songs.iter().map(|s| s.title.clone()).collect::<Vec<_>>()
        };
        let today = on(&index, 1);
        assert_ne!(today, on(&index, 2));
        assert_eq!(today, on(&index, 1));
        let mut sorted = today.clone();
        sorted.sort();
        assert_eq!(sorted, titles(&index, ""));
        assert_ne!(sorted, today);
        // One that goes leaves the others in their order.
        index.remove(Path::new("3"));
        index.sort();
        let left: Vec<_> = today.into_iter().filter(|title| title != "13").collect();
        assert_eq!(on(&index, 1), left);
    }

    #[test]
    fn suggestions_come_in_turns_from_the_two_lists() {
        let index = twenty_songs();
        let suggest = |taste: &Taste, number, now| {
            let song = index.suggestion(taste, number, now);
            song.map(|song| song.path.to_str().unwrap().parse::<usize>().unwrap())
        };
        let mut taste = Taste::default();
        for number in 0..3 {
            taste.add(Path::new(&number.to_string()), 0);
        }
        // Nothing was sung long ago yet, so all of them are new.
        let all: Vec<_> = (0..17).map(|n| suggest(&taste, n, NOW).unwrap()).collect();
        let mut sorted = all.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (3..20).collect::<Vec<_>>());
        assert_eq!(suggest(&taste, 17, NOW), Some(all[0]));

        let later = Now {
            seconds: LONG_AGO,
            ..NOW
        };
        let [never, old] = [SongList::Never, SongList::LongAgo].map(|list| {
            let songs = index.search(list, &taste, "", later);
            let number = |song: &Arc<Song>| song.path.to_str().unwrap().parse().unwrap();
            songs.iter().map(number).collect::<Vec<usize>>()
        });
        assert!(never.len() == 17 && old.len() == 3);
        // Each list in its own order, and the short one again when it is over.
        let all: Vec<_> = (0..8).map(|n| suggest(&taste, n, later).unwrap()).collect();
        let expected = [
            never[0], old[0], never[1], old[1], never[2], old[2], never[3], old[0],
        ];
        assert_eq!(all, expected);

        // Every song was sung.
        for number in 3..20 {
            taste.add(Path::new(&number.to_string()), LONG_AGO);
        }
        assert_eq!(suggest(&taste, 0, NOW), None);
        assert!(suggest(&taste, 0, later).unwrap() < 3);
        assert_ne!(suggest(&taste, 0, later), suggest(&taste, 1, later));
    }

    #[test]
    fn songs_to_guess_come_in_turns_and_each_time_with_another_line() {
        let index = with_lyrics(&[
            ("Zero", "", "a b c d\ne f g h"),
            ("One", "", "too short\na line about one day"),
            ("Two", "", "i j k l"),
            ("Three", "", "m n o p"),
            ("Four", "", ""),
        ]);
        let mut taste = Taste::default();
        taste.add(Path::new("3"), 0);
        let guess = |taste: &Taste, number, now| {
            let (song, line) = index.puzzle(taste, number, now)?;
            Some((song.title.clone(), line.to_owned()))
        };
        // The one that was sung, and those without a good line, are never there.
        let all: Vec<_> = (0..6).map(|n| guess(&taste, n, NOW).unwrap()).collect();
        let lines_of = |title: &str| {
            let lines = all.iter().filter(|(one, _)| one == title);
            lines.map(|(_, line)| line.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(lines_of("Zero"), ["a b c d", "e f g h", "a b c d"]);
        assert_eq!(lines_of("Two"), ["i j k l"; 3]);

        let later = Now {
            seconds: LONG_AGO,
            ..NOW
        };
        assert_eq!(guess(&taste, 1, later).unwrap().0, "Three");

        // Nothing is left to suggest, and people can still guess.
        for path in ["0", "1", "2", "4"] {
            taste.add(Path::new(path), LONG_AGO);
        }
        taste.add(Path::new("3"), LONG_AGO);
        assert!(index.suggestion(&taste, 0, later).is_none());
        let titles = (0..3).map(|n| guess(&taste, n, later).unwrap().0);
        let mut titles: Vec<_> = titles.collect();
        titles.sort();
        assert_eq!(titles, ["Three", "Two", "Zero"]);
    }

    /// Songs with these lyrics in turns.
    fn many_songs(count: usize, lyrics: &[&str]) -> Index {
        let titles: Vec<_> = (0..count).map(|number| format!("Song {number}")).collect();
        let songs = titles.iter().zip(lyrics.iter().cycle());
        let songs: Vec<_> = songs
            .map(|(title, text)| (title.as_str(), "", *text))
            .collect();
        with_lyrics(&songs)
    }

    /// The puzzle, and how many songs were looked at for it.
    fn guess(index: &Index, number: usize) -> (Option<(PathBuf, String)>, usize) {
        LOOKS.set(0);
        let puzzle = index.puzzle(&Taste::default(), number, NOW);
        let puzzle = puzzle.map(|(song, line)| (song.path.clone(), line.to_owned()));
        (puzzle, LOOKS.get())
    }

    #[test]
    fn in_a_large_library_one_look_is_enough_for_a_song_to_guess() {
        let index = many_songs(1000, &["a b c d\ne f g h"]);
        for number in [0, 1, 999, 1000] {
            let (puzzle, looks) = guess(&index, number);
            assert_eq!(looks, 1);
            // The song whose turn it is.
            let song = index.suggestion(&Taste::default(), number, NOW).unwrap();
            let line = ["a b c d", "e f g h"][number / 1000];
            assert_eq!(puzzle, Some((song.path.clone(), line.to_owned())));
        }
    }

    #[test]
    fn the_search_for_a_song_to_guess_ends() {
        for count in [MOST_LOOKS, MOST_LOOKS + 1, 1000] {
            let index = many_songs(count, &["too short"]);
            let (puzzle, looks) = guess(&index, 0);
            assert_eq!(puzzle, None);
            // A small library is looked through as a list of its own, and as all songs.
            assert!((1..=2 * MOST_LOOKS).contains(&looks), "{looks} of {count}");
        }
        assert_eq!(guess(&many_songs(1000, &["too short"]), 0).1, MOST_LOOKS);
    }

    #[test]
    fn songs_without_a_good_line_do_not_make_another_one_come_twice_in_a_row() {
        for count in [MOST_LOOKS, MOST_LOOKS + 1, 1000] {
            let index = many_songs(count, &["a b c d\ne f g h", "too short", ""]);
            let songs: Vec<_> = (0..count).map(|n| guess(&index, n).0.unwrap().0).collect();
            assert!(songs.windows(2).all(|two| two[0] != two[1]), "{count}");
        }
    }

    #[test]
    fn a_song_that_steps_in_for_another_has_another_line() {
        let index = many_songs(1000, &["a b c d\ne f g h", "too short"]);
        // How far the next look is from the one before.
        let far = 1000 / MOST_LOOKS;
        let stepped_in = (0..1000 - far).filter_map(|number| {
            let (first, looks) = guess(&index, number);
            let (own, _) = guess(&index, number + far);
            (looks == 2).then_some((first.unwrap(), own.unwrap()))
        });
        let pairs: Vec<_> = stepped_in.collect();
        assert!(!pairs.is_empty());
        for ((song, line), (own_song, own_line)) in pairs {
            assert_eq!(song, own_song);
            assert_ne!(line, own_line);
        }
    }

    #[test]
    fn without_a_good_line_or_its_file_no_song_is_to_guess() {
        let mut index = with_lyrics(&[("One", "", "too short"), ("Two", "", "a b c d")]);
        let taste = Taste::default();
        assert!(index.puzzle(&taste, 0, NOW).is_some());
        index.set_available(Path::new("1"), false);
        index.sort();
        assert!(index.puzzle(&taste, 0, NOW).is_none());
        assert!(index.suggestion(&taste, 0, NOW).is_some());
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
            fingerprint: "by a\t".to_owned(),
            content: Content::Skipped("broken".to_owned()),
            ..scanned("0", "", "", "")
        };
        index.put(skipped);
        index.sort();
        assert!(titles(&index, "").is_empty());
        assert_eq!(index.skipped().collect::<Vec<_>>(), [(path, "broken")]);
        assert!(!index.set_available(path, true));
        assert!(index.set_available(path, false));
        assert_eq!(index.skipped().count(), 0);
        assert!(index.set_available(path, true));
        assert_eq!(index.skipped().count(), 1);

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
            let path = format!("/songs/{n}.kar");
            let mut song = scanned(&path, &title, &artist, &n.to_string());
            if let Content::Song(details) = &mut song.content {
                // 40 lines of 25 to 30 letters, as in a real song.
                let line = |line: usize| {
                    let words = (0..6).map(|at| word((n + line * 5) >> at));
                    words.collect::<Vec<_>>().join(["", " "][line % 2])
                };
                details.lyrics = (0..40).map(line).collect::<Vec<_>>().join("\n");
            }
            index.put(song);
        }
        // The most work there can be: each of them was sung long ago or never, and is a favourite.
        let now = Now {
            seconds: LONG_AGO,
            day: 1,
        };
        let mut taste = Taste::default();
        for n in 0..5000 {
            let path = PathBuf::from(format!("/songs/{}.kar", n * 7 % 5000));
            taste.toggle_favourite(&path);
            taste.add(&path, 0);
        }
        let start = Instant::now();
        index.sort();
        println!("sort: {:?}", start.elapsed());
        for text in [
            "",
            "ร",
            "m",
            "รัก",
            "น้ำตา moon",
            "ไม่มีเพลงนี้",
            "9999",
            "river ฝน คิดถึง ดวงจันทร์ รัก",
            "คิดถึงน้ำตาฝนรัก",
        ] {
            for list in SongList::ALL {
                let start = Instant::now();
                let count = index.search(list, &taste, text, now).len();
                let time = start.elapsed();
                println!("{text:?} in {list:?}: {count} songs in {time:?}");
                assert!(time < Duration::from_millis(50));
            }
        }
    }

    /// Runs with the thread that draws. Only a release build says something about the time:
    /// `cargo test --release -p qaraoke-library -- --ignored --nocapture ten_thousand`
    #[test]
    #[ignore = "measures time in a release build"]
    fn a_song_to_guess_is_found_among_ten_thousand_in_10_ms() {
        use std::time::{Duration, Instant};

        let good = format!("a line about one day{}", "\nla la la".repeat(40));
        let short = ["la la la"; 60].join("\n");
        for (name, lyrics) in [("good line first", good), ("no good line", short)] {
            let index = many_songs(10_000, &[&lyrics]);
            let time = |number| {
                let start = Instant::now();
                let is_there = index.puzzle(&Taste::default(), number, NOW).is_some();
                assert_eq!(is_there, name == "good line first");
                start.elapsed()
            };
            let times: Vec<_> = (0..20).map(time).collect();
            let [least, most] = [times.iter().min(), times.iter().max()].map(Option::unwrap);
            println!("{name}: {least:?} to {most:?}");
            assert!(*most < Duration::from_millis(10));
        }
    }
}
