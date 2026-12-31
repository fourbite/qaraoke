//! Gives each piece of the lyrics its time, one tap after the other while the song plays.

use std::{rc::Rc, time::Duration};

use crate::SplitLyrics;

mod kept;
mod lines;

pub use kept::KeptWork;

/// Two pieces are tapped at least this far from each other. With the same tick they would be one in a `.kar` file, and
/// hardly any file has ticks that are longer than this.
const APART: Duration = Duration::from_millis(50);
/// How far a piece moves in one step.
const STEP: Duration = Duration::from_millis(50);
/// A key that was down for less was only tapped, and says nothing about how long the piece is held.
const HELD: Duration = Duration::from_millis(300);
/// How much of the song is heard before the next piece, so that somebody can find their way in.
const LEAD: Duration = Duration::from_secs(3);
/// Between the words and the times in the saved form. Neither has control characters like this one.
const SEPARATOR: char = '\u{1E}';

/// When a piece is sung, in whole milliseconds from the start of the song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tap {
    pub start: Duration,
    /// When it ends, for one that was held. Never after the start of the next one. Without it, the piece lasts until
    /// the next one.
    pub end: Option<Duration>,
}

/// A line and a piece in it. After the last piece, the line is one that does not exist.
type Place = (usize, usize);

/// Lyrics in pieces, and the times that somebody has tapped for them so far.
///
/// The times always grow from one piece to the next, whatever is tapped, and by 50 ms at least unless they come from
/// a file. Every change can be undone.
#[derive(Clone, Debug)]
pub struct TappedLyrics {
    now: State,
    /// What was there before each change, the last one at the end.
    before: Vec<State>,
    /// The piece whose key is still down.
    held: Option<Place>,
}

/// The lines that a change leaves alone are shared with the state before it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    words: Rc<SplitLyrics>,
    /// One for each piece of each line.
    times: Vec<Rc<Vec<Option<Tap>>>>,
    next: Place,
    /// Somebody went to the line of the next piece, and did not come there by tapping.
    is_chosen: bool,
}

impl TappedLyrics {
    pub fn new(words: SplitLyrics) -> Self {
        Self::with(State::new(words))
    }

    fn with(now: State) -> Self {
        Self {
            now,
            before: Vec::new(),
            held: None,
        }
    }

    pub fn words(&self) -> &SplitLyrics {
        &self.now.words
    }

    /// The times of the pieces of a line that exists.
    pub fn times(&self, line: usize) -> &[Option<Tap>] {
        &self.now.times[line]
    }

    /// The line and the piece that get their time from the next tap. `None` after the last piece.
    pub fn next(&self) -> Option<(usize, usize)> {
        (self.now.next.0 < self.now.times.len()).then_some(self.now.next)
    }

    /// Whether some piece has its time.
    pub fn has_times(&self) -> bool {
        self.now.first_from((0, 0)).is_some()
    }

    /// Whether every piece has its time.
    pub fn is_done(&self) -> bool {
        self.now.first_open().0 == self.now.times.len()
    }

    /// Where the song has to start, so that the next piece comes after a few seconds.
    pub fn start(&self) -> Duration {
        self.now.start(self.now.next)
    }

    /// The same for another piece.
    pub fn start_of(&self, place: (usize, usize)) -> Duration {
        self.now.start(place)
    }

    /// The last piece that starts at this time or before.
    pub fn piece_at(&self, at: Duration) -> Option<(usize, usize)> {
        let taps = self.now.taps().take_while(|(_, tap)| tap.start <= at);
        taps.last().map(|(place, _)| place)
    }

    /// Takes other words. The lines at the start and at the end that are the same keep their splits and times.
    pub fn set_words(&mut self, words: SplitLyrics) -> bool {
        self.change(|state| state.set_words(words))
    }

    /// Changes the words of a line. The pieces that stay keep their splits and times, and a new one has none. When as
    /// many come as go, or only the first of them is left, it has the time of the one before.
    pub fn change_line(&mut self, line: usize, text: &str) -> bool {
        self.change(|state| state.change_line(line, text))
    }

