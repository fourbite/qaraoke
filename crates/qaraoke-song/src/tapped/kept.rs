//! Keeps the work on a file apart for each music that was in it.

use std::time::Duration;

/// Between the works. The saved form of [`TappedLyrics`](super::TappedLyrics) has neither of these two characters.
const NEXT: char = '\u{1C}';
/// Between the length of the music and the work on it.
const SEPARATOR: char = '\u{1D}';

/// The work on the music files that were under one path, one after the other. The length of the music tells them apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptWork {
    /// Each with the length in milliseconds. What was changed last is at the end, and none is empty.
    works: Vec<(u64, String)>,
}

impl KeptWork {
    /// Reads what [`to_text`](Self::to_text) gave. Work without a length is from before that was kept, or is damaged. It
    /// counts as work on the music that is there now, because nobody can know better.
    pub fn read(text: &str, music: Duration) -> Self {
        let works = text.split(NEXT).map(|work| {
            let (length, work) = work.split_once(SEPARATOR).unwrap_or(("", work));
            (length.parse().unwrap_or(millis(music)), work.to_owned())
        });
        Self {
            works: works.filter(|(_, work)| !work.is_empty()).collect(),
        }
    }

    /// All of it as one text, which is empty when there is no work.
    pub fn to_text(&self) -> String {
        let works = self.works.iter();
        let works = works.map(|(length, work)| format!("{length}{SEPARATOR}{work}"));
        works.collect::<Vec<_>>().join(&NEXT.to_string())
    }

    /// The work on music of this length.
    pub fn of(&self, music: Duration) -> Option<&str> {
        let mut works = self.works.iter();
        let own = works.find(|(length, _)| *length == millis(music));
        own.map(|(_, work)| work.as_str())
    }

    /// The work that was changed last, on any music.
    pub fn latest(&self) -> Option<&str> {
        self.works.last().map(|(_, work)| work.as_str())
    }

    /// Keeps this in the place of the work on music of the same length. Work on other music stays. Empty work goes away.
    pub fn put(&mut self, music: Duration, work: &str) {
        self.works.retain(|(length, _)| *length != millis(music));
        if !work.is_empty() {
            self.works.push((millis(music), work.to_owned()));
        }
    }
}

fn millis(length: Duration) -> u64 {
    // No music is longer than a day.
    length.as_millis().try_into().unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIND: Duration = Duration::from_millis(60_000);
    const RAIN: Duration = Duration::from_millis(61_000);
    const OLD: &str = "la \u{1F}la\u{1E}1000,2000-2500";

    #[test]
    fn each_music_has_its_own_work() {
        let mut kept = KeptWork::read("", WIND);
        assert_eq!((kept.of(WIND), kept.latest()), (None, None));
        kept.put(WIND, OLD);
        kept.put(RAIN, "oh");
        kept = KeptWork::read(&kept.to_text(), RAIN);
        assert_eq!((kept.of(WIND), kept.of(RAIN)), (Some(OLD), Some("oh")));
        assert_eq!(kept.of(WIND + Duration::from_millis(1)), None);
        assert_eq!(kept.latest(), Some("oh"));

        kept.put(WIND, "la");
        assert_eq!((kept.of(WIND), kept.of(RAIN)), (Some("la"), Some("oh")));
        assert_eq!(kept.latest(), Some("la"));
        kept.put(WIND, "");
        assert_eq!((kept.of(WIND), kept.latest()), (None, Some("oh")));
        kept.put(RAIN, "");
        assert_eq!(kept.to_text(), "");
    }

    /// Until 0.4 was finished, the length was not there.
    #[test]
    fn work_without_a_length_belongs_to_the_music_that_is_there() {
        let kept = KeptWork::read(OLD, WIND);
        assert_eq!(kept.of(WIND), Some(OLD));
        let kept = KeptWork::read(&kept.to_text(), RAIN);
        assert_eq!((kept.of(RAIN), kept.latest()), (None, Some(OLD)));
    }

    #[test]
    fn a_damaged_length_loses_no_work() {
        for length in ["", "-1", "1.5", "99999999999999999999999"] {
            let text = format!("{length}\u{1D}{OLD}\u{1C}\u{1C}61000\u{1D}oh\u{1C}5\u{1D}");
            let kept = KeptWork::read(&text, WIND);
            assert_eq!((kept.of(WIND), kept.of(RAIN)), (Some(OLD), Some("oh")));
            assert_eq!(kept.latest(), Some("oh"), "{length}");
        }
    }

    #[test]
    fn a_part_of_a_millisecond_makes_no_other_music() {
        let length = WIND + Duration::from_micros(300);
        let mut kept = KeptWork::read("", length);
        kept.put(length, OLD);
        assert_eq!(
            KeptWork::read(&kept.to_text(), length).of(length),
            Some(OLD)
        );
    }
}
