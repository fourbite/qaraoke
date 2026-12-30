//! One line of text that is typed, without anything that draws it.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// Longer than any title. Someone can paste a whole book.
const LONGEST: usize = 200;

/// Places are in bytes, always between two code points.
#[derive(Debug)]
pub struct Line {
    text: String,
    /// The most that it takes, in bytes.
    room: usize,
    /// Where the selection starts, and the cursor, which can be on either side of it.
    anchor: usize,
    cursor: usize,
    /// The part that an input method is still composing.
    composing: Option<Range<usize>>,
}

impl Default for Line {
    fn default() -> Self {
        Self::with_room(LONGEST)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Start,
    End,
}

impl Line {
    pub fn with_room(room: usize) -> Self {
        Self {
            text: String::new(),
            room,
            anchor: 0,
            cursor: 0,
            composing: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_reversed(&self) -> bool {
        self.cursor < self.anchor
    }

    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    pub fn composing(&self) -> Option<Range<usize>> {
        self.composing.clone()
    }

    pub fn stop_composing(&mut self) {
        self.composing = None;
    }

    /// Moves by whole characters, so the cursor never stands between a letter and its marks. Without
    /// `selects`, a selection ends on the side of the move. What was being composed stays as it is.
    pub fn go(&mut self, to: Move, selects: bool) {
        self.stop_composing();
        let selection = self.selection();
        let has_selection = !selection.is_empty() && !selects;
        self.cursor = match to {
            Move::Left if has_selection => selection.start,
            Move::Right if has_selection => selection.end,
            Move::Left => self.cursor - self.character_before(),
            Move::Right => self.cursor + self.character_after(),
            Move::Start => 0,
            Move::End => self.text.len(),
        };
        if !selects {
            self.anchor = self.cursor;
        }
    }

    pub fn select_all(&mut self) {
        self.stop_composing();
        self.select(0..self.text.len());
    }

    pub fn select(&mut self, range: Range<usize>) {
        (self.anchor, self.cursor) = (range.start, range.end);
    }

    /// Puts text in the place of the selection, or of the part that is being composed.
    pub fn insert(&mut self, text: &str) {
        let range = self.composing.take().unwrap_or_else(|| self.selection());
        self.replace(range, text);
    }

    /// Puts text in the place of a part, with the cursor behind it. Gives where it is now.
    pub fn replace(&mut self, range: Range<usize>, text: &str) -> Range<usize> {
        let room = self.room.saturating_sub(self.text.len() - range.len());
        let one_line: String = text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let end = one_line.floor_char_boundary(room);
        self.text.replace_range(range.clone(), &one_line[..end]);
        let new = range.start..range.start + end;
        self.select(new.end..new.end);
        self.composing = None;
        new
    }

    /// Puts text there that is not final yet.
    pub fn compose(&mut self, range: Option<Range<usize>>, text: &str) -> Range<usize> {
        let range = range
            .or_else(|| self.composing.take())
            .unwrap_or_else(|| self.selection());
        let new = self.replace(range, text);
        self.composing = (!new.is_empty()).then(|| new.clone());
        new
    }

    /// Takes away the selection, or what is before the cursor. Of a Thai letter with marks only the
    /// last one goes, so that a wrong tone mark can be typed again.
    pub fn delete_back(&mut self) {
        self.delete(|line| {
            let last = line.text[..line.cursor].chars().next_back();
            let is_thai = |c: &char| ('\u{0E00}'..='\u{0E7F}').contains(c);
            let len = last
                .filter(is_thai)
                .map_or_else(|| line.character_before(), char::len_utf8);
            line.cursor - len..line.cursor
        });
    }

    /// Takes away the selection, or the whole character after the cursor.
    pub fn delete_forward(&mut self) {
        self.delete(|line| line.cursor..line.cursor + line.character_after());
    }

    fn delete(&mut self, near_cursor: impl FnOnce(&Self) -> Range<usize>) {
        let selection = self.selection();
        let range = if selection.is_empty() {
            near_cursor(self)
        } else {
            selection
        };
        self.replace(range, "");
    }

    fn character_before(&self) -> usize {
        let before = self.text[..self.cursor].graphemes(true).next_back();
        before.map_or(0, str::len)
    }

    fn character_after(&self) -> usize {
        let after = self.text[self.cursor..].graphemes(true).next();
        after.map_or(0, str::len)
    }

    /// The system counts text in UTF-16.
    pub fn to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let count = |at: usize| self.text[..at].encode_utf16().count();
        count(range.start)..count(range.end)
    }

    /// A place that is not in the text becomes the nearest one that is.
    pub fn in_utf8(&self, range: &Range<usize>) -> Range<usize> {
        from_utf16(&self.text, range)
    }
}

pub fn from_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    let place = |wanted: usize| {
        let mut units = 0;
        let mut places = text.char_indices();
        let at = places.find(|(_, c)| {
            let is_there = units >= wanted;
            units += c.len_utf16();
            is_there
        });
        at.map_or(text.len(), |(at, _)| at)
    };
    let start = place(range.start);
    start..place(range.end).max(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line with the cursor at `|`. With two of them, what is between is selected.
    fn line(text: &str) -> Line {
        let mut line = Line::default();
        let first = text.find('|').unwrap();
        let last = text.rfind('|').unwrap();
        line.insert(&text.replace('|', ""));
        line.select(first..last.saturating_sub(1).max(first));
        line
    }

    fn shown(line: &Line) -> String {
        let mut text = line.text().to_owned();
        let selection = line.selection();
        text.insert(selection.end, '|');
        if !selection.is_empty() {
            text.insert(selection.start, '|');
        }
        text
    }

    fn after(text: &str, change: impl FnOnce(&mut Line)) -> String {
        let mut line = line(text);
        change(&mut line);
        shown(&line)
    }

    #[test]
    fn typing_goes_to_the_cursor_or_over_the_selection() {
        assert_eq!(after("รก|", |line| line.insert("ๆ")), "รกๆ|");
        assert_eq!(after("ร|ก", |line| line.insert("ั")), "รั|ก");
        assert_eq!(after("a|bc|d", |line| line.insert("x")), "ax|d");
    }

    #[test]
    fn pasted_text_becomes_one_short_line() {
        assert_eq!(after("|", |line| line.insert("a\nb\tc")), "a b c|");
        let mut line = line("ab|");
        line.insert(&"ก".repeat(500));
        // 66 letters of 3 bytes fit behind the first two.
        assert_eq!(line.text().len(), LONGEST);
        line.insert("ก");
        assert_eq!(line.text().len(), LONGEST);
        // What is replaced makes room.
        line.select(0..2);
        line.insert("cde");
        assert!(line.text().starts_with("cdก"), "{}", line.text());
    }

    #[test]
    fn the_cursor_never_stands_between_a_letter_and_its_marks() {
        let go = |text, to| after(text, |line| line.go(to, false));
        assert_eq!(go("ที่น้ำ|", Move::Left), "ที่|น้ำ");
        assert_eq!(go("ที่|น้ำ", Move::Left), "|ที่น้ำ");
        assert_eq!(go("|ที่น้ำ", Move::Left), "|ที่น้ำ");
        assert_eq!(go("|ที่น้ำ", Move::Right), "ที่|น้ำ");
        assert_eq!(go("ที่|น้ำ", Move::Right), "ที่น้ำ|");
        assert_eq!(go("ที่น้ำ|", Move::Right), "ที่น้ำ|");
        assert_eq!(go("a|b", Move::Start), "|ab");
        assert_eq!(go("a|b", Move::End), "ab|");
    }

    #[test]
    fn a_selection_grows_from_its_start_and_ends_on_the_side_of_the_move() {
        let mut line = line("ab|cd");
        line.go(Move::Left, true);
        line.go(Move::Left, true);
        assert_eq!(shown(&line), "|ab|cd");
        assert!(line.is_reversed());
        line.go(Move::End, false);
        assert!(!line.is_reversed());
        line.select(Range { start: 2, end: 0 });
        assert!(line.is_reversed());
        line.go(Move::Right, true);
        assert_eq!(shown(&line), "a|b|cd");
        line.go(Move::Right, true);
        line.go(Move::Right, true);
        assert_eq!(shown(&line), "ab|c|d");
        assert!(!line.is_reversed());

        assert_eq!(after("a|bc|d", |line| line.go(Move::Left, false)), "a|bcd");
        assert_eq!(after("a|bc|d", |line| line.go(Move::Right, false)), "abc|d");
        assert_eq!(after("a|b", Line::select_all), "|ab|");
    }

    #[test]
    fn deleting_back_takes_one_thai_mark_but_a_whole_other_character() {
        assert_eq!(after("ที่|", Line::delete_back), "ที|");
        assert_eq!(after("e\u{301}|", Line::delete_back), "|");
        assert_eq!(after("|a", Line::delete_back), "|a");
        assert_eq!(after("a|bc|d", Line::delete_back), "a|d");
    }

    #[test]
    fn deleting_forward_takes_a_whole_character() {
        assert_eq!(after("|ที่น", Line::delete_forward), "|น");
        assert_eq!(after("a|", Line::delete_forward), "a|");
        assert_eq!(after("a|bc|d", Line::delete_forward), "a|d");
    }

    #[test]
    fn composed_text_is_replaced_until_it_is_final() {
        let mut line = line("a|b");
        assert_eq!(line.compose(None, "に"), 1..4);
        assert_eq!(line.composing(), Some(1..4));
        line.compose(None, "日本");
        assert_eq!(line.text(), "a日本b");
        line.insert("日");
        assert_eq!((line.text(), line.composing()), ("a日b", None));

        line.compose(Some(0..1), "x");
        assert_eq!(line.text(), "x日b");
        line.compose(None, "");
        assert_eq!((line.text(), line.composing()), ("日b", None));
        line.compose(None, "y");
        line.stop_composing();
        assert_eq!((line.text(), line.composing()), ("y日b", None));
    }

    /// The next text would go in the place of the composed part otherwise, and Esc would clear only that.
    #[test]
    fn composing_ends_when_the_cursor_moves_or_all_is_selected() {
        let mut line = line("ab|");
        line.compose(None, "x");
        line.select_all();
        line.insert("");
        assert_eq!(line.text(), "");

        line.compose(None, "xy");
        line.go(Move::Start, false);
        line.insert("a");
        assert_eq!(shown(&line), "a|xy");
    }

    #[test]
    fn places_are_counted_as_the_system_does() {
        // This old letter takes two units in UTF-16 and four bytes.
        let line = line("ก\u{10380}b|");
        assert_eq!(line.to_utf16(&(3..7)), 1..3);
        assert_eq!(line.in_utf8(&(1..3)), 3..7);
        assert_eq!(line.in_utf8(&(2..99)), 7..8);
        assert_eq!(line.in_utf8(&Range { start: 3, end: 1 }), 7..7);
    }
}