    /// Moves the start of a piece by steps of 0.05 seconds, later when positive, as far as the pieces next to it let it.
    pub fn move_piece(&mut self, place: (usize, usize), steps: i32) -> bool {
        self.change(|state| state.move_piece(place, steps))
    }

    /// Splits a line at one of its [`places`](crate::SplitLine::places), or joins the two pieces there. The other
    /// pieces keep their times. Like every change, it gives `false` when nothing is different.
    pub fn toggle_split(&mut self, line: usize, at: usize) -> bool {
        self.change(|state| state.toggle_split(line, at))
    }

    /// The next piece starts at this place in the song, until [`let_go`](Self::let_go) or the next tap. Before the
    /// piece that is sung last so far, it is too early for that. Times further on that would not be later are taken
    /// away.
    pub fn tap(&mut self, at: Duration) -> bool {
        let place = self.now.next;
        let has_changed = self.change(|state| state.tap(whole(at)));
        self.held = has_changed.then_some(place);
        has_changed
    }

    /// The key of the last tap is up. This belongs to the tap, and is undone with it.
    pub fn let_go(&mut self, at: Duration) -> bool {
        let held = self.held.take();
        held.is_some_and(|place| self.now.end(place, whole(at)))
    }

    /// Goes on from the start of a line, or of the last one. All times stay.
    pub fn go_to_line(&mut self, line: usize) {
        self.held = None;
        self.now.next = (line.min(self.now.times.len().saturating_sub(1)), 0);
        self.now.is_chosen = true;
    }

    /// Goes back to the start of the line, or from there to the one before, and takes the times of that line away. A
    /// line from [`go_to_line`](Self::go_to_line) is the one that is meant itself, until something of it is tapped.
    /// Gives where the song has to start for it, or `None` when there is nothing to go back to.
    pub fn go_back(&mut self) -> Option<Duration> {
        let (line, piece) = self.now.next;
        let line = if piece == 0 && !self.now.is_chosen {
            line.saturating_sub(1)
        } else {
            line
        };
        let mut start = Duration::ZERO;
        let has_changed = self.change(|state| {
            if line < state.times.len() {
                state.next = (line, 0);
                // Its own time says more than the line before, and is gone after this.
                start = state.start(state.next);
                state.times[line] = Rc::new(vec![None; state.times[line].len()]);
            }
        });
        has_changed.then_some(start)
    }

    /// Takes the last change back. Gives `false` when there is none.
    pub fn undo(&mut self) -> bool {
        self.held = None;
        let Some(before) = self.before.pop() else {
            return false;
        };
        self.now = before;
        true
    }

    fn change(&mut self, change: impl FnOnce(&mut State)) -> bool {
        self.held = None;
        let before = self.now.clone();
        change(&mut self.now);
        let has_changed = self.now != before;
        if has_changed {
            self.before.push(before);
        }
        has_changed
    }

    /// The words and the times as one text. The steps that could be undone are not in it.
    pub fn to_saved(&self) -> String {
        let lines = self.now.times.iter().map(|line| {
            let taps: Vec<_> = line
                .iter()
                .map(|tap| tap.map_or_else(String::new, saved))
                .collect();
            taps.join(",")
        });
        let times = lines.collect::<Vec<_>>().join("\n");
        format!("{}{SEPARATOR}{times}", self.words().to_saved())
    }

    /// Reads what [`to_saved`](Self::to_saved) gave, and goes on at the first piece without a time. In a damaged
    /// text, a time that does not fit is left out.
    pub fn from_saved(text: &str) -> Self {
        let (words, times) = text.split_once(SEPARATOR).unwrap_or((text, ""));
        let mut state = State::new(SplitLyrics::from_saved(words));
        let mut lines: Vec<Vec<_>> = times
            .split('\n')
            .map(|line| line.split(',').map(read).collect())
            .collect();
        lines.resize(state.times.len(), Vec::new());
        let mut next = Duration::MAX;
        for (times, mut line) in state.times.iter_mut().zip(lines).rev() {
            line.resize(times.len(), None);
            for tap in line.iter_mut().rev() {
                *tap = tap.filter(|tap| tap.start < next);
                if let Some(tap) = tap {
                    tap.end = tap.end.filter(|end| tap.is_held_until(*end, next));
                    next = tap.start;
                }
            }
            *times = Rc::new(line);
        }
        state.next = state.first_open();
        Self::with(state)
    }
}

impl Tap {
    fn is_held_until(self, end: Duration, next: Duration) -> bool {
        self.start.saturating_add(HELD) <= end && end < next
    }
}

impl State {
    fn new(words: SplitLyrics) -> Self {
        let lines = words.lines().iter();
        let times = lines.map(|line| Rc::new(vec![None; line.pieces().count()]));
        Self {
            times: times.collect(),
            words: Rc::new(words),
            next: (0, 0),
            is_chosen: false,
        }
    }

    fn start(&self, place: Place) -> Duration {
        let own = self.times.get(place.0).and_then(|line| line[place.1]);
        let near = own.or_else(|| self.tap_before(place));
        near.map_or(Duration::ZERO, |tap| tap.start.saturating_sub(LEAD))
    }

    fn after(&self, (line, piece): Place) -> Place {
        if piece + 1 < self.times[line].len() {
            (line, piece + 1)
        } else {
            (line + 1, 0)
        }
    }

    /// The first piece without a time.
    fn first_open(&self) -> Place {
        let open = |line: &Rc<Vec<_>>| line.iter().position(Option::is_none);
        let mut lines = self.times.iter().enumerate();
        lines
            .find_map(|(number, line)| Some((number, open(line)?)))
            .unwrap_or((self.times.len(), 0))
    }

    /// The last piece with a time before this place.
    fn last_before(&self, (line, piece): Place) -> Option<Place> {
        let is_tapped = |times: &[Option<Tap>]| times.iter().rposition(Option::is_some);
        let here = self
            .times
            .get(line)
            .and_then(|times| is_tapped(&times[..piece]));
        let earlier = || {
            let mut lines = self.times[..line].iter().enumerate().rev();
            lines.find_map(|(number, times)| Some((number, is_tapped(times)?)))
        };
        here.map(|piece| (line, piece)).or_else(earlier)
    }

    fn tap_before(&self, place: Place) -> Option<Tap> {
        self.last_before(place)
            .and_then(|(line, piece)| self.times[line][piece])
    }

    /// The first piece with a time from this place on.
    fn first_from(&self, (line, piece): Place) -> Option<(Place, Tap)> {
        let mut taps = self.taps_from(line);
        taps.find(|(place, _)| *place >= (line, piece))
    }

    /// Every piece with a time.
    fn taps(&self) -> impl Iterator<Item = (Place, Tap)> {
        self.taps_from(0)
    }

    fn taps_from(&self, line: usize) -> impl Iterator<Item = (Place, Tap)> {
        let lines = self.times.iter().enumerate().skip(line);
        lines.flat_map(|(number, times)| {
            let taps = times.iter().enumerate();
            taps.filter_map(move |(piece, tap)| Some(((number, piece), (*tap)?)))
        })
    }

    fn set(&mut self, (line, piece): Place, tap: Option<Tap>) {
        Rc::make_mut(&mut self.times[line])[piece] = tap;
    }

    fn tap(&mut self, at: Duration) {
        let place = self.next;
        if place.0 == self.times.len() {
            return;
        }
        let mut start = at;
        if let Some(last) = self.last_before(place)
            && let Some(before) = self.times[last.0][last.1]
        {
            if at < before.start {
                return;
            }
            start = at.max(before.start + APART);
            self.end_before(place, start);
        }
        self.set(place, Some(Tap { start, end: None }));
        self.next = self.after(place);
        self.is_chosen = false;
        while let Some((late, tap)) = self.first_from(self.next)
            && tap.start < start + APART
        {
            self.set(late, None);
        }
    }

    /// The piece before this place cannot be held for longer than until this time.
    fn end_before(&mut self, place: Place, start: Duration) {
        if let Some(last) = self.last_before(place)
            && let Some(before) = self.times[last.0][last.1]
        {
            let end = before.end.filter(|end| *end < start);
            self.set(last, Some(Tap { end, ..before }));
        }
    }

    fn move_piece(&mut self, place: Place, steps: i32) {
        let line = self.times.get(place.0);
        let Some(tap) = line.and_then(|line| *line.get(place.1)?) else {
            return;
        };
        // In a file, some are nearer to each other than that. They do not move the other way for it.
        let before = self.tap_before(place);
        let earliest = before.map_or(Duration::ZERO, |tap| tap.start + APART);
        let earliest = earliest.min(tap.start);
        let next = self.first_from(self.after(place));
        let next = next.map_or(Duration::MAX, |(_, tap)| tap.start);
        let latest = next.saturating_sub(APART).max(tap.start);
        let way = STEP * steps.unsigned_abs();
        let start = if steps.is_negative() {
            tap.start.saturating_sub(way)
        } else {
            tap.start.saturating_add(way)
        };
        let start = start.clamp(earliest, latest);
        let moved = Tap { start, end: None };
        let end = tap.end.filter(|end| moved.is_held_until(*end, next));
        self.end_before(place, start);
        self.set(place, Some(Tap { end, ..moved }));
    }

    fn set_words(&mut self, mut words: SplitLyrics) {
        let (first, last) = words.keep_lines(&self.words);
        let new = State::new(words);
        let mut times = new.times.clone();
        let (old, all) = (self.times.len(), times.len());
        times[..first].clone_from_slice(&self.times[..first]);
        times[all - last..].clone_from_slice(&self.times[old - last..]);
        if new.words.lines() != self.words.lines() {
            *self = State { times, ..new };
            self.next = self.first_open();
        }
    }

    fn change_line(&mut self, line: usize, text: &str) {
        let mut words = SplitLyrics::clone(&self.words);
        if let Some(from) = words.change_line(line, text) {
            let old = &self.times[line];
            let times = from.into_iter().map(|piece| old[piece?]);
            self.times[line] = Rc::new(times.collect());
            self.words = Rc::new(words);
            self.next = self.first_open();
            self.is_chosen = false;
        }
    }

    /// Notes until when a piece is held. Gives whether that is long enough to say something.
    fn end(&mut self, place: Place, end: Duration) -> bool {
        let next = self.first_from(self.after(place));
        let next = next.map_or(Duration::MAX, |(_, tap)| tap.start);
        let tap = self.times[place.0][place.1].filter(|tap| tap.is_held_until(end, next));
        if let Some(tap) = tap {
            let end = Some(end);
            self.set(place, Some(Tap { end, ..tap }));
        }
        tap.is_some()
    }

    fn toggle_split(&mut self, line: usize, at: usize) {
        let mut words = SplitLyrics::clone(&self.words);
        let Some(splits) = words.lines().get(line).map(|line| line.splits()) else {
            return;
        };
        let (Ok(split) | Err(split)) = splits.binary_search(&at);
        if words.join(line, at) {
            let times = Rc::make_mut(&mut self.times[line]);
            let joined = times.remove(split + 1);
            if let Some(tap) = &mut times[split] {
                tap.end = joined.and_then(|joined| joined.end);
            }
        } else if words.split(line, at) {
            Rc::make_mut(&mut self.times[line]).insert(split + 1, None);
        } else {
            return;
        }
        self.words = Rc::new(words);
        self.next = self.first_open();
        self.is_chosen = false;
    }
}

fn whole(at: Duration) -> Duration {
    Duration::from_millis(at.as_millis().try_into().unwrap_or(u64::MAX))
}

fn saved(tap: Tap) -> String {
    let start = tap.start.as_millis();
    let end = tap.end.map(|end| format!("-{}", end.as_millis()));
    format!("{start}{}", end.unwrap_or_default())
}

fn read(tap: &str) -> Option<Tap> {
    let time = |text: &str| Some(Duration::from_millis(text.parse().ok()?));
    let (start, end) = tap.split_once('-').unwrap_or((tap, ""));
    Some(Tap {
        start: time(start)?,
        end: time(end),
    })
}

#[cfg(test)]
mod tests;
